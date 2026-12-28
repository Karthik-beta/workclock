#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Karthik P
# SPDX-License-Identifier: MIT
"""Runs one test up to 50 times and reports how often it fails.

deflake.yml sets SUITE, TEST and RUNS. TEST has to be a name that the suite's
own runner lists. The output of the first failure goes to deflake-trace.txt.
"""

import os
import re
import subprocess
import sys
import time
from pathlib import Path

from ci_report import clean, failing_input

MAX_RUNS = 50
BUDGET = 40 * 60  # Seconds for all runs, within the time limit of the job.
ONE_RUN = 10 * 60
CARGO = "cargo test --workspace --locked --all-features --lib --bins --tests --"
VITEST = "node node_modules/vitest/vitest.mjs"
# The directory, the command that lists the tests, and what a line of it holds.
SUITES = {
    "rust": (".", f"{CARGO} --list", r"(.+): test"),
    "python": (".", "uv run --no-sync pytest --collect-only -q", r"(\S+::.+)"),
    "javascript": ("js", f"{VITEST} list", r"\[\w+\] (\S+\.test\.ts > .+)"),
}


def command(suite: str, test: str) -> list[str]:
    """Return the command that runs one test of the list."""
    if suite == "rust":
        return [*CARGO.split(), "--exact", test]
    if suite == "python":
        return ["uv", "run", "--no-sync", "pytest", test]
    file, _, name = test.partition(" > ")
    return [*VITEST.split(), "run", file, "-t", f"^{re.escape(name)}$"]


def tests(suite: str) -> set[str]:
    """Return the names of the suite's tests."""
    folder, listing, line = SUITES[suite]
    out = subprocess.run(
        listing.split(), cwd=folder, stdout=subprocess.PIPE, check=True
    ).stdout.decode(errors="replace")
    found = (re.fullmatch(line, clean(text)) for text in out.splitlines())
    return {match[1] for match in found if match}


def run_once(suite: str, test: str) -> tuple[bool, str]:
    """Return whether the test passed, and its output."""
    log = Path("deflake-run.txt")
    with log.open("wb") as out:
        try:
            code = subprocess.run(
                command(suite, test),
                cwd=SUITES[suite][0],
                stdout=out,
                stderr=subprocess.STDOUT,
                timeout=ONE_RUN,
                check=False,
            ).returncode
        except subprocess.TimeoutExpired:
            code = 1
            out.write(f"\nstopped after {ONE_RUN} seconds\n".encode())
    text = log.read_text(encoding="utf-8", errors="replace")
    # The runners also succeed when their filter matches no test.
    if code == 0 and not re.search(r"\b[1-9]\d* passed", text):
        sys.exit(f"the test did not run:\n{text}")
    return code == 0, text


def main() -> int:
    """Run the test and write the job summary."""
    suite, test, runs = os.environ["SUITE"], os.environ["TEST"], os.environ["RUNS"]
    if not runs.isdecimal() or not 1 <= int(runs) <= MAX_RUNS:
        sys.exit(f"RUNS has to be a number from 1 to {MAX_RUNS}")
    if suite not in SUITES:
        sys.exit(f"SUITE has to be one of {', '.join(SUITES)}")
    if test not in tests(suite):
        sys.exit(f"the {suite} suite lists no test with this name")

    done = failed = 0
    note = ""
    end = time.monotonic() + BUDGET
    while done < int(runs) and time.monotonic() < end:
        passed, text = run_once(suite, test)
        done += 1
        print(f"run {done}: {'passed' if passed else 'failed'}", flush=True)
        if not passed and not failed:
            Path("deflake-trace.txt").write_text(text, encoding="utf-8")
            if failing_input([clean(line) for line in text.splitlines()]):
                note = "The first failure has a random input: a real case, not flaky.\n"
        failed += not passed

    runs_word = "run" if done == 1 else "runs"
    result = f"{failed} of {done} {runs_word} failed ({failed / done:.0%})"
    if done < int(runs):
        result += f"; the time ran out before the other {int(runs) - done}"
    print(result)
    with open(os.environ["GITHUB_STEP_SUMMARY"], "a", encoding="utf-8") as summary:
        summary.write(f"`{test}` ({suite}): {result}\n{note}")
    return int(failed > 0 or done < int(runs))


if __name__ == "__main__":
    sys.exit(main())
