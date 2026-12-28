#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Karthik P
# SPDX-License-Identifier: MIT
"""Checks full_run.py, with a stand-in for the GitHub API.

Run from the repository root: python3 .github/scripts/full_run_test.py
"""

import contextlib
import io
import os
import re
import sys
from pathlib import Path
from typing import Any

sys.path.insert(0, str(Path(__file__).parent))
import full_run
from full_run import (
    TITLE,
    failure_body,
    open_issue,
    refusal,
    report,
    require,
    write_issue,
)


def run(event: str, conclusion: str | None, number: int = 7) -> dict[str, Any]:
    """Return a run as the API describes it."""
    return {
        "id": number,
        "event": event,
        "status": "completed" if conclusion else "in_progress",
        "conclusion": conclusion,
        "html_url": f"https://example.org/{number}",
    }


# Any green full run allows the release, whatever else ran on the commit.
for event in ("schedule", "workflow_dispatch"):
    assert not refusal([run(event, "success")], "v1.0.0", "9")
    assert not refusal([run(event, "failure"), run(event, "success")], "v1.0.0", "9")

# The partial runs of a push or a pull request never do.
for runs in ([], [run("push", "success"), run("pull_request", "success")]):
    text = refusal(runs, "v1.0.0", "9")
    assert "gh workflow run ci.yml --ref v1.0.0" in text
    assert "gh run rerun 9 --failed" in text

waiting = refusal([run("workflow_dispatch", None)], "v1.0.0", "9")
assert "has not finished: https://example.org/7" in waiting
assert "gh workflow run" not in waiting
for conclusion in ("failure", "cancelled", "timed_out"):
    text = refusal([run("schedule", conclusion)], "v1.0.0", "9")
    assert f"ended with {conclusion}" in text
    assert "gh run rerun 7 --failed" in text
    assert "gh run rerun 9 --failed" in text

JOBS = [
    {"name": name, "conclusion": conclusion, "html_url": f"https://example.org/{name}"}
    for name, conclusion in [
        ("lint", "success"),
        ("fuzz", "failure"),
        ("website", "cancelled"),
        ("doc-examples", "skipped"),
        ("ci-ok", "failure"),
        ("report", None),
    ]
]
body = failure_body(JOBS, "abc123", "https://example.org/run")
assert "abc123" in body
assert re.findall(r"^- \[([\w-]+)\]", body, re.MULTILINE) == ["fuzz", "website"]

BOT = {"login": "github-actions[bot]"}
OURS = {"number": 5, "title": TITLE, "user": BOT}

# The commands, end to end but for the network.
calls: list[tuple[str, str, Any]] = []
answers: dict[tuple[str, str], Any] = {}


def fake(path: str, method: str = "GET", body: dict[str, Any] | None = None) -> Any:  # noqa: ANN401
    """Record a call and return the answer to the part before the query."""
    calls.append((method, path, body))
    return answers[method, path.partition("?")[0]]


full_run.api = fake
answers["GET", "issues"] = [
    {**OURS, "user": {"login": "someone"}},
    {**OURS, "title": "x"},
]
assert open_issue(TITLE) is None
answers["GET", "issues"].append(OURS)
assert open_issue(TITLE) == OURS

os.environ |= {
    "GITHUB_REPOSITORY": "o/r",
    "GITHUB_SERVER_URL": "https://example.org",
    "GITHUB_SHA": "abc123",
    "GITHUB_REF_NAME": "v1.0.0",
    "GITHUB_RUN_ID": "9",
    "GITHUB_RUN_ATTEMPT": "2",
}
for conclusion, status in (("success", 0), ("failure", 1)):
    answers["GET", "actions/workflows/ci.yml/runs"] = {
        "workflow_runs": [run("schedule", conclusion)]
    }
    printed = io.StringIO()
    with contextlib.redirect_stdout(printed):
        assert require() == status
    assert "head_sha=abc123" in calls[-1][1]
    # The annotation is one line.
    assert printed.getvalue().count("\n") == 1

answers["GET", "actions/runs/9/attempts/2/jobs"] = {"jobs": JOBS}
answers["POST", "issues"] = {"number": 5}
answers["PATCH", "issues/5"] = {"number": 5}
for issues, method, path in (([], "POST", "issues"), ([OURS], "PATCH", "issues/5")):
    answers["GET", "issues"] = issues
    with contextlib.redirect_stdout(io.StringIO()):
        assert report() == 0
    assert calls[-1][:2] == (method, path)
    assert "abc123" in calls[-1][2]["body"]
answers["GET", "issues"] = []
with contextlib.redirect_stdout(io.StringIO()):
    write_issue(TITLE, "", create=False)
assert calls[-1][0] == "GET"

# release.yml asks before anything else starts.
release = Path(".github/workflows/release.yml").read_text(encoding="utf-8")
version = release.split("\n  version:\n")[1].split("\n  build:\n")[0]
assert "full_run.py require" in version
for job in ("build", "mutants"):
    assert "    needs: [version]\n" in release.split(f"\n  {job}:\n")[1][:300], job

print("full run: ok")
