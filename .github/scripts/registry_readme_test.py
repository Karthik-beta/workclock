#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Karthik P
# SPDX-License-Identifier: MIT
"""Checks that registry_readme.py reports a lost README.

Run from anywhere: python3 .github/scripts/registry_readme_test.py
"""

import json
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent))
from registry_readme import check

README = "# workclock\n\nText.\n"


def run(
    npm: str | None = README,
    pypi: str | None = README,
    crate: str = "<code>cargo add workclock</code>",
    latest: str = "1.0.0",
) -> list[str]:
    """Check version 1.0.0 against made-up registry answers."""
    pages = {
        "pypi.org": json.dumps({"info": {"description": pypi}}),
        "crates.io": crate,
    }
    return check(
        "1.0.0",
        {"dist-tags": {"latest": latest}, "readme": npm},
        fetch=lambda url: pages[url.split("/")[2]],
        committed=lambda version, path: README,
    )


assert run() == []
for lost in (None, "", "ERROR: No README data found!", README + "changed"):
    assert [e.split(":")[0] for e in run(npm=lost)] == ["npm"], lost
    assert [e.split(":")[0] for e in run(pypi=lost)] == ["PyPI"], lost
assert [e.split(":")[0] for e in run(crate="")] == ["crates.io"]
assert run(npm=None, latest="0.9.0") == []
print("registry_readme.py reports every lost README")
