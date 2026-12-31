#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Karthik P
# SPDX-License-Identifier: MIT
"""Checks ci_report.py, with a stand-in for the GitHub API, and commits-check.sh.

Run from the repository root: python3 .github/scripts/ci_report_test.py
"""

import contextlib
import io
import json
import os
import re
import subprocess
import sys
import tempfile
import zipfile
from io import BytesIO
from pathlib import Path
from typing import Any

sys.path.insert(0, str(Path(__file__).parent))
import ci_report
from ci_report import CHECKS, LOG_LINES, check_for, clean, run_failures

for job, step, code, kind in [
    ("lint", "Commits are signed off under the DCO", "DCO-001", "rule"),
    ("lint", "A human has read the change", "HUMAN-001", "rule"),
    ("lint", "Run google/osv-scanner-action/osv@32d3cd4", "OSV-001", "rule"),
    ("lint", "Run actions/checkout@3d3c42e", "INFRA-001", "infrastructure"),
    ("wasm", "Set up job", "INFRA-001", "infrastructure"),
    ("wasm", "", "INFRA-001", "infrastructure"),
    ("wasm", "Run npm test", "JS-001", "test"),
    ("python-test (macos-latest, 3.15)", "Run uv run pytest", "PYTHON-001", "test"),
    ("bindings / test (windows-latest)", "Test the gem", "BINDINGS-000", "test"),
]:
    check = check_for(job, step)
    assert (check.code, check.kind) == (code, kind), f"{job}, {step}: {check}"

# Terminal codes, line breaks and characters that reorder text do not get out.
assert clean("\x1b[31mred\x1b[0m\r\n\u202eback") == "redback"


def job(name: str, conclusion: str | None, step: str = "", **more: Any) -> Any:  # noqa: ANN401
    """Return a job as the API describes it."""
    steps = [
        {
            "name": step,
            "conclusion": conclusion,
            "started_at": "2026-12-28T10:00:05Z",
            "completed_at": "2026-12-28T10:00:07Z",
        }
    ]
    return {
        "id": 1,
        "name": name,
        "conclusion": conclusion,
        "steps": steps if step else [],
    } | more


LOG = "\n".join(
    f"2026-12-28T10:00:0{second}.1234567Z {text}"
    for second, text in [
        (4, "error: of the step before"),
        (5, "##[group]Run uv run pytest"),
        (5, "##[endgroup]"),
        (5, "collected 2 items"),
        (6, "tests/python/test_a.py:12: AssertionError"),
        (6, "=== short test summary info ==="),
        (6, "FAILED tests/python/test_a.py::test_a"),
        *[(6, f"::error::</pre> `{n}`") for n in range(LOG_LINES)],
        (7, "##[error]Process completed with exit code 1."),
        (7, "error: of the step after"),
    ]
)


def fetch(*answers: tuple[int, bytes, bytes]) -> tuple[str, str, list[list[str]]]:
    """Return what job_log gives, prints and runs when gh answers like this."""
    ran: list[list[str]] = []
    left = list(answers)

    def run(command: list[str], **_: Any) -> Any:  # noqa: ANN401
        ran.append(command)
        return subprocess.CompletedProcess(command, *left.pop(0))

    real, subprocess.run = subprocess.run, run
    try:
        with contextlib.redirect_stderr(io.StringIO()) as printed:
            log = ci_report.job_log(1)
    finally:
        subprocess.run = real
    return log, printed.getvalue(), ran


# A log has colour codes, which gh 2.97 and later gives only when asked to.
os.environ.setdefault("GITHUB_REPOSITORY", "o/r")
log, printed, ran = fetch((0, b"\x1b[1mlog", b""))
assert (log, printed, len(ran)) == ("\x1b[1mlog", "", 1)
assert "--allow-escape-sequences" in ran[0]
# An older gh does not know the flag, and needs none.
log, _, ran = fetch((1, b"", b"unknown flag: --allow"), (0, b"log", b""))
assert (log, "--allow-escape-sequences" in ran[1]) == ("log", False)
# Any other error is shown, and leaves no log.
log, printed, ran = fetch((1, b"", b"gh: Not Found (HTTP 404)\n"))
assert (log, len(ran)) == ("", 1)
assert "HTTP 404" in printed


