#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Karthik P
# SPDX-License-Identifier: MIT
"""Checks ci_jobs.py, and that the workflows use the jobs it names.

Run from the repository root: python3 .github/scripts/ci_jobs_test.py
"""

import contextlib
import io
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
    ENGINE,
    EVERYTHING,
    FULL_ONLY,
    GROUPS,
    LEGS,
    PULL_REQUEST_ONLY,
    READ_BY_NAME,
    SHARED_TESTS,
    TABLE,
    groups_for,
    jobs_for,
    matches,
    problems,
    select,
)

TABLE_JOBS = set().union(*GROUPS.values())
# coverage, python-test and wasm run the tests of doc-examples too.
ALL_JOBS = TABLE_JOBS - {"doc-examples"}
HEAVY = ALL_JOBS - {"website"}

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
    "crates/workclock/src/engine.rs": ENGINE,
    "crates/workclock/tests/engine.rs": "rust",
    "crates/workclock/tests/support/oracle.rs": SHARED_TESTS,
    "crates/workclock/benches/instructions.rs": "rust counts",
    "crates/workclock/examples/sla.rs": "rust",
    "tests/fixtures/design_examples.json": SHARED_TESTS,
    "Cargo.lock": ENGINE,
    "fuzz/fuzz_targets/operations.rs": "fuzz",
    "crates/workclock-ffi/src/abi.rs": "rust ffi fuzz replay bindings answers",
    "crates/workclock-ffi/tests/client.c": "rust ffi fuzz replay bindings",
    "crates/workclock-ffi/benches/c_abi.c": "rust",
    "dotnet/Workclock/Workclock.csproj": "bindings",
    "ruby/lib/workclock.rb": "bindings",
    "java/package.sh": "bindings",
    "crates/workclock-py/src/lib.rs": "rust types python counts replay",
    "python/workclock/compat/__init__.py": "types python counts replay",
    "uv.lock": "types python counts replay",
    "tests/python/test_smoke.py": "types python",
    "benchmarks/python/count.py": "types python counts",
    "crates/workclock-wasm/src/lib.rs": "rust js website replay",
    "js/package-lock.json": "js website replay",
    "js/test/smoke.test.ts": "js",
    "js/test/support/fixture.ts": "js replay",
    ".github/workflows/bindings.yml": "bindings",
    ".github/scripts/run-host-matrix.sh": "js python",
    ".github/scripts/answers.py": "answers",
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
assert mixed == {"bindings", "wasm"}
assert jobs_for([("M", "docs/a.md"), ("A", "unknown.txt")]) == ALL_JOBS

# The tests that read documentation run once: alone, or in the full suites.
assert jobs_for([("M", "README.md"), ("M", "ruby/a.rb")]) == {
    "bindings",
    "doc-examples",
}
assert "doc-examples" not in jobs_for([("M", "README.md"), ("M", "Cargo.lock")])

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
OUTPUTS = {"jobs": json.dumps(["wasm"]), "passed": "true"}


def results(**changed: str) -> dict[str, dict[str, object]]:
    """Return the results ci-ok reads when only the wasm job was selected."""
    found = {"lint": "success", "wasm": "success"}
    found |= {"fuzz": "skipped"} | changed
    return {
        job: {"result": result, "outputs": OUTPUTS if job == "lint" else {}}
        for job, result in found.items()
    }


assert problems(results()) == []
for job in ("lint", "wasm"):
    for result in ("failure", "cancelled", "skipped"):
        assert problems(results(**{job: result})), f"{job} {result}"
for result in ("success", "failure", "cancelled"):
    assert problems(results(fuzz=result)), f"fuzz {result}"
no_outputs = results()
no_outputs["lint"]["outputs"] = {}
assert problems(no_outputs)
# On a fork the other jobs run when lint fails, which ci-ok still reports.
on_fork = results()
on_fork["lint"]["outputs"] = {"jobs": OUTPUTS["jobs"]}
assert problems(on_fork) == ["lint: a check failed"]
# When lint fails, the jobs it held back are not reported as well.
assert len(problems(results(lint="failure", wasm="skipped"))) == 1


def git(*args: str) -> None:
    """Run git in the current directory with a fixed identity."""
    identity = ["-c", "user.name=t", "-c", "user.email=t@example.org"]
    subprocess.run(["git", *identity, *args], check=True, capture_output=True)


