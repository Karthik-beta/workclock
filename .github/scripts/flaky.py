#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Karthik P
# SPDX-License-Identifier: MIT
"""Lists the tests that passed and failed on one commit in the last 7 days.

Writes the list to the job summary and to one issue, which it opens only when
there is something in it. Uses the gh command line.

Names and log lines can come from anyone, so the issue has them as code, where
GitHub makes no link or mention of them.
"""

import base64
import os
import re
from collections import defaultdict
from datetime import UTC, date, datetime, timedelta
from pathlib import Path
from typing import Any

from ci_report import FLAKY_TITLE, clean, job_failures, pages
from full_run import api, write_issue

# Checks whose answer depends on another site.
OUTSIDE = ("LINK-001", "OSV-001", "DENY-001")
NETWORK = (
    r"ECONNRESET|ETIMEDOUT|ENOTFOUND|EAI_AGAIN|[Cc]ould not resolve host"
    r"|[Cc]onnection (reset|refused|timed out)|spurious network error"
    r"|error: 50[234]|No space left on device|received a shutdown signal"
)


def recent_runs(today: date) -> list[dict[str, Any]]:
    """Return the finished runs of the last 7 days that were not cancelled."""
    # shortcut: GitHub lists 1,000 runs a query, so split the day beyond that.
    found = {
        run["id"]: run
        for ago in range(8)
        for run in pages(
            f"actions/runs?created={today - timedelta(days=ago)}", "workflow_runs"
        )
    }
    return [
        run
        for run in found.values()
        if run["conclusion"] in ("success", "failure", "timed_out")
        # It fails for one test on purpose.
        and "/deflake.yml" not in run["path"]
    ]


def mixed_jobs(
    runs: list[dict[str, Any]],
) -> list[tuple[dict[str, Any], list[dict[str, Any]], int]]:
    """Return a run, the failed jobs and the number of passes, per job and commit."""
    groups = defaultdict(list)
    for run in runs:
        # Each run of a pull request can merge it into another main.
        code = run["id"] if run["event"] == "pull_request" else run["head_sha"]
        groups[run["path"], code].append(run)
    found = []
    for same in groups.values():
        failed = any(run["conclusion"] != "success" for run in same)
        retried = any(run["run_attempt"] > 1 for run in same)
        # One failed run says nothing about flaky tests, but can hold a find.
        if not retried and not (failed and same[0]["event"] != "pull_request"):
            continue
        jobs: dict[str, dict[str, dict[str, Any]]] = defaultdict(dict)
        for run in same:
            for n in range(1, run["run_attempt"] + 1):
                path = f"actions/runs/{run['id']}/attempts/{n}/jobs?per_page=100"
                for job in api(path)["jobs"]:
                    # A retry lists the jobs it did not repeat again.
                    jobs[job["name"]][job["started_at"]] = job
        for name, each in jobs.items():
            bad = [j for j in each.values() if j["conclusion"] == "failure"]
            passed = sum(j["conclusion"] == "success" for j in each.values())
            if bad and name != "ci-ok":
                found.append((same[0], bad, passed))
    return found


def saved(lines: list[str]) -> bool:
    """Whether the fuzzing corpus holds the input that libFuzzer printed."""
    match = re.search(r"Base64: ([\w+/]+=*)$", "\n".join(lines), re.M)
    try:
        data = base64.b64decode(match[1]) if match else b""
    except ValueError:
        return False
    seeds = [path.read_bytes().strip() for path in Path("fuzz/corpus").glob("*/*")]
    return bool(data) and (data in seeds or data.hex().encode() in seeds)


def code(text: str) -> str:
    """Return text from outside as a code span."""
    return f"`{clean(text).replace('`', chr(39))}`"


def times(count: int) -> str:
    """Return the number with "time" or "times"."""
    return f"{count} time{'' if count == 1 else 's'}"


def body(runs: list[dict[str, Any]], today: date) -> tuple[str, bool]:
    """Return the text of the issue, and whether it is worth opening one."""
    flaky: dict[str, dict[str, Any]] = {}
    finds, outside, unread = [], [], []
    for run, bad, passed in mixed_jobs(runs):
        counted = set()
        for job in bad:
            day = job["started_at"][:10]
            place = f"{code(job['name'])} on {code(', '.join(job['labels']))}"
            link = f"[{day}]({job['html_url']})"
            for found in job_failures(job, run["path"]):
                if found["input"]:
                    if not saved(found["input"]):
                        shown = "\n".join(f"      {line}" for line in found["input"])
                        finds.append(f"- {link} {place}\n\n{shown}")
                    continue
                elsewhere = (
                    found["kind"] == "infrastructure" or found["code"] in OUTSIDE
                )
                # Without its log, a failure can be a flaky test or a real one.
                if not found["log"] and not elsewhere:
                    unread.append(f"- {link} {place}: {code(found['step'])}")
                    continue
                if not passed:
                    continue
                if elsewhere or (
                    not found["tests"] and re.search(NETWORK, str(found["log"]))
                ):
                    outside.append(f"- {link} {place}: {code(found['step'])}")
                    continue
                for name in found["tests"] or [f"{found['job']}: {found['step']}"]:
                    entry = flaky.setdefault(
                        name, {"passed": 0, "places": set(), "links": []}
                    )
                    entry["places"].add(place)
                    entry["links"].append(link)
                    counted.add(name)
        for name in counted:
            flaky[name]["passed"] += passed
    # ci_report.py reads the names back from these lines.
    listed = [
        f"- {code(name)}: failed {times(len(entry['links']))} and passed"
        f" {times(entry['passed'])}, in {', '.join(sorted(entry['places']))}."
        f" Failures: {', '.join(sorted(entry['links']))}"
        for name, entry in sorted(flaky.items())
    ]
    nothing = ["Nothing to report."]
    text = [
        f"From the CI runs of {today - timedelta(days=7)} to {today}. Each week's"
        " run of `flaky.yml` replaces this text.",
        "## Tests that passed and failed on the same commit",
        "\n".join(listed or nothing),
        "## Random inputs that failed and are not in the fuzzing corpus",
        "Each is a real failure. Fix it, and save the input as a regression test.\n",
        "\n".join(finds or nothing),
        "## Failures of a runner, the network or another site",
        "These passed on the same commit, and are not flaky tests.\n",
        "\n".join(sorted(outside) or nothing),
        "## Failures whose log could not be read",
        "Nobody has judged these. The output of the run says why.\n",
        "\n".join(sorted(unread) or nothing),
    ]
    return "\n".join(text) + "\n", bool(listed or finds or unread)


def main() -> None:
    """Report the last 7 days."""
    today = datetime.now(UTC).date()
    text, found = body(recent_runs(today), today)
    with open(os.environ["GITHUB_STEP_SUMMARY"], "a", encoding="utf-8") as summary:
        summary.write(text)
    write_issue(FLAKY_TITLE, text, create=found)


if __name__ == "__main__":
    main()
