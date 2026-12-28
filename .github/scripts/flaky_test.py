#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Karthik P
# SPDX-License-Identifier: MIT
"""Checks flaky.py, with a stand-in for the GitHub API.

Run from the repository root: python3 .github/scripts/flaky_test.py
"""

import base64
import contextlib
import io
import os
import re
import sys
import tempfile
from datetime import date
from pathlib import Path
from typing import Any

sys.path.insert(0, str(Path(__file__).parent))
import ci_report
import flaky
import full_run

TODAY = date(2026, 12, 28)
SEED = bytes.fromhex(
    Path("fuzz/corpus/operations/B1.hex").read_text(encoding="utf-8").strip()
)

runs: list[dict[str, Any]] = []
jobs: dict[tuple[int, int], list[dict[str, Any]]] = {}
logs: dict[int, list[str] | None] = {}
asked: list[str] = []
issues: list[dict[str, Any]] = []
written: list[tuple[str, str, Any]] = []


def api(path: str, method: str = "GET", body: Any = None) -> Any:  # noqa: ANN401
    """Answer from the lists above, and record what is written."""
    if method != "GET":
        written.append((method, path, body))
        return {"number": 9}
    asked.append(path)
    if path.startswith("issues"):
        return issues
    if path.startswith("actions/runs?"):
        first = path.endswith("&page=1") and f"created={TODAY}" in path
        return {"workflow_runs": runs if first else []}
    match = re.fullmatch(r"actions/runs/(\d+)/attempts/(\d+)/jobs\?.*", path)
    assert match, path
    return {"jobs": jobs[int(match[1]), int(match[2])]}


def job_log(job: int) -> str:
    """Return the log of a job, all from one second, or nothing for None."""
    found = logs.get(job, [])
    if found is None:
        return ""
    lines = ["##[group]Run tests", "##[endgroup]", *found]
    return "\n".join(f"2026-12-22T08:00:05.1Z {line}" for line in lines)


full_run.api = ci_report.api = flaky.api = api
ci_report.job_log = job_log


def add(
    attempts: list[tuple[str, str, list[str] | None]],
    *,
    name: str = "python-test (windows-latest, 3.11)",
    step: str = "Run uv run pytest",
    workflow: str = "ci",
    **facts: Any,  # noqa: ANN401
) -> None:
    """Add a run with one job, given its conclusion, its time and its log."""
    number = len(runs) + 1
    for n, (conclusion, minute, log) in enumerate(attempts, 1):
        identity = number * 10 + n
        logs[identity] = log
        at = "2026-12-22T08:00:05Z"
        done = {"name": step, "started_at": at, "completed_at": at}
        jobs[number, n] = [
            {
                "id": identity,
                "name": name,
                "conclusion": conclusion,
                "started_at": f"2026-12-22T08:{minute}:00Z",
                "labels": ["windows-latest"],
                "html_url": f"https://example.org/{identity}",
                "steps": [{**done, "conclusion": conclusion}],
            }
        ]
    runs.append(
        {
            "id": number,
            "event": "pull_request",
            "head_sha": "abc",
            "conclusion": attempts[-1][0],
            "run_attempt": len(attempts),
            "path": f".github/workflows/{workflow}.yml",
            **facts,
        }
    )


def text() -> str:
    """Return the body for the runs added so far, and forget them."""
    result, worth = flaky.body(flaky.recent_runs(TODAY), TODAY)
    listed = re.search(r"^- `|^      ", result, re.MULTILINE)
    assert worth == bool(listed or "Nothing to report." not in section(result, 4))
    runs.clear()
    return result


def section(result: str, number: int) -> str:
    """Return a list: flaky tests, inputs, other failures, unread logs."""
    return re.split("^## .*\n", result, flags=re.MULTILINE)[number]


FAILED = ["FAILED tests/python/test_a.py::test_a[x y] - assert 1 == 2"]
NAME = "tests/python/test_a.py::test_a[x y]"

# A retry that passes makes the test flaky. A job that was not repeated counts once.
add([("failure", "01", FAILED), ("success", "02", []), ("success", "02", [])])
flaky_list = section(text(), 1)
assert f"- `{NAME}`: failed 1 time and passed 1 time, in `python-test" in flaky_list
assert "on `windows-latest`" in flaky_list
assert "[2026-12-22](https://example.org/11)" in flaky_list

# Two runs of a pushed commit are the same code; those of a pull request are not.
for event, count in (("push", 1), ("pull_request", 0)):
    add([("failure", "01", FAILED)], event=event)
    add([("success", "02", [])], event=event)
    assert section(text(), 1).count("- `") == count, event

# A test that always fails is not flaky, nor is a cancelled run or a deflake run.
add([("failure", "01", FAILED), ("failure", "02", FAILED)])
add([("cancelled", "01", FAILED), ("success", "02", [])])
add([("failure", "01", FAILED)], event="push", conclusion="cancelled")
add([("success", "02", [])], event="push")
add([("failure", "01", FAILED), ("success", "02", [])], workflow="deflake")
assert text().count("Nothing to report.") == 4