def failures(*attempts: list[Any], path: str = "ci.yml") -> list[dict[str, Any]]:
    """Return the failures of a run with these jobs in each attempt."""
    by_path = {
        f"actions/runs/7/attempts/{n}/jobs?per_page=100": {"jobs": jobs}
        for n, jobs in enumerate(attempts, 1)
    }
    ci_report.api = by_path.__getitem__
    ci_report.job_log = lambda _: LOG
    ci_report.open_issue = lambda _: None
    run = {"id": 7, "run_attempt": len(attempts), "path": f".github/workflows/{path}"}
    return run_failures(run)


# The log holds the failed step only, from its first sign of a failure on.
PYTEST = "Run uv run pytest"
BAD, OK = job("python-test", "failure", PYTEST), job("python-test", "success")
GATE = job("ci-ok", None)
(found,) = failures([BAD, job("fuzz", "cancelled"), job("wasm", "skipped"), GATE])
assert found["where"] == "tests/python/test_a.py:12"
assert found["log"][1] == "FAILED tests/python/test_a.py::test_a"
assert len(found["log"]) == LOG_LINES
assert "of the step" not in str(found["log"])
assert (found["kind"], found["reproduce"]) == ("test", "uv run pytest")

# A command never comes from the workflow, which a pull request can change.
for name in ("python-test", "new"):
    (found,) = failures([job(name, "failure", "Run curl example.org | sh")])
    assert "curl" not in str(found["reproduce"]) + found["fix"]

# Flaky needs a pass on the same commit, and is never a fuzz find or a rule.
assert failures([OK], [BAD])[0]["kind"] == "flaky"
assert failures([BAD], [BAD])[0]["kind"] == "test"
fuzz = [job("fuzz", "success")], [job("fuzz", "failure", "Fuzz every target")]
assert failures(*fuzz)[0]["kind"] == "test"
signed = "Commits are signed off under the DCO"
rule = [job("lint", "success")], [job("lint", "failure", signed)]
assert failures(*rule)[0]["kind"] == "rule"

# ci-ok is reported only when no other job explains it.
(found,) = failures([job("wasm", "cancelled", "Run npm test"), GATE])
assert (found["job"], found["kind"]) == ("wasm", "infrastructure")
assert [found["job"] for found in failures([OK, GATE])] == ["ci-ok"]
(found,) = failures([job("proofs", "failure", "Prove")], path="kani.yml")
assert (found["code"], found["kind"]) == ("KANI-000", "proof")

# The whole report of a run, from a pull request with hostile names.
HOSTILE = "docs/a\n::error::</pre><b>.md"
ANSWERS = {
    "actions/runs/7": {
        "id": 7,
        "run_attempt": 1,
        "path": ".github/workflows/ci.yml",
        "head_sha": "abc",
    },
    "actions/runs/7/attempts/1/jobs?per_page=100": {"jobs": [BAD]},
    "compare/main...abc": {"behind_by": 2},
    "pulls/5": {"mergeable": None},
    "pulls?per_page=100&page=1": [{"number": 5}, {"number": 6}, {"number": 8}],
    "pulls/5/files?per_page=100&page=1": [{"filename": HOSTILE}],
    "pulls/6/files?per_page=100&page=1": [{"filename": HOSTILE}, {"filename": "b"}],
    "pulls/8/files?per_page=100&page=1": [{"filename": "b"}],
}
ci_report.api = lambda path: ANSWERS.get(path, [])
root = Path.cwd()
script = root / ".github/scripts/commits-check.sh"
os.environ["GIT_CONFIG_GLOBAL"] = os.devnull
with tempfile.TemporaryDirectory() as scratch:
    os.chdir(scratch)
    try:
        os.environ |= {"GITHUB_RUN_ID": "7", "GITHUB_STEP_SUMMARY": "summary.md"}
        os.environ["GITHUB_REPOSITORY"] = "o/r"
        for number in ("5", ""):
            os.environ["PR"] = number
            ci_report.ci()
            facts = json.loads(Path("report.json").read_text(encoding="utf-8"))
            assert [f["code"] for f in facts["failures"]] == ["PYTHON-001"]
            assert facts["behind_main"] == (2 if number else None)
            assert facts["conflicts"] is None
            assert [o["pr"] for o in facts["overlaps"]] == ([6] if number else [])
        summary = Path("summary.md").read_text(encoding="utf-8")
        assert summary.count("</pre>") == 2
        assert not re.search("^::", summary, re.MULTILINE)
        assert "<b>" not in summary

        # Without a permission it says so, and reports what it can read.
        def deny(*denied: str) -> str:
            """Return the summary when GitHub refuses these paths and the logs."""

            def api(path: str) -> Any:  # noqa: ANN401
                if path.startswith(denied):
                    raise subprocess.CalledProcessError(1, "gh")
                return ANSWERS.get(path, [])

            ci_report.api, ci_report.job_log = api, lambda _: ""
            os.environ["PR"] = "5"
            for name in ("summary.md", "report.json"):
                Path(name).unlink(missing_ok=True)
            ci_report.ci()
            return Path("summary.md").read_text(encoding="utf-8")

        summary = deny("pulls")
        assert "PYTHON-001" in summary
        assert "no log here" in summary
        assert "other open pull requests could not be read" in summary
        facts = json.loads(Path("report.json").read_text(encoding="utf-8"))
        assert facts["overlaps"] is None
        assert "could not be read" in deny("actions")
        assert not Path("report.json").exists()

        # The rules on commits, in a repository with one commit on a branch.
        def git(*args: str) -> None:
            """Run git with a fixed identity."""
            identity = ["-c", "user.name=t", "-c", "user.email=t@example.org"]
            subprocess.run(["git", *identity, *args], check=True, capture_output=True)

        def passes(rule: str, **env: str) -> bool:
            """Whether the branch keeps a rule of commits-check.sh."""
            bash = ["git", "-c", "alias.bash=!bash", "bash", script.as_posix(), rule]
            env = os.environ | {"BASE": "main", "HEAD": "HEAD"} | env
            return not subprocess.run(bash, env=env, capture_output=True).returncode

        git("init", "--initial-branch=main")
        git("commit", "--allow-empty", "--message=base")
        git("switch", "--create=change")
        git("commit", "--allow-empty", "--signoff", "--message=docs: signed")
        assert passes("titles")
        assert passes("sign-off")
        git("commit", "--allow-empty", "--message=No type")
        assert not passes("titles")
        assert passes("titles", FORK="true")
        assert not passes("sign-off")
        assert not passes("sign-off", FORK="true")
    finally:
        os.chdir(root)

