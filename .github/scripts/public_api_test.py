#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Karthik P
# SPDX-License-Identifier: MIT
"""Checks public_api.py on a scratch crate.

Run from anywhere: python3 .github/scripts/public_api_test.py
"""

import sys
import tempfile
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent))
from public_api import CRATE, HEADER, SNAPSHOT, ApiError, run

LIB = """\
//! Docs with a brace { and a "quote.
#![forbid(unsafe_code)]

#[cfg(kani)]
mod proofs;
mod shape;

pub use shape::{Area, Shape};

#[doc = include_str!("../README.md")]
#[cfg(doctest)]
pub struct ReadmeDoctests;
"""

SHAPE = """\
use std::fmt;

pub(crate) trait Hidden {}
pub(crate) struct Inner(char);

/// A shape.
#[derive(Clone, Debug, Default)]
#[non_exhaustive]
pub enum Shape {
    /// Nothing; not even {.
    #[default]
    Empty,
    Square {
        side: u8, // in metres
    },
}

pub struct Area<'a> {
    pub(crate) hidden: std::collections::BTreeMap<u8, &'a str>,
    pub size: u8,
}

impl<'a> Area<'a> {
    pub const BRACE: char = '{';

    #[must_use]
    #[inline]
    pub fn new(
        size: u8,
        name: &'a str,
    ) -> Self {
        let text = "}";
        todo!("{text}{size}{name}")
    }

    pub(crate) fn secret(&self) {}
    fn private(&self) {}
}

impl Iterator for Area<'_> {
    type Item = u8;

    fn next(&mut self) -> Option<u8> {
        None
    }
}

impl From<Inner> for Shape {
    fn from(_: Inner) -> Self {
        Shape::Empty
    }
}

impl Hidden for Shape {}

impl fmt::Display for Shape {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("}")
    }
}

#[cfg(test)]
mod tests {
    impl From<u8> for super::Shape {}
}
"""

EXPECTED = (
    HEADER
    + """
features: fast = []
dependencies: jiff = '1.1.0'

pub struct Area<'a>
    pub size: u8
    (private fields)
    impl Iterator for Area<'_>
        type Item = u8
    pub const BRACE: char = ' '
    #[must_use] pub fn new(size: u8, name: &'a str) -> Self

#[derive(Clone, Debug, Default)] #[non_exhaustive] pub enum Shape
    #[default] Empty
    Square { side: u8 }
    impl fmt::Display for Shape
"""
)


def crate(root: Path, lib: str, shape: str) -> None:
    """Write a crate under ``root``."""
    source = root / CRATE / "src"
    source.mkdir(parents=True, exist_ok=True)
    manifest = '[features]\nfast = []\n[dependencies]\njiff = "1.1.0"\n'
    (root / CRATE / "Cargo.toml").write_text(manifest, encoding="utf-8")
    (source / "lib.rs").write_text(lib, encoding="utf-8")
    (source / "shape.rs").write_text(shape, encoding="utf-8")
    (source / "proofs.rs").write_text("impl Clone for Area {}\n", encoding="utf-8")


def fails(root: Path, message: str) -> None:
    """Assert that ``check`` fails with an error containing ``message``."""
    try:
        run(["check"], root)
    except ApiError as error:
        got = str(error)
    else:
        raise AssertionError("check did not fail")
    assert message in got, (message, got)


def main() -> None:
    """Run the checks."""
    root = Path(tempfile.mkdtemp())
    crate(root, LIB, SHAPE)
    run(["write"], root)
    got = (root / SNAPSHOT).read_text(encoding="utf-8")
    assert got == EXPECTED, got
    run(["check"], root)

    # A private change passes and a public one fails.
    crate(root, LIB, SHAPE.replace("fn private(&self)", "fn other(&self, n: u8)"))
    run(["check"], root)
    for old, new, line in [
        ("Clone, Debug", "Debug", "+#[derive(Debug, Default)]"),
        ("#[non_exhaustive]\n", "", "+#[derive(Clone, Debug, Default)] pub enum Shape"),
        ("side: u8", "side: u16", "+    Square { side: u16 }"),
        ("size: u8,\n        name", "size: i8,\n        name", "pub fn new(size: i8"),
        ("type Item = u8", "type Item = u16", "+        type Item = u16"),
        ("fmt::Display", "fmt::Debug", "-    impl fmt::Display for Shape"),
        ("pub(crate) fn secret", "pub fn secret", "+    pub fn secret(&self)"),
    ]:
        assert old in SHAPE, old
        crate(root, LIB, SHAPE.replace(old, new))
        fails(root, line)

    # A module hidden from the docs is not public API.
    hidden = "pub mod __private { pub use crate::shape::Inner; }"
    crate(root, LIB + "#[doc(hidden)]\n" + hidden, SHAPE)
    run(["check"], root)

    # What the script cannot describe is an error, not a gap.
    for extra in ["pub use shape::*;", "pub mod open {}", "pub trait Open {}"]:
        crate(root, LIB + extra, SHAPE)
        fails(root, "cannot")
    print("public_api.py: all checks passed")


if __name__ == "__main__":
    main()
