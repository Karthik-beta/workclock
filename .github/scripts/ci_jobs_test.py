#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Karthik P
# SPDX-License-Identifier: MIT
"""Checks ci_jobs.py, and that the workflows use the jobs it names.

Run from the repository root: python3 .github/scripts/ci_jobs_test.py
"""

import json
import os
import re
import subprocess
import sys
import tempfile
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent))
from ci_jobs import (
    ALWAYS,
    BINDINGS,
    EVERYTHING,
    GROUPS,
    READ_BY_NAME,
    TABLE,
    groups_for,
    jobs_for,
    matches,
    problems,
    select,
)

ALL_JOBS = set().union(*GROUPS.values())
HEAVY = ALL_JOBS - {"doc-examples", "website"}

# One changed file for each kind of change, and exactly the groups it runs.
CASES = {
    "docs/adr/0001-minimum-supported-rust-version.md": "",
    "changelog.d/new.added.md": "",
    "SECURITY.md": "",
    "VERIFICATION.md": "",
    "LICENSE": "",
    ".github/ISSUE_TEMPLATE/config.yml": "",
    ".github/workflows/codeql.yml": "",
    ".github/scripts/verification-check.py": "",
    ".github/scripts/verification_check_test.py": "",
    "README.md": "examples",
    "DESIGN.md": "examples",
    "MIGRATING.md": "examples website",
    "CHANGELOG.md": "website",
    "website/content/docs/faq.mdx": "website",
    "website/content/docs/guides/open-now.mdx": "examples website",
    "website/app/docs/[[...slug]]/page.tsx": "website",
    "crates/workclock/src/engine.rs": EVERYTHING,
    "crates/workclock/tests/engine.rs": "rust core",
    "crates/workclock/tests/support/oracle.rs": EVERYTHING,
    "crates/workclock/benches/instructions.rs": "rust counts",
    "crates/workclock/examples/sla.rs": "rust",
    "tests/fixtures/design_examples.json": EVERYTHING,
    "Cargo.lock": EVERYTHING,
    "fuzz/fuzz_targets/operations.rs": "fuzz",
    "crates/workclock-ffi/src/abi.rs": f"rust ffi fuzz replay {BINDINGS}",
    "crates/workclock-ffi/benches/c_abi.c": "rust",
    "dotnet/Workclock/Workclock.csproj": "dotnet",
    "ruby/lib/workclock.rb": "ruby",
    "java/package.sh": "java",
    "crates/workclock-py/src/lib.rs": "rust types python wheel counts replay",
    "python/workclock/compat/__init__.py": "types python wheel counts replay",
    "uv.lock": "types python wheel counts replay",
    "tests/python/test_smoke.py": "types python",
    "benchmarks/python/count.py": "types python counts",
    "crates/workclock-wasm/src/lib.rs": "rust js website replay",
    "js/package-lock.json": "js website replay",
    "js/test/smoke.test.ts": "js",
    "js/test/support/fixture.ts": "js replay",
    ".github/workflows/bindings.yml": BINDINGS,
    ".github/scripts/run-host-matrix.sh": "js python",
    # No row matches these, so they run everything.
    ".github/workflows/ci.yml": EVERYTHING,
    ".github/workflows/new.yml": EVERYTHING,
    ".github/scripts/ci_jobs.py": EVERYTHING,
    ".cargo/config.toml": EVERYTHING,
    "crates/workclock-new/src/lib.rs": EVERYTHING,
    "new.md": EVERYTHING,
}
for path, expected in CASES.items():
    assert groups_for(path) == set(expected.split()), f"{path}: {groups_for(path)}"
covered = {group for groups in CASES.values() for group in groups.split()}
assert covered == set(GROUPS)

# A trivial change starts no heavy job, however many files it has.
TRIVIAL = ["docs/adr/new.md", "changelog.d/a.fixed.md", "NOTICE", "CONTRIBUTING.md"]
assert jobs_for([("M", path) for path in TRIVIAL]) == set()
assert not jobs_for([("M", "README.md"), ("M", "website/app/page.tsx")]) & HEAVY

# Mixed changes run the union, and one unknown file runs everything.
mixed = jobs_for([("M", "docs/a.md"), ("M", "ruby/lib/a.rb"), ("A", "js/test/a.ts")])
assert mixed == {"bindings", "ruby-package", "wasm"}
assert jobs_for([("M", "docs/a.md"), ("A", "unknown.txt")]) == ALL_JOBS

# A deleted file also needs the website's link check, and one that a build
# opens by name needs everything.
assert jobs_for([("D", "docs/a.md")]) == {"website"}
assert jobs_for([("D", "tests/python/test_a.py")]) >= {"website", "python-test"}
assert jobs_for([("D", "dotnet/README.md")]) == ALL_JOBS
# Moving engine code into the documentation is still a change to the engine.
assert jobs_for([("D", "crates/workclock/src/a.rs"), ("A", "docs/a.md")]) >= HEAVY

