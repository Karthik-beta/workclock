#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Karthik P
# SPDX-License-Identifier: MIT
"""Checks that package_check.py rejects damaged packages.

Run from anywhere: python3 .github/scripts/package_check_test.py
"""

import json
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent))
from package_check import ROOT, WASM, check_metadata, check_npm, check_readme, tracked

VERSION = json.loads((ROOT / "js/package.json").read_text(encoding="utf-8"))["version"]
README = (ROOT / "js/README.md").read_bytes()


def npm_package() -> dict[str, bytes]:
    """Build a correct npm package from the repository's files."""
    files = {
        n: d
        for n, d in tracked("js").items()
        if "/" not in n and n.endswith((".js", ".d.ts", ".md"))
    }
    files["package.json"] = (ROOT / "js/package.json").read_bytes()
    files |= {n: (ROOT / n).read_bytes() for n in ("LICENSE", "NOTICE")}
    files |= {
        f"pkg/{t}/{f}": b"built" for t in ("bundler", "node", "web") for f in WASM
    }
    return files | {"pkg/bundler/workclock_bg.js": b"built"}


def metadata(description: bytes, version: str = VERSION) -> bytes:
    """Build a wheel's core metadata."""
    head = "Metadata-Version: 2.4\nName: workclock\n"
    head += f"Version: {version.replace('-rc.', 'rc')}\n"
    return (head + "Description-Content-Type: text/markdown\n\n").encode() + description


good = npm_package()
assert check_npm(good, VERSION) == []
for damage, expected in (
    ({"README.md": b""}, "README.md differs from the repository"),
    ({"README.md": README[:200]}, "README.md differs from the repository"),
    ({"pkg/web/workclock_bg.wasm": b""}, "pkg/web/workclock_bg.wasm is empty"),
    ({"notes.txt": b"x"}, "unexpected notes.txt"),
):
    assert check_npm(good | damage, VERSION) == [expected], damage
for name in ("README.md", "LICENSE", "dayjs.d.ts"):
    assert check_npm({n: d for n, d in good.items() if n != name}, VERSION) == [
        f"missing {name}"
    ], name
assert check_npm(good, "9.9.9") == [f"version {VERSION}, not 9.9.9"]

page = (ROOT / "python/README.md").read_bytes()
assert check_metadata(metadata(page), VERSION) == []
assert check_metadata(metadata(b""), VERSION) == [
    "the description is not python/README.md"
]
assert check_metadata(metadata(page, "9.9.9"), VERSION) == [
    f"version 9.9.9, not {VERSION}"
]

assert check_readme("js/README.md", README) == []
assert check_readme("js/README.md", b"") == [
    "no title",
    "only 0 characters",
    "no `npm install workclock`",
]
print("ok")
