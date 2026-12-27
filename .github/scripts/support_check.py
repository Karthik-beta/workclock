#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Karthik P
# SPDX-License-Identifier: MIT
"""Check that docs/support-policy.md states the minimums the build files set.

PHP and Go live in their own repositories and are not checked.
"""

import json
import re
import sys
import tomllib
from pathlib import Path

ROOT = Path(__file__).parents[2]
# The glibc of each Ubuntu image the Linux libraries may be built on.
GLIBC = {"22.04": "2.35", "24.04": "2.39"}


def problems(root: Path) -> list[str]:
    """Return one line for each statement that differs from a build file."""

    def read(path: str) -> str:
        return (root / path).read_text(encoding="utf-8")

    def find(path: str, pattern: str) -> str:
        match = re.search(pattern, read(path))
        if not match:
            raise SystemExit(f"{path}: found nothing matching {pattern}")
        return match[1]

    cargo = tomllib.loads(read("Cargo.toml"))
    pyproject = tomllib.loads(read("pyproject.toml"))
    node = json.loads(read("js/package.json"))["engines"]["node"]
    minimums = {
        "Rust": cargo["workspace"]["package"]["rust-version"],
        "Python": "CPython " + pyproject["project"]["requires-python"].lstrip(">="),
        "JavaScript": "Node.js " + node.lstrip(">="),
        ".NET": ".NET "
        + find(
            "dotnet/Workclock/Workclock.csproj",
            r"<TargetFramework>net(\d+)\.0</TargetFramework>",
        ),
        "Java and Kotlin": "JDK " + find("java/package.sh", r"javac --release (\d+)"),
        "Ruby": "Ruby "
        + find("ruby/workclock.gemspec", r'required_ruby_version = ">= ([\d.]+)"'),
    }
    policy = read("docs/support-policy.md")
    table = policy.split("## Minimum versions")[1].split("\n## ")[0]
    stated = dict(re.findall(r"^\| ([^|]+?) \| ([^|]+?) \|", table, re.MULTILINE))
    found = [
        f"{language}: the policy says {stated.get(language)}, the build says {minimum}"
        for language, minimum in minimums.items()
        if stated.get(language) != minimum
    ]
    images = set(
        re.findall(r"os: ubuntu-([\d.]+)", read(".github/workflows/c-package.yml"))
    )
    floors = {GLIBC.get(image, f"of ubuntu-{image}") for image in images}
    if floors != set(re.findall(r"glibc (\d+\.\d+)", policy)):
        found.append(f"Linux: c-package.yml builds for glibc {sorted(floors)}")
    return found


if __name__ == "__main__":
    lines = problems(ROOT)
    print("\n".join(lines) or "The support policy matches the build files.")
    sys.exit(bool(lines))
