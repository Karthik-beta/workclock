#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Karthik P
# SPDX-License-Identifier: MIT
"""Checks that the built packages hold what the repository says they should.

Usage: python3 .github/scripts/package_check.py DIR

DIR holds every file a release publishes: the wheels, the sdist, the npm
tarball and the crate. Each must carry its README and license unchanged, the
workspace's version, and every source file, with nothing left over. Registries
never let a published version be replaced, so this runs before publishing.
"""

import json
import subprocess
import sys
import tarfile
import tomllib
import zipfile
from email.parser import BytesParser
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
# 7 platforms, each with an abi3 and an abi3t wheel (build.yml).
COUNTS = {".whl": 14, ".tar.gz": 1, ".tgz": 1, ".crate": 1}
INSTALL = {
    "js/README.md": "npm install workclock",
    "python/README.md": "pip install workclock",
    "crates/workclock/README.md": "cargo add workclock",
}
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
    if path.suffix == ".whl":
        with zipfile.ZipFile(path) as wheel:
            return {n: wheel.read(n) for n in wheel.namelist() if not n.endswith("/")}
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
