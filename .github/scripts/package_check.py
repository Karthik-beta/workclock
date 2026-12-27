#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Karthik P
# SPDX-License-Identifier: MIT
"""Checks that the built packages hold what the repository says they should.

Usage: python3 .github/scripts/package_check.py DIR

DIR holds every package a release publishes to a registry: the wheels, the
sdist, the npm tarball, the crate, the NuGet package, the gems and the files for
Maven Central. Each must carry its README (the jars have none) and license
unchanged, the workspace's version, and every source file or native library,
with nothing left over. Registries never let a published version be replaced,
so this runs before publishing.
"""

import gzip
import json
import re
import subprocess
import sys
import tarfile
import tomllib
import xml.etree.ElementTree as ET
import zipfile
from email.parser import BytesParser
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
# 7 platforms, each with an abi3 and an abi3t wheel (build.yml).
# Keys are glob patterns: the main jar is the one whose name ends in the version.
COUNTS = {".whl": 14, ".tar.gz": 1, ".tgz": 1, ".crate": 1, ".nupkg": 1, ".gem": 4}
COUNTS |= {"[0-9].jar": 1, "-sources.jar": 1, "-javadoc.jar": 1, ".pom": 1}
INSTALL = {
    "js/README.md": "npm install workclock",
    "python/README.md": "pip install workclock",
    "crates/workclock/README.md": "cargo add workclock",
    "dotnet/README.md": "dotnet add package Workclock",
    "java/README.md": "<artifactId>workclock</artifactId>",
    "ruby/README.md": "gem install workclock",
}
# The library c-package.yml builds for each platform, by .NET runtime identifier.
NATIVE = {
    "linux-x64": "libworkclock_ffi.so",
    "linux-arm64": "libworkclock_ffi.so",
    "osx-arm64": "libworkclock_ffi.dylib",
    "win-x64": "workclock_ffi.dll",
}
GEM_NATIVE = {
    "x86_64-linux-gnu": "libworkclock_ffi.so",
    "aarch64-linux-gnu": "libworkclock_ffi.so",
    "arm64-darwin": "libworkclock_ffi.dylib",
    "x64-mingw-ucrt": "workclock_ffi.dll",
}
# Notices of the Rust code linked into that library.
NOTICES = ("LICENSE-THIRD-PARTY.txt", "LICENSE-RUST-STD.html")
WASM = (
    "package.json",
    "workclock.js",
    "workclock.d.ts",
    "workclock_bg.wasm",
    "workclock_bg.wasm.d.ts",
)


def tracked(directory: str) -> dict[str, bytes]:
    """Read the committed files under `directory`, by path relative to it."""
    names = subprocess.run(
        ["git", "ls-files", "-z", directory],
        cwd=ROOT,
        check=True,
        capture_output=True,
        text=True,
    ).stdout.split("\0")
    return {
        n.removeprefix(directory + "/"): (ROOT / n).read_bytes() for n in names if n
    }


def unpack(path: Path) -> dict[str, bytes]:
    """Read the archive's files. Tarballs lose their single top directory."""
    if path.suffix == ".pom":
        return {"pom.xml": path.read_bytes()}
    if path.suffix in (".whl", ".nupkg", ".jar"):
        with zipfile.ZipFile(path) as package:
            return {
                n: package.read(n) for n in package.namelist() if not n.endswith("/")
            }
    if path.suffix == ".gem":
        with tarfile.open(path) as gem:
            metadata = gzip.decompress(gem.extractfile("metadata.gz").read())
            with tarfile.open(fileobj=gem.extractfile("data.tar.gz")) as data:
                files = {m.name: data.extractfile(m).read() for m in data if m.isfile()}
        return files | {"metadata": metadata}
    with tarfile.open(path) as tar:
        return {
            m.name.split("/", 1)[1]: tar.extractfile(m).read()
            for m in tar
            if m.isfile()
        }


def compare(
    files: dict[str, bytes], expected: dict[str, bytes], generated: set[str]
) -> list[str]:
    """Report missing, changed, empty and unexpected files.

    `expected` must match the repository; `generated` must not be empty.
    """
    errors = [
        f"missing {n}" for n in sorted((expected.keys() | generated) - files.keys())
    ]
    errors += [
        f"unexpected {n}" for n in sorted(files.keys() - expected.keys() - generated)
    ]
    errors += [
        f"{n} differs from the repository"
        for n in sorted(expected)
        if files.get(n, expected[n]) != expected[n]
    ]
    errors += [f"{n} is empty" for n in sorted(generated) if files.get(n) == b""]
    return errors


