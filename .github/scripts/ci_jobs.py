#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Karthik P
# SPDX-License-Identifier: MIT
"""Decides which jobs of ci.yml a pull request needs, from the files it changes.

`select` writes the jobs to GITHUB_OUTPUT. `check`, run by the ci-ok job, fails
unless each of them passed and every other job was skipped. Pushes to main run
every job, and so does a file that no row of TABLE matches.
"""

import json
import os
import subprocess
import sys
from collections.abc import Iterable
from fnmatch import fnmatchcase

# Jobs that always run, on every pull request and push.
ALWAYS = {"changes", "lint"}

# Each group of checks and its jobs in ci.yml. The last three are jobs of
# bindings.yml, which builds the native libraries whenever it runs.
GROUPS = {
    "rust": {"clippy", "test", "docs"},
    "core": {"coverage", "msrv", "semver"},
    "counts": {"instructions"},
    "fuzz": {"fuzz"},
    "ffi": {"ffi-c", "ffi-miri", "ffi-asan"},
    "types": {"python-lint"},
    "python": {"python-test", "python-free-threaded"},
    "wheel": {"reproducible"},
    "js": {"wasm"},
    "replay": {"replay"},
    "website": {"website"},
    "examples": {"doc-examples"},
    "native": {"bindings"},
    "dotnet": {"bindings", "dotnet-package"},
    "ruby": {"bindings", "ruby-package"},
    "java": {"bindings", "java-package"},
}
EVERYTHING = " ".join(GROUPS)
BINDINGS = "native dotnet ruby java"

# Paths and the groups that can notice a change to them; the first match wins,
# and `*` also matches `/`. An empty row leaves only the ALWAYS jobs, which
# suits a file that no build or test reads, or that only `lint` or a workflow
# with its own trigger reads.
TABLE: list[tuple[str, str]] = [
    # Documentation whose code a test runs, or that the website includes.
    ("README.md crates/workclock/README.md python/README.md js/README.md", "examples"),
    ("DESIGN.md", "examples"),
    ("MIGRATING.md", "examples website"),
    ("CHANGELOG.md benchmarks/README.md benchmarks/RESULTS.md", "website"),
    ("website/content/docs/guides/*", "examples website"),
    ("docs/support-policy.md", "website"),
    # Other documentation and repository metadata.
    ("AGENTS.md ARCHITECTURE.md CODE_OF_CONDUCT.md CONTRIBUTING.md", ""),
    ("GOVERNANCE.md ROADMAP.md SECURITY.md VERIFICATION.md", ""),
    ("docs/* changelog.d/* skills/* study/* spec/*.md tests/fixtures/*.md", ""),
    ("fuzz/README.md dotnet/README.md ruby/README.md java/README.md", ""),
    ("LICENSE NOTICE LICENSES/* crates/workclock/LICENSE REUSE.toml", ""),
    ("CITATION.cff context7.json deny.toml .coderabbit.yaml .editorconfig", ""),
    (".github/ISSUE_TEMPLATE/* .github/PULL_REQUEST_TEMPLATE.md", ""),
    (".github/CODEOWNERS .github/allowed_signers .github/dependabot.yml", ""),
    (".github/scorecard-baseline.json", ""),
    # Workflows and scripts. ci.yml and this script match no row.
    (".github/workflows/bindings.yml .github/workflows/c-package.yml", BINDINGS),
    (".github/workflows/benchmarks.yml .github/workflows/build.yml", ""),
    (".github/workflows/c-abi-benchmark.yml .github/workflows/codeql.yml", ""),
    (".github/workflows/conformance.yml .github/workflows/fuzz.yml", ""),
    (".github/workflows/deep-properties.yml .github/workflows/kani.yml", ""),
    (".github/workflows/mutants.yml .github/workflows/registry-check.yml", ""),
    (".github/workflows/release.yml .github/workflows/scorecard.yml", ""),
    (".github/workflows/verus.yml .github/workflows/website.yml", ""),
    (".github/scripts/licenses*.py", BINDINGS),
    (".github/scripts/changelog*.py", "types"),
    (".github/scripts/npm-install-check.sh", "js"),
    (".github/scripts/replay-conformance.sh", "replay"),
    (".github/scripts/run-host-matrix.sh", "js python"),
    (".github/scripts/package_check*.py .github/scripts/registry_readme*.py", ""),
    (".github/scripts/posture-check.py .github/scripts/spdx-check.sh", ""),
    (".github/scripts/scorecard-ratchet.py .github/scripts/study_test.py", ""),
    (".github/scripts/mutants-gate.py .github/scripts/kani-control.sh", ""),
    (".github/scripts/verification*check*.py .github/scripts/verus-controls.sh", ""),
    (".github/scripts/install-check.sh", ""),
    (".github/scripts/contract_check*.py .github/scripts/support_check*.py", ""),
    (".github/scripts/public_api*.py", ""),
    ("spec/baseline-v1.json", ""),
    (".cargo/mutants.toml verification/*", ""),
    # The engine. Every binding is built from its sources and fixtures.
    ("crates/workclock/tests/support/*", EVERYTHING),
    ("crates/workclock/tests/conformance.rs", EVERYTHING),
    ("crates/workclock/tests/*", "rust core"),
    ("crates/workclock/benches/*", "rust counts"),
    ("crates/workclock/examples/*", "rust"),
    ("crates/workclock/* Cargo.toml Cargo.lock tests/fixtures/*", EVERYTHING),
    ("fuzz/*", "fuzz"),
    # The bindings.
    ("crates/workclock-ffi/benches/* crates/workclock-ffi/examples/*", "rust"),
    ("crates/workclock-ffi/*", f"rust ffi fuzz replay {BINDINGS}"),
    ("dotnet/*", "dotnet"),
    ("ruby/*", "ruby"),
    ("java/*", "java"),
    ("crates/workclock-py/*", "rust types python wheel counts replay"),
    ("python/* pyproject.toml uv.lock", "types python wheel counts replay"),
    (
        "tests/python/replay_conformance.py tests/python/support/*",
        "types python replay",
    ),
    ("tests/python/* examples/python/*", "types python"),
    ("spec/schedule-v1.schema.json .github/pandas-2.3.txt", "python"),
    ("benchmarks/python/*", "types python counts"),
    ("benchmarks/compare_instructions.py", "types counts"),
    ("benchmarks/*.py", "types"),
    ("crates/workclock-wasm/*", "rust js website replay"),
    ("js/test/replay-conformance.ts js/test/support/*", "js replay"),
    ("js/test/* js/bench/* js/examples/* js/vitest.config.ts", "js"),
    ("js/*", "js website replay"),
    ("website/*", "website"),
]

