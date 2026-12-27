#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Karthik P
# SPDX-License-Identifier: MIT
"""Checks that registry_readme.py reports a lost README.

Run from anywhere: python3 .github/scripts/registry_readme_test.py
"""

import json
import sys
import urllib.error
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent))
from registry_readme import check

README = "# workclock\n\nText.\n"


def run(
    npm: str | None = README,
    pypi: str | None = README,
    crate: str = "<code>cargo add workclock</code>",
    latest: str = "1.0.0",
    version: str = "1.0.0",
    **languages: str,
) -> list[str]:
    """Check a version against made-up registry answers.

    A registry of `languages` that is not given answers 404.
    """
    pages = {
        "pypi.org": json.dumps({"info": {"description": pypi}}),
        "crates.io": crate,
    }
    hosts = {
        "nuget": "api.nuget.org",
        "maven": "repo1.maven.org",
        "gems": "rubygems.org",
    }
    pages |= {hosts[name]: page for name, page in languages.items()}

    def fetch(url: str) -> str:
        host = url.split("/")[2]
        if host not in pages:
            raise urllib.error.HTTPError(url, 404, "Not Found", None, None)
        return pages[host]

    return check(
        version,
        {"dist-tags": {"latest": latest}, "readme": npm},
        fetch=fetch,
        committed=lambda version, path: README,
    )


everywhere = {"nuget": README, "maven": README, "gems": "{}"}


def failures(**answers: str) -> list[str]:
    """Name the registries reported for version 1.0.0."""
    return [e.split(":")[0] for e in run(**(everywhere | answers))]


assert failures() == []
for lost in (None, "", "ERROR: No README data found!", README + "changed"):
    assert failures(npm=lost) == ["npm"], lost
    assert failures(pypi=lost) == ["PyPI"], lost
assert failures(crate="") == ["crates.io"]
assert failures(npm=None, latest="0.9.0") == []
assert failures(nuget="") == ["NuGet"]
assert failures(maven="<project/>") == ["Maven Central"]
# A registry that lacks the release is reported, once for each of the four gems.
assert [e.split(":")[0] for e in run()] == ["NuGet", "Maven Central"] + ["RubyGems"] * 4
# Releases before 0.6.0 have no such packages, and Maven Central no candidates.
assert run(version="0.5.0") == []
assert run(version="0.6.0-rc.1", nuget=README, gems="{}") == []
print("registry_readme.py reports every lost README")
