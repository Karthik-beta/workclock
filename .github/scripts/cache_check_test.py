#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Karthik P
# SPDX-License-Identifier: MIT
"""Checks cache_check.py, with a stand-in for the GitHub API.

Run from the repository root: python3 .github/scripts/cache_check_test.py
"""

import contextlib
import io
import os
import sys
import tempfile
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent))
import cache_check
from cache_check import ALLOWED, compiled

TIME = "2026-12-28T08:19:57.3871608Z "


def log(match: str, crates: int) -> str:
    """Return the log of a job that compiled this many crates from elsewhere."""
    lines = [f'... Restored from cache key "v0-rust-test" full match: {match}.']
    lines += [
        f"\x1b[1m\x1b[92m   Compiling\x1b[0m dep{n} v1.0.{n}" for n in range(crates)
    ]
    lines += [
        "   Compiling workclock v0.6.0 (/home/runner/work/workclock/workclock/crates)",
        r"   Compiling workclock v0.6.0 (D:\a\workclock\workclock\crates\workclock)",
        "    Finished `test` profile [optimized + debuginfo] target(s) in 1m 02s",
    ]
    return "\r\n".join(TIME + line for line in lines)


assert compiled(log("true", 87)) == 87
assert compiled(log("true", 0)) == 0
assert compiled(log("false", 87)) == 0
assert compiled("") == 0
from_git = "    Checking a v1.0.0 (https://example.org/a#0123456)"
assert compiled(f"{log('true', 1)}\n{TIME}{from_git}") == 2

LOGS = {
    "test (ubuntu-latest)": log("true", ALLOWED + 1),
    "static": log("true", ALLOWED),
    "fuzz": log("false", 200),
}
steps = [{"name": "Run Swatinem/rust-cache@d1527c8"}]
jobs = [
    {"id": 1, "name": name, "conclusion": "success", "steps": steps} for name in LOGS
]
# Not finished, and without a Rust cache.
jobs += [
    {"id": 1, "name": "ci-ok", "conclusion": None, "steps": steps},
    {"id": 1, "name": "lint", "conclusion": "success", "steps": []},
]
cache_check.api = lambda _: {"jobs": jobs}
cache_check.job_log = lambda job: LOGS[job["name"]]
# GitHub would show the warnings of this test on every run.
with (
    tempfile.TemporaryDirectory() as scratch,
    contextlib.redirect_stdout(io.StringIO()),
):
    summary = Path(scratch, "summary.md")
    os.environ |= {
        "GITHUB_RUN_ID": "7",
        "GITHUB_RUN_ATTEMPT": "1",
        "GITHUB_STEP_SUMMARY": str(summary),
    }
    cache_check.main()
    text = summary.read_text(encoding="utf-8")
    assert text.count("\n- ") == 1
    assert f"- test (ubuntu-latest): compiled {ALLOWED + 1} crates" in text
    summary.unlink()
    jobs.pop(0)
    cache_check.main()
    assert not summary.exists()

print("cache check: ok")