def check_npm(files: dict[str, bytes], version: str) -> list[str]:
    """Check the npm tarball."""
    sources = {
        n: data
        for n, data in tracked("js").items()
        if "/" not in n
        and (n.endswith((".js", ".d.ts")) or n in ("README.md", "package.json"))
    }
    for name in ("LICENSE", "NOTICE"):
        sources[name] = (ROOT / name).read_bytes()
    generated = {f"pkg/{t}/{f}" for t in ("bundler", "node", "web") for f in WASM} | {
        "pkg/bundler/workclock_bg.js"
    }
    errors = compare(files, sources, generated)
    found = json.loads(files.get("package.json", b"{}")).get("version")
    return errors + ([] if found == version else [f"version {found}, not {version}"])


def check_metadata(data: bytes, version: str) -> list[str]:
    """Check the core metadata, whose body is the project page on PyPI."""
    message = BytesParser().parsebytes(data)
    errors = []
    if (
        message.get_payload(decode=True).strip()
        != (ROOT / "python/README.md").read_bytes().strip()
    ):
        errors.append("the description is not python/README.md")
    if (
        message["Description-Content-Type"] is None
        or "markdown" not in message["Description-Content-Type"]
    ):
        errors.append("the description is not marked as Markdown")
    if message["Version"] != version.replace("-rc.", "rc"):
        errors.append(f"version {message['Version']}, not {version}")
    return errors


def check_wheel(files: dict[str, bytes], version: str) -> list[str]:
    """Check one wheel."""
    info = f"workclock-{version.replace('-rc.', 'rc')}.dist-info/"
    expected = {
        f"workclock/{n}": data for n, data in tracked("python/workclock").items()
    }
    for name in ("LICENSE", "NOTICE"):
        expected[f"{info}licenses/{name}"] = (ROOT / name).read_bytes()
    extensions = {
        n
        for n in files
        if n.startswith("workclock/_workclock.") and n.endswith((".so", ".pyd"))
    }
    errors = (
        [] if len(extensions) == 1 else [f"{len(extensions)} extension modules, not 1"]
    )
    # maturin bundles the C runtime library that Alpine does not install.
    runtime = {n for n in files if n.startswith("workclock.libs/libgcc_s-")}
    generated = (
        extensions | runtime | {info + n for n in ("METADATA", "WHEEL", "RECORD")}
    )
    return (
        errors
        + compare(files, expected, generated)
        + check_metadata(files.get(info + "METADATA", b""), version)
    )


def check_sdist(files: dict[str, bytes], version: str) -> list[str]:
    """Check the Python source distribution."""
    expected = {
        f"python/workclock/{n}": data for n, data in tracked("python/workclock").items()
    }
    expected |= {
        f"crates/workclock/src/{n}": data
        for n, data in tracked("crates/workclock/src").items()
    }
    for name in ("LICENSE", "NOTICE", "python/README.md"):
        expected[name] = (ROOT / name).read_bytes()
    wanted = {n: files[n] for n in expected if n in files}
    return compare(wanted, expected, set()) + check_metadata(
        files.get("PKG-INFO", b""), version
    )


def check_crate(files: dict[str, bytes], version: str) -> list[str]:
    """Check the crate."""
    expected = {
        n: data
        for n, data in tracked("crates/workclock").items()
        if n.startswith(("src/", "examples/", "benches/"))
        or n in ("README.md", "LICENSE")
    }
    manifest = (ROOT / "crates/workclock/Cargo.toml").read_bytes()
    expected["Cargo.toml.orig"] = manifest
    errors = compare(
        files, expected, {"Cargo.toml", "Cargo.lock", ".cargo_vcs_info.json"}
    )
    package = tomllib.loads(files.get("Cargo.toml", b"").decode()).get("package", {})
    if package.get("version") != version:
        errors.append(f"version {package.get('version')}, not {version}")
    if package.get("readme") != "README.md":
        errors.append("the manifest does not name README.md")
    return errors


def check_nupkg(files: dict[str, bytes], version: str) -> list[str]:
    """Check the NuGet package."""
    expected = {
        "README.md": (ROOT / "dotnet/README.md").read_bytes(),
        "LICENSE": (ROOT / "LICENSE").read_bytes(),
    }
    generated = {
        "Workclock.nuspec",
        "[Content_Types].xml",
        "_rels/.rels",
        "lib/net10.0/Workclock.dll",
    }
    generated |= {f"runtimes/{p}/native/{n}" for p, n in NATIVE.items()}
    generated |= {f"licenses/{p}/{n}" for p in NATIVE for n in NOTICES}
    # Its file name is random.
    generated |= {n for n in files if n.endswith(".psmdcp")}
    errors = compare(files, expected, generated)
    nuspec = ET.fromstring(files.get("Workclock.nuspec") or b"<package />")
    for field, wanted in (
        ("id", "Workclock"),
        ("version", version),
        ("license", "MIT"),
        ("readme", "README.md"),
    ):
        found = nuspec.findtext(f"{{*}}metadata/{{*}}{field}")
        if found != wanted:
            errors.append(f"{field} {found}, not {wanted}")
    return errors