# Runners, the network and other sites have their own list.
CASES = [
    ("Set up job", "python-test", []),
    ("Run uv sync --locked", "python-test", ["error: ECONNRESET"]),
    ("Run lycheeverse/lychee-action@abc", "website", ["[404] https://example.org"]),
]
for step, name, log in CASES:
    add([("failure", "01", log), ("success", "02", [])], step=step, name=name)
result = text()
assert section(result, 3).count("- [") == len(CASES)
assert "Nothing to report." in section(result, 1)
# A test that fails and also names the network is still a flaky test.
add([("failure", "01", [*FAILED, "ECONNRESET"]), ("success", "02", [])])
assert NAME in section(text(), 1)

# A failure whose log GitHub did not give is not judged, with or without a pass.
for attempts in (
    [("failure", "01", None), ("success", "02", [])],
    [("failure", "01", None)],
):
    add(attempts, event="schedule", workflow="fuzz", name="fuzz (a)")
    result = text()
    assert "Nothing to report." in section(result, 1)
    assert "https://example.org/" in section(result, 4)
# The job and the step tell what a runner or another site did, log or not.
add([("failure", "01", None), ("success", "02", [])], step="Set up job")
result = text()
assert "- [" in section(result, 3)
assert "Nothing to report." in section(result, 4)

# A random input is a real failure, with or without a pass, until it is saved.
KINDS = {
    "minimal failing input: n = 3": ["test a::b ... FAILED"],
    "E   Failing test case: test_a(": FAILED,
    "Counterexample: [100]": [" FAIL  workclock  test/a.test.ts > a > b"],
    "Test unit written to fuzz/artifacts/operations/timeout-1": ["Base64: AAAA"],
}
for sign, rest in KINDS.items():
    add([("failure", "01", [sign, *rest]), ("success", "02", [])])
    result = text()
    assert sign in section(result, 2)
    assert "Nothing to report." in section(result, 1), sign
fuzz = "Test unit written to fuzz/artifacts/operations/crash-1"
for data, count in ((SEED, 0), (SEED + b"\0", 1)):
    log = [fuzz, f"Base64: {base64.b64encode(data).decode()}"]
    add([("failure", "01", log)], event="schedule", workflow="fuzz", name="fuzz (a)")
    assert section(text(), 2).count(fuzz) == count
slow = ["Test unit written to fuzz/artifacts/operations/slow-unit-1", "Base64: AAAA"]
add([("failure", "01", slow)], event="schedule", workflow="fuzz", name="fuzz (a)")
assert "Nothing to report." in section(text(), 2)

# Text from outside stays inside one code span.
HOSTILE = "FAILED a.py::test[`@someone` \x1b[1m<b>] - no"
add([("failure", "01", [HOSTILE]), ("success", "02", [])], name="a`@b`\n- `x`")
flaky_list = section(text(), 1)
assert "- `a.py::test['@someone' <b>]`: failed" in flaky_list
assert "`a'@b'- 'x'`" in flaky_list

# The report of a failed run reads the names back.
BOT = {"login": "github-actions[bot]"}
add([("failure", "01", FAILED), ("success", "02", [])])
issue = {"number": 9, "title": ci_report.FLAKY_TITLE, "user": BOT, "body": text()}
issues.append(issue)
assert ci_report.known_flaky() == {NAME}
RUN = {"id": 1, "run_attempt": 1, "path": ".github/workflows/ci.yml"}
OTHER = "FAILED tests/python/test_a.py::test_b - no"
for log, kind in (
    (FAILED, "flaky"),
    ([*FAILED, OTHER], "test"),
    ([OTHER], "test"),
    (["Failing test case: test_a(", *FAILED], "test"),
):
    logs[11] = log
    assert [f["kind"] for f in ci_report.run_failures(RUN)] == [kind], log
issues[0] = {**issue, "user": {"login": "someone"}}
assert not ci_report.known_flaky()

# It opens an issue only if there is something in it, and updates an open one.
with tempfile.TemporaryDirectory() as folder:
    os.environ["GITHUB_STEP_SUMMARY"] = str(Path(folder) / "summary.md")
    recent = flaky.recent_runs
    flaky.recent_runs = lambda _: recent(TODAY)
    for is_open, fails, method in (
        (False, False, None),
        (True, False, "PATCH"),
        (False, True, "POST"),
        (True, True, "PATCH"),
    ):
        issues[:] = [issue] if is_open else []
        written.clear()
        if fails:
            add([("failure", "01", FAILED), ("success", "02", [])])
        with contextlib.redirect_stdout(io.StringIO()):
            flaky.main()
        runs.clear()
        assert [call[0] for call in written] == ([method] if method else [])
        assert not written or (NAME in written[0][2]["body"]) == fails

print("flaky: ok")
