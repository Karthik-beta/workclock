#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Karthik P
# SPDX-License-Identifier: MIT
"""Says what failed in CI, where, and how to reproduce it.

`explain <PR>` reports the finished workflow runs of a pull request's head
commit. `preflight` runs the quick checks here first. Both are optional, and
print JSON with --json. The ci-ok job runs `ci` when it fails.

Logs, file names and the names of a workflow's steps can come from anyone, so
they are only ever printed. The commands to run come from CHECKS.
"""

import argparse
import contextlib
import html
import io
import json
import os
import re
import shutil
import subprocess
import sys
import zipfile
from collections.abc import Iterator
from datetime import datetime, timedelta
from fnmatch import fnmatchcase
from pathlib import Path
from typing import Any, NamedTuple

from ci_jobs import ALWAYS, diff, jobs_for
from full_run import api, open_issue

LOG_LINES = 30
FLAKY_TITLE = "ci: flaky tests"  # The issue that flaky.py writes.


class Check(NamedTuple):
    """A step of ci.yml, or with the step `*` the rest of a job."""

    code: str  # Stable: never reuse or renumber one.
    kind: str
    job: str
    step: str
    reproduce: str
    fix: str
    docs: str
    quick: bool = False  # Whether preflight runs it: seconds, and no build.


