#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Karthik P
# SPDX-License-Identifier: MIT
"""Decides which jobs of ci.yml a run needs, and on which platforms.

A pull request or a push to main needs the jobs that the files it changes can
affect; a file that no row of TABLE matches needs every job. A full run, which
is any other event, adds the FULL_ONLY jobs and the other LEGS. Only pull
requests have the PULL_REQUEST_ONLY jobs.

`select` writes the choice to GITHUB_OUTPUT. `check`, run by the ci-ok job, fails
unless each chosen job passed and every other job was skipped.
"""

import json
import os
import subprocess
import sys
from collections.abc import Iterable
from fnmatch import fnmatchcase

# Jobs that always run. The others start only when they pass.
ALWAYS = {"lint"}

# Each group of checks and its jobs in ci.yml.
GROUPS = {
    "rust": {"static", "coverage"},
    "counts": {"instructions"},
    "fuzz": {"fuzz"},
    "ffi": {"ffi"},
    "types": {"static"},
    "python": {"python-test"},
    "js": {"wasm"},
    "replay": {"wasm"},
    "website": {"website"},
    "examples": {"doc-examples"},
    "bindings": {"bindings"},
    "answers": {"answers"},
}
EVERYTHING = " ".join(GROUPS)
# The website uses the engine and the fixture only through what js/ and
# website/ build. website.yml builds it again for each such change on main, and
# full runs check it.
ENGINE = " ".join(group for group in GROUPS if group != "website")
# The engine's fixtures and shared test code cannot change its answers.
SHARED_TESTS = " ".join(group for group in ENGINE.split() if group != "answers")

# Jobs that only full runs have.
FULL_ONLY = {"test", "python-free-threaded", "reproducible"}

# Jobs that compare a pull request with main.
PULL_REQUEST_ONLY = {"answers"}

# The matrix of a job on pull requests and pushes, and what full runs add.
LEGS: dict[str, tuple[list[object], list[object]]] = {
    # Linux on the oldest and the newest Python, the other systems on one each.
    "python-test": (
        [
            {"os": "ubuntu-latest", "python": "3.11"},
            {"os": "ubuntu-latest", "python": "3.15"},
            {"os": "macos-latest", "python": "3.15"},
            {"os": "windows-latest", "python": "3.11"},
        ],
        [
            {"os": "macos-latest", "python": "3.11"},
            {"os": "windows-latest", "python": "3.15"},
        ],
    ),
    # Where bindings.yml tests the packages.
    "bindings": (
        ["ubuntu-latest", "macos-latest", "windows-latest"],
        ["ubuntu-24.04-arm"],
    ),
}

# The jobs that together run every test of doc-examples.
SUITES = {"coverage", "python-test", "wasm"}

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
    ("CITATION.cff context7.json deny.toml .editorconfig", ""),
    (".github/ISSUE_TEMPLATE/* .github/PULL_REQUEST_TEMPLATE.md", ""),
    ("*HUMAN-CHECK.md", ""),
    (".github/CODEOWNERS .github/allowed_signers .github/dependabot.yml", ""),
    (".github/scorecard-baseline.json", ""),
    # Workflows and scripts. ci.yml and this script match no row.
    (".github/workflows/bindings.yml .github/workflows/c-package.yml", "bindings"),
    (".github/workflows/benchmarks.yml .github/workflows/build.yml", ""),
    (".github/workflows/c-abi-benchmark.yml .github/workflows/codeql.yml", ""),
    (".github/workflows/conformance.yml .github/workflows/fuzz.yml", ""),
    (".github/workflows/links.yml .github/scripts/full_run*.py", ""),
    (".github/scripts/cache_check*.py", ""),
    (".github/scripts/answers*.py", "answers"),
    (".github/scripts/ci_report*.py .github/scripts/commits-check.sh", ""),
    (".github/workflows/pr-bot.yml .github/scripts/pr_bot*.py", ""),
    (".github/scripts/land*.py", ""),
    (".github/workflows/flaky.yml .github/scripts/flaky*.py", ""),
    (".github/workflows/deflake.yml .github/scripts/deflake*.py", ""),
    (".github/workflows/deep-properties.yml .github/workflows/kani.yml", ""),
    (".github/workflows/mutants.yml .github/workflows/registry-check.yml", ""),
    (".github/workflows/release.yml .github/workflows/scorecard.yml", ""),
    (".github/workflows/verus.yml .github/workflows/website.yml", ""),
    (".github/scripts/licenses*.py .github/scripts/test-gem.sh", "bindings"),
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
    ("crates/workclock/tests/support/*", SHARED_TESTS),
    ("crates/workclock/tests/conformance.rs", SHARED_TESTS),
    ("tests/fixtures/replay_c_abi.py", ENGINE),
    ("crates/workclock/tests/*", "rust"),
    ("crates/workclock/benches/*", "rust counts"),
    ("crates/workclock/examples/*", "rust"),
    ("crates/workclock/public-api.txt tests/fixtures/*", SHARED_TESTS),
    ("crates/workclock/* Cargo.toml Cargo.lock", ENGINE),
    ("fuzz/*", "fuzz"),
    # The bindings.
    ("crates/workclock-ffi/benches/* crates/workclock-ffi/examples/*", "rust"),
    (
        "crates/workclock-ffi/src/* crates/workclock-ffi/Cargo.toml",
        "rust ffi fuzz replay bindings answers",
    ),
    ("crates/workclock-ffi/*", "rust ffi fuzz replay bindings"),
    ("dotnet/* ruby/* java/*", "bindings"),
    ("crates/workclock-py/*", "rust types python counts replay"),
    ("python/* pyproject.toml uv.lock", "types python counts replay"),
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
    return without_repeats(set().union(*(GROUPS[group] for group in groups)))