def check_gem(files: dict[str, bytes], version: str) -> list[str]:
    """Check one platform's gem. `metadata` is its specification, in YAML."""
    metadata = files.get("metadata", b"").decode()
    platform = re.search(r"^platform: (\S+)$", metadata, re.MULTILINE)
    if platform is None or platform[1] not in GEM_NATIVE:
        return [f"unknown platform {platform and platform[1]}"]
    expected = {f"lib/{n}": data for n, data in tracked("ruby/lib").items()}
    expected["README.md"] = (ROOT / "ruby/README.md").read_bytes()
    expected["LICENSE"] = (ROOT / "LICENSE").read_bytes()
    native = (GEM_NATIVE[platform[1]], *NOTICES)
    errors = compare(
        files, expected, {"metadata"} | {f"native/{platform[1]}/{n}" for n in native}
    )
    found = re.search(r"^version: .*\n  version: (\S+)$", metadata, re.MULTILINE)
    if found is None or found[1] != version.replace("-", "."):
        errors.append(f"version {found and found[1]}, not {version}")
    if not re.search(r"^licenses:\n- MIT$", metadata, re.MULTILINE):
        errors.append("the license is not MIT")
    return errors


def check_jar(files: dict[str, bytes], _version: str) -> list[str]:
    """Check the jar. Only its file name and the pom hold the version."""
    package = "io/github/karthikbeta/workclock/"
    generated = {
        n.removesuffix(".java") + ".class"
        for n in tracked("java/src/main/java")
        if n.endswith(".java")
    }
    # Nested classes are compiled to Outer$Inner.class.
    generated |= {
        n
        for n in files
        if n.endswith(".class") and n.split("$")[0] + ".class" in generated
    }
    generated |= {f"{package}native/{p}/{n}" for p, n in NATIVE.items()}
    generated |= {f"META-INF/licenses/{p}/{n}" for p in NATIVE for n in NOTICES}
    expected = {"META-INF/LICENSE": (ROOT / "LICENSE").read_bytes()}
    return compare(files, expected, generated | {"META-INF/MANIFEST.MF"})


def check_sources(files: dict[str, bytes], _version: str) -> list[str]:
    """Check the sources jar."""
    return compare(files, tracked("java/src/main/java"), {"META-INF/MANIFEST.MF"})


def check_javadoc(files: dict[str, bytes], _version: str) -> list[str]:
    """Check that the javadoc jar has pages; javadoc decides which."""
    return [] if files.get("index.html") else ["no index.html"]


def check_pom(files: dict[str, bytes], version: str) -> list[str]:
    """Check the pom, the metadata Maven Central shows and requires."""
    errors = compare(files, {"pom.xml": (ROOT / "java/pom.xml").read_bytes()}, set())
    found = ET.fromstring(files["pom.xml"]).findtext("{*}version")
    return errors + ([] if found == version else [f"version {found}, not {version}"])


def check_readme(name: str, data: bytes) -> list[str]:
    """Catch a README that was emptied or cut in the repository itself."""
    text = data.decode()
    errors = [] if text.startswith("# ") else ["no title"]
    if len(text) < 2000:
        errors.append(f"only {len(text)} characters")
    if INSTALL[name] not in text:
        errors.append(f"no `{INSTALL[name]}`")
    return errors


CHECKS = {
    ".whl": check_wheel,
    ".tar.gz": check_sdist,
    ".tgz": check_npm,
    ".crate": check_crate,
    ".nupkg": check_nupkg,
    ".gem": check_gem,
    "[0-9].jar": check_jar,
    "-sources.jar": check_sources,
    "-javadoc.jar": check_javadoc,
    ".pom": check_pom,
}


def main(directory: Path) -> int:
    """Check every package in `directory` and print what is wrong."""
    version = tomllib.loads((ROOT / "Cargo.toml").read_text(encoding="utf-8"))[
        "workspace"
    ]["package"]["version"]
    errors = [
        f"{n}: {e}" for n in INSTALL for e in check_readme(n, (ROOT / n).read_bytes())
    ]
    for suffix, check in CHECKS.items():
        paths = sorted(directory.glob(f"*{suffix}"))
        if len(paths) != COUNTS[suffix]:
            errors.append(f"{len(paths)} {suffix} files, not {COUNTS[suffix]}")
        for path in paths:
            found = check(unpack(path), version)
            print(f"{'FAILED' if found else 'ok'}  {path.name}")
            errors += [f"{path.name}: {e}" for e in found]
    for error in errors:
        print(f"::error::{error}")
    return 1 if errors else 0


if __name__ == "__main__":
    sys.exit(main(Path(sys.argv[1])))