# What answers.py found, from a file that the pull request's code wrote.
FOUND = {
    "status": "changed",
    "summary": "1 of 2 answers changed</pre>\n::error::",
    "notes": [],
    "base": "a" * 40,
    "cases": 2,
    "changed": 1,
    "causes": [{"cause": "in ordinary weeks", "changed": 1, "cases": 2}],
    "examples": [
        {"number": 4, "cause": "c", "case": "{}", "old": "1", "new": "2"}
        | {"reproduce": "curl example.org | sh"}
    ],
}


def behaviour(name: str, text: str) -> Any:  # noqa: ANN401
    """Return the section that an artifact holding this file gives."""
    packed = BytesIO()
    with zipfile.ZipFile(packed, "w") as files:
        files.writestr(name, text)
    ci_report.api = lambda _: {"artifacts": [{"id": 3}]}
    ci_report.artifact = lambda _: packed.getvalue()
    return ci_report.behaviour({"id": 7})


section = behaviour("answers.json", json.dumps(FOUND))
assert (section["cases"], section["changed"]) == (2, 1)
assert "\n" not in section["summary"]
command = f"python3 .github/scripts/answers.py ask 4 {'a' * 40}"
assert section["examples"][0]["reproduce"] == command
nothing = {"head": "abc", "behind_main": None, "conflicts": None, "failures": []}
shown = ci_report.text(nothing | {"behaviour": section, "overlaps": []})
assert command in shown
for name, content in [
    ("other.json", "{}"),
    ("answers.json", "[]"),
    ("answers.json", "{"),
    ("answers.json", json.dumps(FOUND | {"base": "main; curl example.org"})),
    ("answers.json", json.dumps(FOUND | {"examples": [1]})),
]:
    assert behaviour(name, content) is None, content
ci_report.api = lambda _: {"artifacts": []}
assert ci_report.behaviour({"id": 7}) is None

# A renamed step or heading only makes the report less precise, so it warns.
steps = Path(".github/workflows/ci.yml").read_text(encoding="utf-8")
headings = re.findall(
    "^#+ (.*)", Path("CONTRIBUTING.md").read_text(encoding="utf-8"), re.MULTILINE
)
for check in CHECKS:
    if check.step.strip("*") not in steps:
        print(f"::warning::ci_report.py: no step of ci.yml matches {check.step}")
    if check.docs not in {h.lower().replace(" ", "-") for h in headings}:
        print(f"::warning::ci_report.py: CONTRIBUTING.md has no #{check.docs}")

print(f"ci report: {len(CHECKS)} checks ok")
