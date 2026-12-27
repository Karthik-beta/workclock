#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Karthik P
# SPDX-License-Identifier: MIT
"""Checks that each registry holds the README of a published version.

Usage: python3 .github/scripts/registry_readme.py [VERSION]

Compares npm, PyPI and NuGet with the README at the version's tag, and looks
for the install command on crates.io, which serves rendered HTML only. RubyGems
and Maven Central show no README, so there it checks that every gem arrived and
that the pom is the tagged one. Without VERSION it checks npm's `latest`. Run it
from a clone that has the release tags.

npmjs.com refuses scripts and can lag behind its own registry, so this reads
the registry. If it passes and the page still shows no README, the page is late.
"""

import json
import subprocess
import sys
import urllib.error
import urllib.request
from collections.abc import Callable
from pathlib import Path

from package_check import GEM_NATIVE

ROOT = Path(__file__).resolve().parents[2]


def fetch(url: str) -> str:
    """Download text."""
    request = urllib.request.Request(
        url, headers={"User-Agent": "workclock-registry-check"}
    )
    with urllib.request.urlopen(request, timeout=30) as response:
        return response.read().decode()


def committed(version: str, path: str) -> str:
    """Read a file as it was at the version's tag."""
    return subprocess.run(
        ["git", "show", f"v{version}:{path}"],
        cwd=ROOT,
        check=True,
        capture_output=True,
        encoding="utf-8",
    ).stdout


def check(
    version: str,
    npm: dict,
    fetch: Callable[[str], str] = fetch,
    committed: Callable[[str, str], str] = committed,
) -> list[str]:
    """Report each registry whose README is missing or not the tagged one."""
    errors = []
    # npm serves only the README of the version that `latest` points to.
    if npm["dist-tags"]["latest"] == version:
        found = npm.get("readme") or ""
        if found.strip() != committed(version, "js/README.md").strip():
            errors.append(f"npm: {len(found)} characters, not js/README.md")

    release = version.replace("-rc.", "rc")
    pypi = json.loads(fetch(f"https://pypi.org/pypi/workclock/{release}/json"))
    found = pypi["info"]["description"] or ""
    if found.strip() != committed(version, "python/README.md").strip():
        errors.append(f"PyPI: {len(found)} characters, not python/README.md")

    page = fetch(f"https://crates.io/api/v1/crates/workclock/{version}/readme")
    if "cargo add workclock" not in page:
        errors.append("crates.io: the README has no install command")
    # The first release with the .NET, Ruby and Java packages.
    if tuple(map(int, version.split("-")[0].split("."))) >= (0, 6, 0):
        errors += check_languages(version, fetch, committed)
    return errors


def check_languages(
    version: str, fetch: Callable[[str], str], committed: Callable[[str, str], str]
) -> list[str]:
    """Report what NuGet, RubyGems and Maven Central lack."""
    errors = []

    def get(registry: str, url: str) -> str | None:
        try:
            return fetch(url)
        except urllib.error.HTTPError as error:
            errors.append(f"{registry}: HTTP {error.code} for {url}")
            return None

    pages = [
        (
            "NuGet",
            f"https://api.nuget.org/v3-flatcontainer/workclock/{version}/readme",
            "dotnet/README.md",
        )
    ]
    # release.yml publishes no candidates to Maven Central.
    if "-" not in version:
        pages.append(
            (
                "Maven Central",
                "https://repo1.maven.org/maven2/io/github/karthik-beta/workclock/"
                f"{version}/workclock-{version}.pom",
                "java/pom.xml",
            )
        )
    for registry, url, path in pages:
        found = get(registry, url)
        if found is not None and found.strip() != committed(version, path).strip():
            errors.append(f"{registry}: {len(found)} characters, not {path}")

    release = version.replace("-", ".")
    gem = f"https://rubygems.org/api/v2/rubygems/workclock/versions/{release}.json"
    for platform in GEM_NATIVE:
        get("RubyGems", f"{gem}?platform={platform}")
    return errors


def main() -> int:
    """Check one version."""
    npm = json.loads(fetch("https://registry.npmjs.org/workclock"))
    version = sys.argv[1] if len(sys.argv) > 1 else npm["dist-tags"]["latest"]
    errors = check(version, npm)
    for error in errors:
        print(f"::error::{version} {error}")
    if not errors:
        print(f"{version}: every registry holds its README")
    return bool(errors)


if __name__ == "__main__":
    sys.exit(main())