TESTS = "Fix the code, or the test if DESIGN.md says otherwise."
# The first match wins.
CHECKS = [
    Check(
        "TITLE-001",
        "rule",
        "lint",
        "Commit subjects follow Conventional Commits",
        ".github/scripts/commits-check.sh titles",
        "Reword the commits. From a fork there is nothing to do: a maintainer does it.",
        "workflow",
        quick=True,
    ),
    Check(
        "DCO-001",
        "rule",
        "lint",
        "Commits are signed off under the DCO",
        ".github/scripts/commits-check.sh sign-off",
        "git rebase --signoff origin/main",
        "sign-off",
        quick=True,
    ),
    Check(
        "HUMAN-001",
        "rule",
        "lint",
        "A human has read the change",
        "test ! -e HUMAN-CHECK.md",
        "The person who opens the pull request does what the file asks and deletes it.",
        "use-of-ai",
    ),
    Check(
        "SPDX-001",
        "rule",
        "lint",
        "*spdx-check.sh",
        ".github/scripts/spdx-check.sh",
        "Start each listed file with the two SPDX comment lines.",
        "standards",
        quick=True,
    ),
    Check(
        "CHANGELOG-001",
        "rule",
        "lint",
        "*changelog.py check",
        "python3 .github/scripts/changelog.py check",
        "Correct the fragment as changelog.d/README.md shows.",
        "workflow",
        quick=True,
    ),
    Check(
        "API-001",
        "rule",
        "lint",
        "*public_api.py check",
        "python3 .github/scripts/public_api.py check",
        "If the API change is intended: python3 .github/scripts/public_api.py write",
        "rust",
        quick=True,
    ),
    Check(
        "SCRIPT-001",
        "test",
        "lint",
        "Script tests",
        'for test in .github/scripts/*_test.py; do python3 "$test"; done',
        "Fix the script, or the workflow its test reads.",
        "which-checks-run",
    ),
    Check(
        "OSV-001",
        "rule",
        "lint",
        "*osv-scanner*",
        "osv-scanner scan --recursive ./",
        "Update the dependency that has the vulnerability.",
        "dependencies",
    ),
    Check(
        "FMT-001",
        "rule",
        "lint",
        "*cargo fmt*",
        "cargo fmt --all --check",
        "cargo fmt --all",
        "rust",
        quick=True,
    ),
    Check(
        "DENY-001",
        "rule",
        "lint",
        "*cargo deny*",
        "cargo deny check",
        "Replace or update the crate it names.",
        "dependencies",
    ),
    Check(
        "MACHETE-001",
        "rule",
        "lint",
        "*cargo machete*",
        "cargo machete",
        "Remove the unused dependency.",
        "rust",
    ),
    Check(
        "RUFF-001",
        "rule",
        "lint",
        "*ruff check*",
        "uv run --no-sync ruff check",
        "uv run --no-sync ruff check --fix",
        "python",
        quick=True,
    ),
    Check(
        "RUFF-002",
        "rule",
        "lint",
        "*ruff format*",
        "uv run --no-sync ruff format --check",
        "uv run --no-sync ruff format",
        "python",
        quick=True,
    ),
    Check(
        "REUSE-001",
        "rule",
        "lint",
        "*reuse lint",
        'uvx --from "reuse[charset-normalizer]==6.3.0" reuse lint',
        "Add an SPDX header, or an entry in REUSE.toml.",
        "standards",
    ),
    Check(
        "ZIZMOR-001",
        "rule",
        "lint",
        "*zizmor*",
        "zizmor .github/",
        "Change the workflow as the finding says.",
        "workflows",
    ),
    Check(
        "POSTURE-001",
        "rule",
        "lint",
        "*posture-check.py",
        "python3 .github/scripts/posture-check.py",
        "Change the file as the message says.",
        "workflows",
        quick=True,
    ),
    # The step's name is the first line of its script.
    Check(
        "ACTIONLINT-001",
        "rule",
        "lint",
        "*actionlint*",
        "actionlint",
        "Change the workflow as the message says.",
        "workflows",
    ),
    Check(
        "CLIPPY-001",
        "rule",
        "static",
        "*cargo clippy*",
        "cargo clippy --workspace --locked --all-targets --all-features"
        " -- -D warnings -W clippy::pedantic",
        "Change the code as the lint says.",
        "rust",
    ),
    Check(
        "RUSTDOC-001",
        "rule",
        "static",
        "*cargo doc*",
        'RUSTDOCFLAGS="-D warnings"'
        " cargo doc --workspace --locked --no-deps --all-features",
        "Correct the documentation comment.",
        "rust",
    ),
    Check(
        "MYPY-001",
        "rule",
        "static",
        "*uv run mypy",
        "uv run --no-sync mypy",
        "Correct the types.",
        "python",
        quick=True,
    ),
    Check(
        "STUBTEST-001",
        "rule",
        "static",
        "*mypy.stubtest*",
        "uv run python -m mypy.stubtest workclock._workclock",
        "Make _workclock.pyi match the extension.",
        "python",
    ),
    Check(
        "MSRV-001",
        "rule",
        "static",
        "*cargo check*",
        "cargo +1.85 check -p workclock --locked --all-features",
        "Avoid what Rust 1.85 does not have.",
        "rust",
    ),
    Check(
        "COVERAGE-001",
        "rule",
        "coverage",
        "*llvm-cov report*",
        "cargo llvm-cov -p workclock --locked --all-features"
        " --fail-under-lines 90 --fail-under-regions 98",
        "Test the lines that no test reaches.",
        "rust",
    ),
    Check(
        "LINK-001",
        "rule",
        "website",
        "*lychee*",
        "",
        "Correct the links the log lists.",
        "website",
    ),
    Check(
        "RUST-001",
        "test",
        "coverage",
        "*",
        "cargo test --workspace --locked --all-features",
        TESTS,
        "rust",
    ),
    Check(
        "RUST-001",
        "test",
        "test*",
        "*",
        "cargo test --workspace --locked --all-features",
        TESTS,
        "rust",
    ),
    Check(
        "FFI-001",
        "test",
        "ffi",
        "*",
        "cargo test -p workclock-ffi --locked --all-features",
        TESTS,
        "rust",
    ),
    Check(
        "COUNT-001",
        "rule",
        "instructions",
        "*",
        "cargo bench -p workclock --bench instructions",
        "Make the slower case cheaper; the job summary has the counts.",
        "instruction-counts",
    ),
    Check(
        "ANSWER-001",
        "rule",
        "answers",
        "Compare the answers*",
        "python3 .github/scripts/answers.py compare origin/main",
        "Fix the code, or say in a changelog fragment which answers change.",
        "changed-answers",
    ),
    Check(
        "FUZZ-001",
        "test",
        "fuzz",
        "*",
        "cargo +nightly fuzz run <target> <the input the log saved>",
        "Fix the crash, and add its input to a test.",
        "fuzzing",
    ),
    Check("PYTHON-001", "test", "python-*", "*", "uv run pytest", TESTS, "python"),
    Check(
        "JS-001",
        "test",
        "wasm",
        "*",
        "cd js && npm ci && npm run build && npm run typecheck && npm test",
        TESTS,
        "javascript",
    ),
    Check(
        "EXAMPLE-001",
        "test",
        "doc-examples",
        "*",
        "cargo test -p workclock --locked --all-features --doc",
        "Correct the example in the document.",
        "development",
    ),
    Check(
        "WEBSITE-001",
        "test",
        "website",
        "*",
        "cd website && npm ci && npm run types:check && npm run build",
        TESTS,
        "website",
    ),
]


