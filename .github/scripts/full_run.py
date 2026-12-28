#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Karthik P
# SPDX-License-Identifier: MIT
"""Requires or reports a full run of ci.yml: a scheduled or a manual one.

`require` fails, with the commands to run, unless the commit of the tag being
released has a green full run. `report` opens an issue for the full run that
failed on main, or updates the open one. Both use the gh command line.
"""

import json
import os
import subprocess
import sys
from typing import Any

EVENTS = ("schedule", "workflow_dispatch")
TITLE = "ci: the full run on main fails"


def refusal(runs: list[dict[str, Any]], tag: str, release: str) -> str:
    """Return why ``runs``, of the tag's commit, do not allow a release, or ''."""
    full = [run for run in runs if run["event"] in EVENTS]
    if any(run["conclusion"] == "success" for run in full):
        return ""
    again = (
        f"When it is green, start this release again: gh run rerun {release} --failed"
    )
    # The API returns the newest run first.
    if not full:
        return (
            f"the commit of {tag} has no full CI run. "
            f"Start one: gh workflow run ci.yml --ref {tag}\n{again}"
        )
    run = full[0]
    if run["status"] != "completed":
        return f"the full CI run of {tag} has not finished: {run['html_url']}\n{again}"
    return (
        f"the full CI run of {tag} ended with {run['conclusion']}: {run['html_url']}\n"
        f"If the code is not at fault: gh run rerun {run['id']} --failed\n{again}\n"
        "If it is, fix it on main and release the next version."
    )


def failure_body(jobs: list[dict[str, Any]], commit: str, run_url: str) -> str:
    """Return the text of the issue about a failed full run."""
    failed = [
        f"- [{job['name']}]({job['html_url']}): {job['conclusion']}"
        for job in jobs
        # The run is still going, so this job has no conclusion yet.
        if job["conclusion"] not in ("success", "skipped", None)
        and job["name"] != "ci-ok"
    ]
    return "\n".join(
        [
            f"The [full CI run]({run_url}) failed on `main` at {commit}.",
            "",
            *failed,
            "",
            "Each full run that fails updates this issue. Close it when one passes.",
        ]
    )


def api(path: str, method: str = "GET", body: dict[str, Any] | None = None) -> Any:  # noqa: ANN401
    """Call the GitHub API for this repository."""
    command = ["gh", "api", "--method", method]
    if body is not None:
        command += ["--input", "-"]
    out = subprocess.run(
        [*command, f"repos/{os.environ['GITHUB_REPOSITORY']}/{path}"],
        input=None if body is None else json.dumps(body),
        stdout=subprocess.PIPE,
        check=True,
        encoding="utf-8",
    ).stdout
    return json.loads(out)


def open_issue(title: str) -> dict[str, Any] | None:
    """Return the open issue that an earlier report wrote."""
    # Anyone can open an issue with this title, so the author counts too.
    return next(
        (
            issue
            for issue in api("issues?state=open&labels=area:ci&per_page=100")
            if issue["title"] == title
            and issue["user"]["login"] == "github-actions[bot]"
        ),
        None,
    )


def write_issue(title: str, body: str, *, create: bool = True) -> None:
    """Update the open issue with this title, or open one."""
    if issue := open_issue(title):
        api(f"issues/{issue['number']}", "PATCH", {"body": body})
    elif create:
        new = {"title": title, "body": body, "labels": ["type:bug", "area:ci"]}
        issue = api("issues", "POST", new)
    print(f"reported in #{issue['number']}" if issue else "nothing to report")


def require() -> int:
    """Fail unless the commit has a green full run."""
    commit = os.environ["GITHUB_SHA"]
    runs = api(f"actions/workflows/ci.yml/runs?head_sha={commit}&per_page=100")
    reason = refusal(
        runs["workflow_runs"],
        os.environ["GITHUB_REF_NAME"],
        os.environ["GITHUB_RUN_ID"],
    )
    if reason:
        # An annotation holds one line, with the others encoded.
        print("::error::" + reason.replace("\n", "%0A"))
        return 1
    print(f"{commit} has a green full CI run")
    return 0


def report() -> int:
    """Open or update the issue about the current run."""
    run = os.environ["GITHUB_RUN_ID"]
    attempt = os.environ["GITHUB_RUN_ATTEMPT"]
    jobs = api(f"actions/runs/{run}/attempts/{attempt}/jobs?per_page=100")["jobs"]
    server, repository = (
        os.environ["GITHUB_SERVER_URL"],
        os.environ["GITHUB_REPOSITORY"],
    )
    body = failure_body(
        jobs, os.environ["GITHUB_SHA"], f"{server}/{repository}/actions/runs/{run}"
    )
    write_issue(TITLE, body)
    return 0


if __name__ == "__main__":
    commands = {"require": require, "report": report}
    if len(sys.argv) != 2 or sys.argv[1] not in commands:
        sys.exit("usage: full_run.py require|report")
    sys.exit(commands[sys.argv[1]]())
