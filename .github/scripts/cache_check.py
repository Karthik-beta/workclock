#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Karthik P
# SPDX-License-Identifier: MIT
"""Warns about a job that restores its whole Rust cache and still compiles crates.

rust-cache does not save a cache that matched in full, so when a job starts to
build something else under the same key, it builds that again in every run. The
ci-ok job runs this on main. It only warns.
"""

import os
import re
import subprocess
from concurrent.futures import ThreadPoolExecutor
from typing import Any

from full_run import api

ALLOWED = 10


def compiled(log: str) -> int:
    """Count the crates from elsewhere that a job compiled after a full match."""
    log = re.sub(r"\x1b\[[0-9;]*m", "", log)
    if "full match: true" not in log:
        return 0
    # Cargo adds the path to a crate of this repository, and a URL to one from git.
    crates = r"^\S+ +(?:Compiling|Checking) \S+ v\S+(?: \(https?:.*\))?\r?$"
    return len(re.findall(crates, log, re.MULTILINE))


def job_log(job: dict[str, Any]) -> str:
    """Return the log of a finished job, or nothing if GitHub does not have it."""
    path = f"repos/{os.environ['GITHUB_REPOSITORY']}/actions/jobs/{job['id']}/logs"
    out = subprocess.run(["gh", "api", path], stdout=subprocess.PIPE, check=False)
    return out.stdout.decode(errors="replace")


def main() -> None:
    """Check every job of the current run that passed."""
    run, attempt = os.environ["GITHUB_RUN_ID"], os.environ["GITHUB_RUN_ATTEMPT"]
    jobs = [
        job
        for job in api(f"actions/runs/{run}/attempts/{attempt}/jobs?per_page=100")[
            "jobs"
        ]
        if job["conclusion"] == "success"
        and any("rust-cache@" in step["name"] for step in job["steps"])
    ]
    with ThreadPoolExecutor() as pool:
        counts = list(pool.map(lambda job: compiled(job_log(job)), jobs))
    warnings = [
        f"{job['name']}: compiled {count} crates that its cache should hold. "
        "If the next run on main says so too, give its rust-cache step a new key."
        for job, count in zip(jobs, counts, strict=True)
        if count > ALLOWED
    ]
    for warning in warnings:
        print(f"::warning::{warning}")
    if warnings:
        with open(os.environ["GITHUB_STEP_SUMMARY"], "a", encoding="utf-8") as summary:
            summary.write("### Caches that no longer fit\n\n")
            summary.writelines(f"- {warning}\n" for warning in warnings)


if __name__ == "__main__":
    main()