def check_for(job: str, step: str) -> Check:
    """Return the check of a step, or a general one if CHECKS has none."""
    found = next(
        (c for c in CHECKS if fnmatchcase(job, c.job) and fnmatchcase(step, c.step)),
        None,
    )
    if found and found.step != "*":
        return found
    # A step that runs an action or the runner's own work, unless listed above.
    if not step or re.match(r"(Run [\w.-]+/\S+@|Set up |Post |Complete )", step):
        return Check("INFRA-001", "infrastructure", job, step, "", "Rerun the job.", "")
    if found:
        return found
    code = re.sub(r"\W+", "-", job.split(" ")[0]).upper()
    return Check(f"{code}-000", "test", job, step, "", TESTS, "development")


def clean(text: str, limit: int = 300) -> str:
    """Leave out terminal codes and other characters that do not print."""
    text = re.sub(r"\x1b\[[0-9;?]*[A-Za-z]", "", text).replace("\t", "    ")
    return "".join(c for c in text if c.isprintable())[:limit]


def step_log(log: str, step: dict[str, Any]) -> list[str]:
    """Return what one step wrote to the log of its job."""
    start = datetime.fromisoformat(step["started_at"])
    # The API leaves out fractions of a second, which the log has.
    end = datetime.fromisoformat(step["completed_at"]) + timedelta(seconds=1)
    lines = []
    for line in log.lstrip("\ufeff").splitlines():
        stamp, _, text = line.partition(" ")
        if not re.fullmatch(r"\d{4}-\d\d-\d\dT[\d:]{8}\.\d+Z", stamp):
            continue
        if start <= datetime.fromisoformat(stamp[:19] + "Z") < end:
            lines.append(clean(text))
    # The first and last second can hold lines of the steps beside it.
    ends = [i for i, x in enumerate(lines) if x.startswith("##[error]Process compl")]
    lines = lines[: ends[-1]] if ends else lines
    heads = [i for i, x in enumerate(lines) if x.startswith("##[group]Run ")]
    lines = lines[heads[-1] :] if heads else lines
    if heads and "##[endgroup]" in lines:
        lines = lines[lines.index("##[endgroup]") + 1 :]
    return lines


def from_failure(lines: list[str]) -> list[str]:
    """Return the lines from the first sign of a failure on, or the last ones."""
    signs = (
        r"^=+ short test summary",
        r"^\W*error\b|: error\b|##\[(error|warning)\]|::error|\bERROR\b|\bFAILED\b"
        r"|^failures:|panicked at|^\W*FAIL\b|^Diff in |known vulnerabilit|egressed",
    )
    lines = [line for line in lines if line.strip()]
    for sign in signs:
        for i, line in enumerate(lines):
            if re.search(sign, line):
                return lines[i:]
    return lines[-LOG_LINES:]


def where(lines: list[str]) -> str | None:
    """Return the first file and line, or else commit, that the log names."""
    for line in lines:
        line = line.replace("\\", "/")
        for path, number in re.findall(r"([\w@./-]+\.[a-z]{1,4})[:(](\d+)", line):
            path = path.split("/work/workclock/workclock/")[-1].removeprefix("./")
            if re.search(r"^/|node_modules|site-packages|\.venv", path):
                continue
            # Some tools name files from their own directory.
            folders = ("", "js/", "website/", ".github/workflows/")
            roots = [r for r in folders if Path(r + path).is_file()]
            return f"{roots[0] if roots else ''}{path}:{number}"
    commits = (re.match(r"([0-9a-f]{7,40}) ", line) for line in lines)
    return next((found[1] for found in commits if found), None)


