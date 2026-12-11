#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Karthik P
# SPDX-License-Identifier: MIT
"""Fails on a change that would lower an OpenSSF Scorecard check.

zizmor and actionlint already check action pinning, permissions and dangerous
triggers in the workflows; this covers what they do not. Run from the
repository root: python3 .github/scripts/posture-check.py
"""

import re
import subprocess
import sys
from pathlib import Path

errors: list[str] = []


def tracked(*patterns: str) -> list[Path]:
    """Return the tracked files matching ``patterns``, or all of them."""
    out = subprocess.run(
        ["git", "ls-files", "-z", "--", *patterns],
        capture_output=True,
        check=True,
        text=True,
    ).stdout
    return [Path(p) for p in out.split("\0") if p]


def fail(where: str, message: str) -> None:
    """Record a problem to report at the end."""
    errors.append(f"{where}: {message}")


# Pinned-Dependencies: installs in CI must be pinned by hash.
INSTALL_RULES = [
    (
        re.compile(
            r"(?<![\w-])(?<!uv )pip3? install(?!.*(--require-hashes|--no-index))"
        ),
        "pip install needs --require-hashes or --no-index",
    ),
    (re.compile(r"\bnpm (install|i)\b"), "use npm ci from a lockfile, not npm install"),
    (
        re.compile(r"\b(curl|wget)\b[^|#]*\|\s*(sudo\s+)?(ba)?sh\b"),
        "do not pipe a download into a shell",
    ),
]
for path in tracked(".github/*.yml", ".github/*.yaml", ".github/*.sh", "*Dockerfile*"):
    for number, line in enumerate(path.read_text(encoding="utf-8").splitlines(), 1):
        if line.lstrip().startswith("#"):
            continue
        for pattern, message in INSTALL_RULES:
            if pattern.search(line):
                fail(f"{path}:{number}", message)

# Token-Permissions: every workflow starts read-only.
for path in tracked(".github/workflows/*.yml"):
    text = path.read_text(encoding="utf-8")
    top = re.search(r"^permissions:(.*(?:\n  .*)*)", text, re.MULTILINE)
    if top is None:
        fail(str(path), "no top-level permissions")
    elif re.search(r":\s*write|write-all", top.group(1)):
        fail(str(path), "top-level permissions must be read-only; grant writes per job")

# Binary-Artifacts: no executables or compiled files in the repository.
BINARY = re.compile(
    r"\.(exe|dll|so|dylib|pyd|pyc|pyo|jar|class|wasm|whl|o|a|lib|obj|bin|msi|deb|rpm)$",
    re.IGNORECASE,
)
for path in tracked():
    if BINARY.search(path.name):
        fail(str(path), "binary artifact in the repository")

# Checks that depend on files being there.
REQUIRED = {
    "SECURITY.md": "Security-Policy",
    "LICENSE": "License",
    ".github/dependabot.yml": "Dependency-Update-Tool",
    ".github/workflows/scorecard.yml": "the Scorecard badge",
}
for name, check in REQUIRED.items():
    if not Path(name).is_file():
        fail(name, f"missing; {check} needs it")
if not tracked("fuzz/fuzz_targets/*.rs"):
    fail("fuzz/fuzz_targets", "no fuzz targets; Fuzzing needs them")

# SAST: CodeQL must run on every pull request and push to main.
codeql = Path(".github/workflows/codeql.yml")
text = codeql.read_text(encoding="utf-8") if codeql.is_file() else ""
for trigger in ("pull_request:", "push:"):
    if trigger not in text:
        fail(str(codeql), f"CodeQL must run on {trigger.rstrip(':')}")
if re.search(r"^\s+paths(-ignore)?:", text, re.MULTILINE):
    fail(str(codeql), "a path filter would leave commits unscanned")

# Signed-Releases and SLSA Build L3: the reusable build workflow signs the
# provenance, and the release checks that signer and attaches the bundle
# under the names Scorecard reads.
build = Path(".github/workflows/build.yml").read_text(encoding="utf-8")
if "actions/attest-build-provenance" not in build:
    fail("build.yml", "must sign build provenance with actions/attest-build-provenance")
release = Path(".github/workflows/release.yml").read_text(encoding="utf-8")
for needle in (
    "uses: ./.github/workflows/build.yml",
    "--signer-workflow",
    ".intoto.jsonl",
    ".sigstore.json",
):
    if needle not in release:
        fail("release.yml", f"must contain {needle}")

for error in errors:
    print(f"::error::{error}")
sys.exit(1 if errors else 0)