# Documentation that a build or test opens by name, so removing it can break one.
READ_BY_NAME = (
    "README.md */README.md LICENSE NOTICE crates/workclock/LICENSE "
    "DESIGN.md MIGRATING.md CHANGELOG.md benchmarks/RESULTS.md"
)


def matches(path: str, patterns: str) -> bool:
    """Whether ``path`` matches one of the space-separated ``patterns``."""
    return any(fnmatchcase(path, pattern) for pattern in patterns.split())


def groups_for(path: str, *, deleted: bool = False) -> set[str]:
    """Return the groups that can notice a change to ``path``."""
    if deleted and matches(path, READ_BY_NAME):
        return set(GROUPS)
    groups = next((g for patterns, g in TABLE if matches(path, patterns)), EVERYTHING)
    # The website links to files on main, and its job checks those links.
    return set(groups.split()) | ({"website"} if deleted else set())


def jobs_for(changes: Iterable[tuple[str, str]]) -> set[str]:
    """Return the jobs for (git status letter, path) pairs."""
    groups: set[str] = set()
    for status, path in changes:
        found = groups_for(path, deleted=status == "D")
        print(f"{status} {path}: {' '.join(sorted(found)) or 'lint only'}")
        groups |= found
    return set().union(*(GROUPS[group] for group in groups))


def changed_files() -> list[tuple[str, str]]:
    """Return what the checked-out merge commit changes on the base branch."""
    # Without rename detection, a rename is a deletion and an addition.
    diff = ["git", "diff", "--name-status", "--no-renames", "-z", "HEAD^1", "HEAD"]
    # A checkout that is not a pull request's merge commit has no second parent.
    subprocess.run(["git", "rev-parse", "--verify", "HEAD^2"], check=True)
    out = subprocess.run(diff, capture_output=True, check=True, encoding="utf-8").stdout
    fields = out.split("\0")[:-1]
    if not fields:
        raise ValueError("the pull request changes no files")
    return list(zip(fields[::2], fields[1::2], strict=True))


def select() -> set[str]:
    """Return the jobs this run needs: all of them unless a rule says otherwise."""
    everything = set().union(*GROUPS.values())
    if os.environ["GITHUB_EVENT_NAME"] != "pull_request":
        return everything
    try:
        return jobs_for(changed_files())
    except (subprocess.CalledProcessError, ValueError) as error:
        print(f"::warning::running every job, because the changes are unknown: {error}")
        return everything


def problems(needs: dict[str, dict[str, object]]) -> list[str]:
    """Return what is wrong with the results of the jobs ci-ok needs."""
    outputs = needs["changes"]["outputs"]
    selected = ALWAYS | set(
        json.loads(outputs.get("jobs") or "[]") if isinstance(outputs, dict) else []
    )
    return [
        f"{job}: {need['result']}, expected "
        + ("success" if job in selected else "skipped")
        for job, need in needs.items()
        if need["result"] != ("success" if job in selected else "skipped")
    ]


if __name__ == "__main__":
    if sys.argv[1:] == ["select"]:
        jobs = json.dumps(sorted(select()))
        print(f"jobs: {jobs}")
        with open(os.environ["GITHUB_OUTPUT"], "a", encoding="utf-8") as output:
            output.write(f"jobs={jobs}\n")
    elif sys.argv[1:] == ["check"]:
        errors = problems(json.loads(os.environ["NEEDS"]))
        for error in errors:
            print(f"::error::{error}")
        sys.exit(1 if errors else 0)
    else:
        sys.exit("usage: ci_jobs.py select|check")