def failed_tests(lines: list[str]) -> list[str]:
    """Return the tests that the log of a test runner says failed."""
    signs = (
        r"test (.+?)(?: - should panic)? \.\.\. FAILED$",  # cargo test
        r"(?:FAILED|ERROR) (\S+::.+?)(?: - .*)?$",  # pytest
        r"\s*FAIL\s+(?:\S+\s+)?(\S+\.test\.ts(?: > .+)?)",  # Vitest
        r"\s*\d+\) (\[\w+\] \S .+?)[ ─]*$",  # Playwright, with the browser
    )
    found = (re.match(sign, line) for line in lines for sign in signs)
    return list(dict.fromkeys(match[1] for match in found if match))


def failing_input(lines: list[str]) -> list[str]:
    """Return the input that made a property test or a fuzz target fail."""
    signs = (
        r"minimal failing input: "  # proptest
        r"|(Failing test case|Falsifying example): "  # Hypothesis
        r"|Counterexample: "  # fast-check
        r"|Test unit written to \S*/(crash|leak|oom|timeout)-"  # libFuzzer
    )
    start = next((i for i, x in enumerate(lines) if re.search(signs, x)), len(lines))
    return lines[start : start + 6]


def failure(check: Check, job: str, step: str, lines: list[str]) -> dict[str, Any]:
    """Return one entry of the report's `failures`."""
    return {
        "code": check.code,
        "job": clean(job),
        "step": clean(step),
        "kind": check.kind,
        # The end of a test's output names the test, and only the rest the line.
        "where": where(from_failure(lines)) or where(lines),
        "tests": failed_tests(lines),
        "input": failing_input(lines),
        "log": from_failure(lines)[:LOG_LINES],
        "reproduce": check.reproduce or None,
        "fix": check.fix,
        "docs": f"CONTRIBUTING.md#{check.docs}" if check.docs else None,
    }


def job_log(job: int) -> str:
    """Return the log of a job, or nothing, and say why, if gh cannot give it."""
    path = f"repos/{os.environ['GITHUB_REPOSITORY']}/actions/jobs/{job}/logs"
    command = ["gh", "api", path]
    # gh 2.97 and later refuses a log with colour codes without this flag, and
    # an older gh does not know it. step_log takes the codes out.
    out = subprocess.run(
        [*command, "--allow-escape-sequences"], capture_output=True, check=False
    )
    if out.returncode and b"unknown flag" in out.stderr:
        out = subprocess.run(command, capture_output=True, check=False)
    if out.returncode:
        reason = clean(out.stderr.decode(errors="replace").strip())
        print(f"no log of job {job}: {reason}", file=sys.stderr)
        return ""
    return out.stdout.decode(errors="replace")


def job_failures(
    job: dict[str, Any], workflow: str, *, logs: bool = True
) -> list[dict[str, Any]]:
    """Return the failures of one job of the workflow with this path."""
    found = []
    log = job_log(job["id"]) if logs else ""
    steps = [s for s in job["steps"] if s["conclusion"] in ("failure", "cancelled")]
    for step in steps or [{"name": "", "started_at": None}]:
        timed = step["started_at"] and step.get("completed_at")
        lines = step_log(log, step) if timed else []
        check = check_for(job["name"], step["name"])
        if job["conclusion"] == "cancelled":
            check = check_for(job["name"], "")
        if "/ci.yml" not in workflow:
            name = Path(workflow.split("@")[0]).stem
            proof = "proof" if name in ("kani", "verus") else "test"
            if check.kind != "infrastructure":
                check = Check(f"{name.upper()}-000", proof, "", "", "", TESTS, "")
        elif job["name"] == "ci-ok":
            check = check._replace(fix="Read ci-ok: a job was skipped or unknown.")
        found.append(failure(check, job["name"], step["name"], lines))
    return found


def known_flaky() -> set[str]:
    """Return the tests that the open issue about flaky tests lists."""
    try:
        issue = open_issue(FLAKY_TITLE)
    except subprocess.CalledProcessError:
        return set()  # An extra: the report works without it.
    return set(re.findall(r"^- `([^`]+)`", (issue or {}).get("body") or "", re.M))


