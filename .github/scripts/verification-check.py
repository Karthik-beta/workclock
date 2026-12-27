#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Karthik P
# SPDX-License-Identifier: MIT
"""Keeps the Verus proofs honest about what they assume and what they check.

Fails when the items marked TRUSTED in the proof code differ from those listed
in VERIFICATION.md, or when kernel.rs could compile different code for Verus
and for production (docs/adr/0025). Run from the repository root:
python3 .github/scripts/verification-check.py
"""

import re
import sys
from pathlib import Path

KERNEL = "crates/workclock/src/kernel.rs"
DOCUMENT = "VERIFICATION.md"
HEADING = "## Trusted items"

# Ways to have Verus take a specification on trust.
ESCAPE = re.compile(r"\b(external\w*|assume_specification|axiom)\b")
NAME = re.compile(
    r"\bassume_specification\b[^\[]*\[\s*(.+?)\s*\]\s*\("
    r"|\b(?:fn|struct|enum|trait|type|const|static|impl|mod)\s+(\w+)"
)

# The only conditional code kernel.rs may hold. None of it reaches production
# but the derive, which the kernel does not use.
PROOF_MACRO = """\
#[cfg(not(verus_only))]
macro_rules! proof {
    ($($steps:tt)*) => {};
}
"""
DERIVE = "#[cfg_attr(not(verus_only), derive(Debug, PartialEq, Eq))]"
IMPORT = re.compile(r"#\[cfg\(verus_only\)\]\s*use (?:crate::spec|vstd)::[\w:{}*,\s]+;")
VERIFY = "#[cfg_attr(verus_only, verus_verify)]"
SPEC = "#[cfg_attr(verus_only, verus_spec("
FORBIDDEN = re.compile(r"\b(cfg\w*|verus\w*|kani|include|mod)\b|/\*")


def without_specs(code: str) -> str:
    """Remove each attribute that holds one ``verus_spec`` and nothing else."""
    while (start := code.find(SPEC)) >= 0:
        depth, end = 1, start + len(SPEC)
        while depth and end < len(code):
            depth += {"(": 1, ")": -1}.get(code[end], 0)
            end += 1
        if depth or not code.startswith(")]", end):
            break  # left in place, so the check below reports it
        code = code[:start] + code[end + 2 :]
    return code


def kernel_errors(source: str) -> list[str]:
    """Return what in ``source`` could differ between the two builds."""
    # shortcut: comments are cut at any "//", so a string holding one would hide
    # the rest of its line. Parse strings if the kernel ever needs them.
    code = re.sub(r"//.*", "", source)
    for allowed in (PROOF_MACRO, DERIVE):
        code = code.replace(allowed, "", 1)
    code = without_specs(IMPORT.sub("", code).replace(VERIFY, ""))
    return [
        f"{KERNEL}: not allowed, as the two builds could differ: {line.strip()}"
        for line in code.splitlines()
        if FORBIDDEN.search(line)
    ]


def assumed_items(path: str, source: str) -> tuple[set[str], list[str]]:
    """Return the items ``source`` marks TRUSTED, and what is wrongly marked."""
    names: set[str] = set()
    errors: list[str] = []
    marked = escape = False
    for number, line in enumerate(source.splitlines(), 1):
        text = line.strip()
        comment = text.startswith("//")
        if not comment:
            escape = escape or bool(ESCAPE.search(text))
        marked = marked or (comment and "TRUSTED" in text)
        if comment or text.startswith("#["):
            continue
        if found := NAME.search(text):
            name = found[1] or found[2]
            if marked:
                names.add(name)
            elif escape:
                errors.append(f"{path}:{number}: {name} is assumed but not TRUSTED")
        elif marked or escape:
            errors.append(f"{path}:{number}: cannot tell which item is trusted")
        marked = escape = False
    if marked or escape:
        errors.append(f"{path}: a trusted item is missing at the end of the file")
    return names, errors


def listed_items(document: str) -> set[str]:
    """Return the names in the first column of the trusted items table."""
    section = document.partition(f"\n{HEADING}\n")[2].split("\n## ")[0]
    return set(re.findall(r"^\| `([^`]+)`", section, re.MULTILINE))


def check(root: Path) -> list[str]:
    """Return every problem in the repository at ``root``."""
    kernel = (root / KERNEL).read_text(encoding="utf-8")
    errors = kernel_errors(kernel)
    assumed: set[str] = set()
    for path in [root / KERNEL, *sorted((root / "verification/src").rglob("*.rs"))]:
        names, wrong = assumed_items(
            path.relative_to(root).as_posix(), path.read_text(encoding="utf-8")
        )
        assumed |= names
        errors += wrong
    listed = listed_items((root / DOCUMENT).read_text(encoding="utf-8"))
    errors += [
        f"{DOCUMENT}: {name} is trusted in the code but not listed under {HEADING!r}"
        for name in sorted(assumed - listed)
    ]
    errors += [
        f"{DOCUMENT}: {name} is listed but no code item of that name is TRUSTED"
        for name in sorted(listed - assumed)
    ]
    return errors


if __name__ == "__main__":
    problems = check(Path.cwd())
    for problem in problems:
        print(f"::error::{problem}")
    print(f"{len(problems)} problem(s) found")
    sys.exit(1 if problems else 0)