def without_repeats(jobs: set[str]) -> set[str]:
    """Leave out doc-examples when the full suites run its tests too."""
    return jobs - {"doc-examples"} if jobs >= SUITES else jobs


def diff(*revisions: str) -> list[tuple[str, str]]:
    """Return the (git status letter, path) pairs of a git diff."""
    # Without rename detection, a rename is a deletion and an addition.
    command = ["git", "diff", "--name-status", "--no-renames", "-z", *revisions]
    out = subprocess.run(
        command, capture_output=True, check=True, encoding="utf-8"
    ).stdout
    fields = out.split("\0")[:-1]
    return list(zip(fields[::2], fields[1::2], strict=True))


def changed_files() -> list[tuple[str, str]]:
    """Return what the checked-out commit changes on the base branch."""
    base = os.environ.get("BEFORE")
    if os.environ["GITHUB_EVENT_NAME"] == "pull_request":
        # A checkout that is not a pull request's merge commit has no second parent.
        subprocess.run(["git", "rev-parse", "--verify", "HEAD^2"], check=True)
        base = "HEAD^1"
    # A push that creates the branch has no commit before it, only zeros.
    subprocess.run(["git", "rev-parse", "--verify", f"{base}^{{commit}}"], check=True)
    if changes := diff(f"{base}", "HEAD"):
        return changes
    raise ValueError("no files change")


def select() -> tuple[set[str], dict[str, list[object]]]:
    """Return the jobs this run needs and the matrix of each job that has one."""
    everything = without_repeats(set().union(*GROUPS.values()))
    if os.environ["GITHUB_EVENT_NAME"] not in ("pull_request", "push"):
        jobs = (everything | FULL_ONLY) - PULL_REQUEST_ONLY
        return jobs, {job: a + b for job, (a, b) in LEGS.items()}
    legs = {job: pull_request for job, (pull_request, _) in LEGS.items()}
    try:
        jobs = jobs_for(changed_files())
    except (subprocess.CalledProcessError, ValueError) as error:
        print(f"::warning::running every job, because the changes are unknown: {error}")
        jobs = everything
    if os.environ["GITHUB_EVENT_NAME"] == "push":
        jobs -= PULL_REQUEST_ONLY
    return jobs, legs


def problems(needs: dict[str, dict[str, object]]) -> list[str]:
    """Return what is wrong with the results of the jobs ci-ok needs."""
    if (lint := needs["lint"]["result"]) != "success":
        return [f"lint: {lint}, so no other job started"]
    outputs = needs["lint"]["outputs"]
    assert isinstance(outputs, dict)
    selected = ALWAYS | set(json.loads(outputs.get("jobs") or "[]"))
    # On a fork, a failing lint has the result success and no `passed` output.
    failed = [] if outputs.get("passed") == "true" else ["lint: a check failed"]
    return failed + [
        f"{job}: {need['result']}, expected "
        + ("success" if job in selected else "skipped")
        for job, need in needs.items()
        if need["result"] != ("success" if job in selected else "skipped")
    ]


if __name__ == "__main__":
    if sys.argv[1:] == ["select"]:
        jobs, legs = select()
        chosen = f"jobs={json.dumps(sorted(jobs))}\nlegs={json.dumps(legs)}\n"
        print(chosen)
        with open(os.environ["GITHUB_OUTPUT"], "a", encoding="utf-8") as output:
            output.write(chosen)
    elif sys.argv[1:] == ["check"]:
        errors = problems(json.loads(os.environ["NEEDS"]))
        for error in errors:
            print(f"::error::{error}")
        sys.exit(1 if errors else 0)
    else:
        sys.exit("usage: ci_jobs.py select|check")