def run_failures(run: dict[str, Any], *, logs: bool = True) -> list[dict[str, Any]]:
    """Return the failures of a workflow run's latest attempt."""
    attempts = [
        api(f"actions/runs/{run['id']}/attempts/{n}/jobs?per_page=100")["jobs"]
        for n in range(1, run["run_attempt"] + 1)
    ]
    passed = {
        job["name"]
        for jobs in attempts[:-1]
        for job in jobs
        if job["conclusion"] == "success"
    }
    # A job that ran out of time counts as cancelled, and so do the jobs that
    # stopped because of a failure. ci-ok only repeats what the others say.
    failed: list[dict[str, Any]] = []
    for conclusions in (("failure", "timed_out"), ("cancelled",)):
        failed = failed or [
            job
            for job in attempts[-1]
            if job["conclusion"] in conclusions and job["name"] != "ci-ok"
        ]
    if not failed:
        failed = [job for job in attempts[-1] if job["name"] == "ci-ok"]

    failures = [
        found for job in failed for found in job_failures(job, run["path"], logs=logs)
    ]
    tests = [found for found in failures if found["kind"] == "test"]
    known = known_flaky() if any(found["tests"] for found in tests) else set()
    for found in tests:
        # Random inputs differ in each run, so what they find is real.
        if found["input"]:
            found["fix"] = "Fix the code, and add the input in the log to a test."
        elif found["tests"] and known.issuperset(found["tests"]):
            found["kind"] = "flaky"
            found["fix"] = f'Rerun it. The issue "{FLAKY_TITLE}" lists this test.'
        elif found["job"] in passed and found["job"] != "fuzz":
            found["kind"] = "flaky"
            found["fix"] = "Rerun it, and fix the test."
    return failures


def pages(path: str, key: str = "") -> Iterator[dict[str, Any]]:
    """Return every item of a list, or the list in ``key``, that has pages."""
    page = 1
    path += "&" if "?" in path else "?"
    while found := api(f"{path}per_page=100&page={page}"):
        items = found[key] if key else found
        if not items:
            return
        yield from items
        page += 1


def files(number: int) -> set[str]:
    """Return the files a pull request changes."""
    return {file["filename"] for file in pages(f"pulls/{number}/files")}


def artifact(number: int) -> bytes:
    """Return the zip file of an artifact."""
    path = f"repos/{os.environ['GITHUB_REPOSITORY']}/actions/artifacts/{number}/zip"
    return subprocess.run(["gh", "api", path], capture_output=True, check=True).stdout


def ask_command(case: int, base: str) -> str:
    """Return the command that prints a case of answers.py."""
    return f"python3 .github/scripts/answers.py ask {case} {base}"


def behaviour(run: dict[str, Any]) -> dict[str, Any] | None:
    """Return which answers changed in a run of ci.yml, if it compared them.

    The pull request's own code wrote the file, so it is checked like a log.
    """
    try:
        found = api(f"actions/runs/{run['id']}/artifacts?name=answers")["artifacts"]
        with zipfile.ZipFile(io.BytesIO(artifact(found[0]["id"]))) as files:
            facts = json.loads(files.open("answers.json").read(1_000_000))
        base = re.fullmatch("[0-9a-f]{40}", facts["base"])[0]
        return {
            "status": clean(facts["status"]),
            "summary": clean(facts["summary"], 2000),
            "notes": [clean(note) for note in facts["notes"]],
            "cases": int(facts["cases"]),
            "changed": int(facts["changed"]),
            "causes": [
                {
                    "cause": clean(row["cause"]),
                    "changed": int(row["changed"]),
                    "cases": int(row["cases"]),
                }
                for row in facts["causes"]
            ],
            "examples": [
                {k: clean(example[k], 4000) for k in ("cause", "case", "old", "new")}
                | {"reproduce": ask_command(int(example["number"]), base)}
                for example in facts["examples"][:10]
            ],
        }
    except (subprocess.CalledProcessError, zipfile.BadZipFile):
        return None
    except (LookupError, RuntimeError, TypeError, ValueError):
        return None


