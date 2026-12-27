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
from package_check import (
    GEM_NATIVE,
    NATIVE,
    NOTICES,
    ROOT,
    WASM,
    check_gem,
    check_jar,
    check_metadata,
    check_npm,
    check_nupkg,
    check_pom,
    check_readme,
    check_sources,
    tracked,
)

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


def nupkg(version: str = VERSION) -> dict[str, bytes]:
    """Build a correct NuGet package from the repository's files."""
    nuspec = f"""<package xmlns="http://schemas.microsoft.com/packaging/2013/05/nuspec.xsd">
      <metadata><id>Workclock</id><version>{version}</version>
      <license type="expression">MIT</license><readme>README.md</readme></metadata>
    </package>"""
    files = {f"runtimes/{p}/native/{n}": b"built" for p, n in NATIVE.items()}
    files |= {f"licenses/{p}/{n}": b"notices" for p in NATIVE for n in NOTICES}
    return files | {
        "README.md": (ROOT / "dotnet/README.md").read_bytes(),
        "LICENSE": (ROOT / "LICENSE").read_bytes(),
        "Workclock.nuspec": nuspec.encode(),
        "[Content_Types].xml": b"built",
        "_rels/.rels": b"built",
        "package/services/metadata/core-properties/0f.psmdcp": b"built",
        "lib/net10.0/Workclock.dll": b"built",
    }


def gem(platform: str, version: str = VERSION) -> dict[str, bytes]:
    """Build one platform's correct gem from the repository's files."""
    metadata = f"""--- !ruby/object:Gem::Specification
name: workclock
version: !ruby/object:Gem::Version
  version: {version.replace("-", ".")}
platform: {platform}
licenses:
- MIT
"""
    files = {f"lib/{n}": d for n, d in tracked("ruby/lib").items()}
    files |= {
        f"native/{platform}/{n}": b"built" for n in (GEM_NATIVE[platform], *NOTICES)
    }
    return files | {
        "README.md": (ROOT / "ruby/README.md").read_bytes(),
        "LICENSE": (ROOT / "LICENSE").read_bytes(),
        "metadata": metadata.encode(),
    }


def jar() -> dict[str, bytes]:
    """Build a correct jar from the names of the repository's files."""
    package = "io/github/karthikbeta/workclock/"
    files = {f"{package}native/{p}/{n}": b"built" for p, n in NATIVE.items()}
    files |= {f"META-INF/licenses/{p}/{n}": b"notices" for p in NATIVE for n in NOTICES}
    files |= {
        n.removesuffix("java") + "class": b"built"
        for n in tracked("java/src/main/java")
    }
    return files | {
        "META-INF/LICENSE": (ROOT / "LICENSE").read_bytes(),
        "META-INF/MANIFEST.MF": b"built",
        f"{package}Json$Parser.class": b"built",
    }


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

good = nupkg()
assert check_nupkg(good, VERSION) == []
for damage, expected in (
    ({"README.md": b""}, "README.md differs from the repository"),
    (
        {"runtimes/win-x64/native/workclock_ffi.dll": b""},
        "runtimes/win-x64/native/workclock_ffi.dll is empty",
    ),
    ({"generated.jsonl": b"x"}, "unexpected generated.jsonl"),
):
    assert check_nupkg(good | damage, VERSION) == [expected], damage
for name in (
    "LICENSE",
    "runtimes/linux-arm64/native/libworkclock_ffi.so",
    "licenses/osx-arm64/LICENSE-THIRD-PARTY.txt",
):
    assert check_nupkg({n: d for n, d in good.items() if n != name}, VERSION) == [
        f"missing {name}"
    ], name
assert check_nupkg(nupkg("9.9.9"), VERSION) == [f"version 9.9.9, not {VERSION}"]

for platform in GEM_NATIVE:
    assert check_gem(gem(platform), VERSION) == [], platform
good = gem("arm64-darwin")
for name in ("lib/workclock.rb", "native/arm64-darwin/LICENSE-RUST-STD.html"):
    assert check_gem({n: d for n, d in good.items() if n != name}, VERSION) == [
        f"missing {name}"
    ], name
extra = "native/x64-mingw-ucrt/workclock_ffi.dll"
assert check_gem(good | {extra: b"x"}, VERSION) == [f"unexpected {extra}"]
assert check_gem(good | {"metadata": b"platform: ruby\n"}, VERSION) == [
    "unknown platform ruby"
]
assert check_gem(gem("arm64-darwin", "9.9.9"), VERSION) == [
    f"version 9.9.9, not {VERSION}"
]
assert check_gem(gem("arm64-darwin", "0.6.0-rc.1"), "0.6.0-rc.1") == []

good = jar()
assert check_jar(good, VERSION) == []
for name in (
    "META-INF/LICENSE",
    "META-INF/licenses/linux-x64/LICENSE-THIRD-PARTY.txt",
    "io/github/karthikbeta/workclock/Schedule.class",
    "io/github/karthikbeta/workclock/native/osx-arm64/libworkclock_ffi.dylib",
):
    assert check_jar({n: d for n, d in good.items() if n != name}, VERSION) == [
        f"missing {name}"
    ], name
for name in ("Other.class", "generated.jsonl"):
    assert check_jar(good | {name: b"x"}, VERSION) == [f"unexpected {name}"], name
sources = tracked("java/src/main/java") | {"META-INF/MANIFEST.MF": b"built"}
assert check_sources(sources, VERSION) == []
assert check_sources(sources | {"Other.java": b"x"}, VERSION) == [
    "unexpected Other.java"
]
pom = {"pom.xml": (ROOT / "java/pom.xml").read_bytes()}
assert check_pom(pom, "9.9.9")[0].endswith("not 9.9.9")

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