# Every pattern still matches a file, so a moved file cannot leave a dead row.
tracked = subprocess.run(
    ["git", "ls-files", "-z"], capture_output=True, check=True, encoding="utf-8"
).stdout.split("\0")[:-1]
for patterns in [patterns for patterns, _ in TABLE] + [READ_BY_NAME]:
    for pattern in patterns.split():
        assert any(matches(path, pattern) for path in tracked), f"{pattern}: no file"

# ci-ok: only the selected jobs may, and must, have passed.
OUTPUTS = {"jobs": json.dumps(["wasm"])}


def results(**changed: str) -> dict[str, dict[str, object]]:
    """Return the results ci-ok reads when only the wasm job was selected."""
    found = {"changes": "success", "lint": "success", "wasm": "success"}
    found |= {"fuzz": "skipped"} | changed
    return {
        job: {"result": result, "outputs": OUTPUTS if job == "changes" else {}}
        for job, result in found.items()
    }


assert problems(results()) == []
for job in ("changes", "lint", "wasm"):
    for result in ("failure", "cancelled", "skipped"):
        assert problems(results(**{job: result})), f"{job} {result}"
for result in ("success", "failure", "cancelled"):
    assert problems(results(fuzz=result)), f"fuzz {result}"
no_outputs = results(changes="failure", wasm="skipped")
no_outputs["changes"]["outputs"] = {}
assert problems(no_outputs)


def git(*args: str) -> None:
    """Run git in the current directory with a fixed identity."""
    identity = ["-c", "user.name=t", "-c", "user.email=t@example.org"]
    subprocess.run(["git", *identity, *args], check=True, capture_output=True)


# The changed files come from the merge commit, with a rename as two changes.
# Pushes, and checkouts that are not a merge commit, run everything.
root = Path.cwd()
# The developer's own git settings, such as signing or hooks, do not apply.
os.environ["GIT_CONFIG_GLOBAL"] = os.devnull
with tempfile.TemporaryDirectory() as scratch:
    os.chdir(scratch)
    try:
        git("init", "--initial-branch=main")
        for name in ("docs/old name.md", "ruby/a.rb"):
            Path(name).parent.mkdir()
            Path(name).write_text(f"{name}\n" * 20, encoding="utf-8")
        git("add", ".")
        git("commit", "--message=base")
        git("switch", "--create=change")
        git("mv", "ruby/a.rb", "docs/a.md")
        git("commit", "--message=change")
        os.environ["GITHUB_EVENT_NAME"] = "pull_request"
        assert select() == ALL_JOBS
        git("switch", "main")
        Path("java").mkdir()
        Path("java/base-only.java").write_text("base", encoding="utf-8")
        git("add", ".")
        git("commit", "--message=later change on the base")
        git("merge", "--no-ff", "--message=merge", "change")
        assert select() == {"bindings", "ruby-package", "website"}
        os.environ["GITHUB_EVENT_NAME"] = "push"
        assert select() == ALL_JOBS
    finally:
        os.chdir(root)


def workflow_jobs(name: str) -> dict[str, str]:
    """Return each job of a workflow with its text."""
    text = Path(".github/workflows", name).read_text(encoding="utf-8")
    parts = re.split(r"^  ([\w-]+):\n", text.split("\njobs:\n")[1], flags=re.MULTILINE)
    return dict(zip(parts[1::2], parts[2::2], strict=True))


# Every job runs on exactly the condition that the table decides.
ci = workflow_jobs("ci.yml")
bindings = workflow_jobs("bindings.yml")
in_bindings = {job for job in ALL_JOBS if job.endswith("-package")}
assert set(ci) == ALL_JOBS - in_bindings | ALWAYS | {"ci-ok"}
for job in ALL_JOBS - in_bindings:
    condition = f"contains(fromJSON(needs.changes.outputs.jobs), '{job}')"
    if job == "semver":
        condition = f"github.event_name == 'pull_request' && {condition}"
    assert f"    if: {condition}\n" in ci[job], f"{job}: wrong condition"
    assert "    needs: changes\n" in ci[job], f"{job}: must need only changes"
for job in ALWAYS:
    assert not re.search(r"^    (if|needs):", ci[job], re.MULTILINE), f"{job}: skipped"
for job in in_bindings:
    condition = f"    if: contains(fromJSON(inputs.jobs), '{job}')\n"
    assert condition in bindings[job], f"{job}: wrong condition"
for job in set(bindings) - in_bindings:
    assert "\n    if:" not in f"\n{bindings[job]}", f"{job}: has its own condition"

# ci-ok waits for all of them but semver, which is advisory.
needed = re.search(r"^    needs: \[(.*)\]$", ci["ci-ok"], re.MULTILINE)
assert needed is not None
assert set(needed[1].split(", ")) == set(ci) - {"ci-ok", "semver"}
assert "    if: always()\n" in ci["ci-ok"]

print(f"ci jobs: {len(CASES)} paths ok")