def report(
    runs: list[dict[str, Any]],
    head: str,
    number: int | None,
    ci_run: dict[str, Any] | None,
) -> dict[str, Any]:
    """Return the report about workflow runs of the commit ``head``."""
    behind = conflicts = None
    overlaps: list[dict[str, Any]] | None = []
    if number:
        # Extras: without the permission to read them, they stay unknown.
        try:
            behind = api(f"compare/main...{head}")["behind_by"]
            mergeable = api(f"pulls/{number}")["mergeable"]
            conflicts = None if mergeable is None else not mergeable
            ours = files(number)
            overlaps = [
                {"pr": other["number"], "files": sorted(map(clean, both))}
                for other in pages("pulls")
                if other["number"] != number and (both := ours & files(other["number"]))
            ]
        except subprocess.CalledProcessError:
            overlaps = None
    return {
        "schema": 1,
        "head": head,
        "behind_main": behind,
        "conflicts": conflicts,
        "failures": [found for run in runs for found in run_failures(run)],
        "behaviour": behaviour(ci_run) if ci_run else None,
        "overlaps": overlaps,
    }


def text(facts: dict[str, Any]) -> str:
    """Return the report for a terminal or a job summary."""
    lines = [f"head: {facts['head']}"]
    lines += [
        f"{key}: {json.dumps(facts[key])}"
        for key in ("behind_main", "conflicts")
        if facts[key] is not None
    ]
    for found in facts["failures"]:
        lines += ["", f"{found['code']} ({found['kind']}) {found['job']}"]
        lines += [
            f"  {key}: {found[key]}"
            for key in ("step", "where", "reproduce", "fix", "docs")
            if found[key]
        ]
        log = found["log"] or ["(no log here; open the job on GitHub)"]
        lines += [f"  | {line}" for line in log]
    lines += ["", *(["no failures"] if not facts["failures"] else [])]
    if found := facts["behaviour"]:
        lines += [found["summary"], *[f"  {note}" for note in found["notes"]]]
        for example in found["examples"]:
            lines += [f"  {key}: {value}" for key, value in example.items()] + [""]
    if facts["overlaps"] is None:
        lines.append("The other open pull requests could not be read.")
    for other in facts["overlaps"] or []:
        lines.append(f"#{other['pr']} also changes {', '.join(other['files'])}")
    return "\n".join(lines).rstrip() + "\n"


def ci() -> None:
    """Report the current run, from its last job."""
    number = int(os.environ["PR"]) if os.environ.get("PR") else None
    try:
        run = api(f"actions/runs/{os.environ['GITHUB_RUN_ID']}")
        facts = report([run], run["head_sha"], number, run)
    except subprocess.CalledProcessError:
        shown = "This run could not be read. Open its failed jobs for the reason.\n"
    else:
        shown = f"<pre>\n{html.escape(text(facts))}</pre>\n"
        report_json = json.dumps(facts, indent=2) + "\n"
        Path("report.json").write_text(report_json, encoding="utf-8")
    with open(os.environ["GITHUB_STEP_SUMMARY"], "a", encoding="utf-8") as summary:
        summary.write(shown)


def latest_runs(head: str) -> dict[str, dict[str, Any]]:
    """Return the newest pull request run of each workflow for a commit."""
    runs = api(f"actions/runs?head_sha={head}&event=pull_request&per_page=100")
    latest: dict[str, dict[str, Any]] = {}
    for run in runs["workflow_runs"]:  # Newest first.
        latest.setdefault(run["path"], run)
    return latest


def explain(number: int) -> dict[str, Any]:
    """Report the latest runs of a pull request's head commit."""
    head = api(f"pulls/{number}")["head"]["sha"]
    latest = latest_runs(head)
    unfinished = {"action_required": "waits for approval", "cancelled": "was cancelled"}
    for path, run in latest.items():
        if run["status"] != "completed" or run["conclusion"] in unfinished:
            state = unfinished.get(run["conclusion"], run["status"])
            print(f"{clean(path)}: {state}", file=sys.stderr)
    if not latest:
        print("no run yet; CI does not start with conflicts", file=sys.stderr)
    failed = [r for r in latest.values() if r["conclusion"] in ("failure", "timed_out")]
    ci_run = next((r for path, r in latest.items() if "/ci.yml" in path), None)
    return report(failed, head, number, ci_run)


