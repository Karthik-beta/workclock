#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Karthik P
# SPDX-License-Identifier: MIT
"""Writes the license files of the crates linked into the C library.

Fails on a crate without a license file. Run from the repository root:
python3 .github/scripts/licenses.py <target triple> <output file>
"""

import json
import subprocess
import sys
from pathlib import Path


def cargo(*args: str) -> str:
    """Return what a cargo command prints."""
    return subprocess.run(
        ["cargo", *args], stdout=subprocess.PIPE, check=True, encoding="utf-8"
    ).stdout


def notices(crate: str, directory: Path) -> str:
    """Return the license and notice files in a crate's directory."""
    licenses = ("license", "licence", "unlicense", "copying")
    files = sorted(
        path
        for path in directory.iterdir()
        if path.is_file()
        and path.name.lower().startswith((*licenses, "notice", "copyright"))
    )
    if not any(path.name.lower().startswith(licenses) for path in files):
        sys.exit(f"::error::{crate} has no license file in {directory}")
    return "".join(
        f"\n--- {path.name} ---\n\n{path.read_text(encoding='utf-8').strip()}\n"
        for path in files
    )


def main(target: str, output: str) -> None:
    """Write the notices of every crate linked for ``target`` to ``output``."""
    metadata = json.loads(
        cargo(
            "metadata", "--locked", "--format-version=1", f"--filter-platform={target}"
        )
    )
    packages = {(p["name"], p["version"]): p for p in metadata["packages"]}
    # Metadata merges the features of the whole workspace, so cargo tree, which
    # resolves them for one package as a build does, decides what is linked.
    tree = cargo(
        "tree",
        "--locked",
        "--package=workclock-ffi",
        f"--target={target}",
        "--edges=normal,no-proc-macro",
        "--prefix=none",
        "--format={p}",
    )
    linked = {tuple(line.split()[:2]) for line in tree.splitlines()}
    text = "The workclock C library contains code from these Rust crates.\n"
    for name, version in sorted(linked):
        package = packages[name, version.removeprefix("v")]
        if package["id"] in metadata["workspace_members"]:
            continue
        crate = f"{name} {package['version']}"
        text += f"\n{'=' * 72}\n{crate} ({package['license']})\n"
        text += f"{package['repository']}\n"
        text += notices(crate, Path(package["manifest_path"]).parent)
    Path(output).write_text(text, encoding="utf-8", newline="\n")


if __name__ == "__main__":
    main(*sys.argv[1:])