# The changed files come from the merge commit or the push, with a rename as two
# changes. If git cannot tell them, every job runs; a full run also has the
# FULL_ONLY jobs and every leg.
FEW = {job: legs for job, (legs, _) in LEGS.items()}
root = Path.cwd()
# The developer's own git settings, such as signing or hooks, do not apply.
os.environ["GIT_CONFIG_GLOBAL"] = os.devnull
# GitHub would show the warnings of this test on every run.
with (
    tempfile.TemporaryDirectory() as scratch,
    contextlib.redirect_stdout(io.StringIO()),
):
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
        assert select() == (ALL_JOBS, FEW)
        git("switch", "main")
        Path("java").mkdir()
        Path("java/base-only.java").write_text("base", encoding="utf-8")
        git("add", ".")
        git("commit", "--message=later change on the base")
        git("merge", "--no-ff", "--message=merge", "change")
        assert select() == ({"bindings", "website"}, FEW)
        os.environ["GITHUB_EVENT_NAME"] = "push"
        # A push of several commits counts them all, from the commit before it.
        os.environ["BEFORE"] = "HEAD^1^1"
        assert select() == ({"bindings", "website"}, FEW)
        for unknown in ("", "0" * 40):
            os.environ["BEFORE"] = unknown
            assert select() == (ALL_JOBS - PULL_REQUEST_ONLY, FEW)
        for event in ("schedule", "workflow_dispatch"):
            os.environ["GITHUB_EVENT_NAME"] = event
            jobs, legs = select()
            assert jobs == (ALL_JOBS | FULL_ONLY) - PULL_REQUEST_ONLY
            assert {job: len(found) for job, found in legs.items()} == {
                "python-test": 6,
                "bindings": 4,
            }
    finally:
        os.chdir(root)


def workflow_jobs(name: str) -> dict[str, str]:
    """Return each job of a workflow with its text."""
    text = Path(".github/workflows", name).read_text(encoding="utf-8")
    parts = re.split(r"^  ([\w-]+):\n", text.split("\njobs:\n")[1], flags=re.MULTILINE)
    return dict(zip(parts[1::2], parts[2::2], strict=True))


# Every job runs on exactly the condition that the table decides, once lint passed.
ci = workflow_jobs("ci.yml")
assert set(ci) == TABLE_JOBS | FULL_ONLY | ALWAYS | {"ci-ok", "report"}
for job in TABLE_JOBS | FULL_ONLY:
    condition = f"contains(fromJSON(needs.lint.outputs.jobs), '{job}')"
    assert f"    if: {condition}\n" in ci[job], f"{job}: wrong condition"
    assert "    needs: lint\n" in ci[job], f"{job}: must need only lint"
for job in ALWAYS:
    assert not re.search(r"^    (if|needs):", ci[job], re.MULTILINE), f"{job}: skipped"
for job in LEGS:
    assert f"fromJSON(needs.lint.outputs.legs).{job}" in ci[job], f"{job}: own legs"

# ci-ok waits for all of them.
needed = re.search(r"^    needs: \[(.*)\]$", ci["ci-ok"], re.MULTILINE)
assert needed is not None
assert set(needed[1].split(", ")) == set(ci) - {"ci-ok", "report"}
assert "    if: always()\n" in ci["ci-ok"]

# The account runs 20 jobs at once, so a change to the engine takes no more:
# the chosen jobs with their legs, and in bindings.yml an archive for each
# platform and the packages. lint is over before they start, and ci-ok waits
# for them all.
archives = workflow_jobs("c-package.yml")["package"].count("            target: ")
runners = archives + 1
runners += sum(len(FEW.get(job, [job])) for job in jobs_for([("M", "Cargo.lock")]))
assert (archives, runners) == (4, 19), f"{runners} jobs for a change to the engine"

# The fuzz job restores the corpus of every target.
targets = subprocess.run(
    [sys.executable, "fuzz/seed_corpus.py", "--list-targets"],
    capture_output=True,
    check=True,
    encoding="utf-8",
).stdout
restored = re.findall(r"path: fuzz/evolved/(\w+)\n", ci["fuzz"])
assert sorted(restored) == sorted(json.loads(targets))

# A release never takes a tool from a cache: only ci.yml asks for that.
for name in ("bindings.yml", "c-package.yml"):
    text = Path(".github/workflows", name).read_text(encoding="utf-8")
    declared = text.split("      cache-tools:\n")[1].split("type: boolean")[0]
    assert "default: false" in declared, name
    for step in re.split(r"^      - ", text, flags=re.MULTILINE):
        if "actions/cache" in step:
            assert re.search(r"^ +if: inputs\.cache-tools && ", step, re.M), name
for name in ("build.yml", "release.yml"):
    text = Path(".github/workflows", name).read_text(encoding="utf-8")
    assert not re.search("cache-tools|actions/cache|rust-cache", text), name

# A pull request that changes a script of the release starts release.yml.
workflows = {
    name: Path(".github/workflows", name).read_text(encoding="utf-8")
    for name in ("release.yml", "build.yml", "bindings.yml", "c-package.yml")
}
paths = re.findall(r"^      - (\.github/scripts/.*)$", workflows["release.yml"], re.M)
for name, text in workflows.items():
    for script in re.findall(r"\.github/scripts/[\w.-]+", text.split("\njobs:\n")[1]):
        assert matches(script, " ".join(paths)), f"{name}: {script} is not in paths"

print(f"ci jobs: {len(CASES)} paths ok")