def git(*args: str) -> str:
    """Return what a git command prints, or nothing if it fails."""
    out = subprocess.run(
        ["git", *args], capture_output=True, check=False, encoding="utf-8"
    )
    return "" if out.returncode else out.stdout


def missing(command: list[str]) -> str:
    """Return why a check cannot run here, or ''."""
    if command[0] == "uv" and not Path(".venv").exists():
        return "there is no .venv; `uv sync --locked` makes one"
    if command[0] in ("cargo", "uv") and not shutil.which(command[0]):
        return f"{command[0]} is not installed"
    return ""


def preflight() -> dict[str, Any]:
    """Run the quick checks that the changes on this branch need."""
    # In a clone of a fork, upstream is the usual name for this repository.
    names = ("upstream/main", "origin/main", "main")
    main = next((n for n in names if git("rev-parse", "--verify", "--quiet", n)), None)
    if main is None:
        sys.exit("this clone has no main branch to compare with")
    base = git("merge-base", main, "HEAD").strip()
    new = git("ls-files", "--others", "--exclude-standard", "-z").split("\0")[:-1]
    with contextlib.redirect_stdout(sys.stderr):
        jobs = ALWAYS | jobs_for(diff(base) + [("A", path) for path in new])
    env = os.environ | {"BASE": base, "HEAD": "HEAD", "PYTHONUTF8": "1"}
    failures, later = [], []
    for check in CHECKS:
        if not any(fnmatchcase(job, check.job) for job in jobs):
            continue
        if not check.quick:
            later.append(f"{check.code}: {check.reproduce or check.job}")
            continue
        command = check.reproduce.split()
        if reason := missing(command):
            print(f"skipped {check.code}: {reason}", file=sys.stderr)
            continue
        if command[0] == "python3":
            command[0] = sys.executable
        elif command[0].endswith(".sh"):
            # Git brings its own bash; on Windows `bash` can be another system's.
            command = ["git", "-c", "alias.bash=!bash", "bash", *command]
        out = subprocess.run(
            command,
            env=env,
            stdout=subprocess.PIPE,
            stderr=subprocess.STDOUT,
            check=False,
        )
        print(
            f"{'failed' if out.returncode else 'passed'} {check.code}", file=sys.stderr
        )
        if out.returncode:
            lines = [clean(x) for x in out.stdout.decode(errors="replace").splitlines()]
            failures.append(failure(check, check.job, check.reproduce, lines))
    print("left to CI:", *later, sep="\n  ", file=sys.stderr)
    return {
        "schema": 1,
        "head": git("rev-parse", "HEAD").strip(),
        "behind_main": int(git("rev-list", "--count", f"HEAD..{main}")),
        "conflicts": None,
        "failures": failures,
        "behaviour": None,
        "overlaps": [],
    }


def find_repository() -> None:
    """Set GITHUB_REPOSITORY, which `api` reads, outside GitHub Actions."""
    if "GITHUB_REPOSITORY" in os.environ:
        return
    view = ["gh", "repo", "view", "--json", "nameWithOwner", "--jq", ".nameWithOwner"]
    out = subprocess.run(view, stdout=subprocess.PIPE, check=True, encoding="utf-8")
    os.environ["GITHUB_REPOSITORY"] = out.stdout.strip()


def command_line() -> int:
    """Run the command that the arguments name."""
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    commands = parser.add_subparsers(dest="command", required=True)
    commands.add_parser("ci")
    for name in ("explain", "preflight"):
        command = commands.add_parser(name)
        command.add_argument("--json", action="store_true")
        if name == "explain":
            command.add_argument("pr", type=int)
    args = parser.parse_args()
    if args.command == "ci":
        ci()
        return 0
    if args.command == "explain":
        find_repository()
        facts = explain(args.pr)
    else:
        facts = preflight()
    sys.stdout.reconfigure(encoding="utf-8")
    print(json.dumps(facts, indent=2) if args.json else text(facts), end="")
    return 1 if facts["failures"] else 0


if __name__ == "__main__":
    sys.exit(command_line())
