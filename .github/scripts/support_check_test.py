#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Karthik P
# SPDX-License-Identifier: MIT
"""Check that support_check.py passes here and fails on a drifted build file.

Run from anywhere: python3 .github/scripts/support_check_test.py
"""

import shutil
import sys
import tempfile
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent))
from support_check import ROOT, problems

FILES = [
    "Cargo.toml",
    "pyproject.toml",
    "js/package.json",
    "dotnet/Workclock/Workclock.csproj",
    "java/package.sh",
    "ruby/workclock.gemspec",
    ".github/workflows/c-package.yml",
    "docs/support-policy.md",
]
DRIFT = [
    ("Cargo.toml", 'rust-version = "1.85"', 'rust-version = "1.90"', "Rust"),
    ("pyproject.toml", '">=3.11"', '">=3.12"', "Python"),
    ("js/package.json", '">=22"', '">=24"', "JavaScript"),
    ("dotnet/Workclock/Workclock.csproj", "net10.0<", "net11.0<", ".NET"),
    ("java/package.sh", "javac --release 25", "javac --release 26", "Java"),
    ("ruby/workclock.gemspec", '">= 3.3"', '">= 3.4"', "Ruby"),
    (
        ".github/workflows/c-package.yml",
        "os: ubuntu-22.04",
        "os: ubuntu-24.04",
        "Linux",
    ),
]

assert problems(ROOT) == [], problems(ROOT)

for path, old, new, name in DRIFT:
    with tempfile.TemporaryDirectory() as scratch:
        root = Path(scratch)
        for file in FILES:
            (root / file).parent.mkdir(parents=True, exist_ok=True)
            shutil.copyfile(ROOT / file, root / file)
        text = (root / path).read_text(encoding="utf-8")
        assert old in text, (path, old)
        (root / path).write_text(text.replace(old, new), encoding="utf-8")
        found = problems(root)
        assert any(line.startswith(name) for line in found), (name, found)

print("support_check.py catches a drifted minimum.")
