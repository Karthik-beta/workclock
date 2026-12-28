#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Karthik P
# SPDX-License-Identifier: MIT
"""Checks deflake.py, with a stand-in for the test runners.

Run from the repository root: python3 .github/scripts/deflake_test.py
"""

import contextlib
import io
import os
import re
import sys
import tempfile
from pathlib import Path
from subprocess import CompletedProcess
from typing import Any

sys.path.insert(0, str(Path(__file__).parent))
import deflake

LISTS = {
    "cargo": "schedule::tests::adds: test\nbench: benchmark\n2 tests, 1 benchmark\n",
    "uv": "tests/python/test_a.py::test_a[x y]\n\n1 test collected in 0.06s\n",
    "node": "[workclock] test/a.test.ts > between > adds (1.5 h)\n",
}
outcomes: list[tuple[int, str]] = []
ran: list[list[str]] = []


def run(command: list[str], **options: Any) -> CompletedProcess[bytes]:  # noqa: ANN401
    """List the tests, or give the next outcome."""
    if "--list" in command or "--collect-only" in command or "list" in command:
        return CompletedProcess(command, 0, LISTS[command[0]].encode())
    ran.append(command)
    code, text = outcomes.pop(0) if len(outcomes) > 1 else outcomes[0]
    options["stdout"].write(text.encode())
    return CompletedProcess(command, code)


def start(suite: str, test: str, runs: str, *results: tuple[int, str]) -> Any:  # noqa: ANN401
    """Return the exit code or message of deflake.py."""
    outcomes[:] = results
    ran.clear()
    os.environ |= {"SUITE": suite, "TEST": test, "RUNS": runs}
    os.environ["GITHUB_STEP_SUMMARY"] = "summary.md"
    for name in ("summary.md", "deflake-trace.txt"):
        Path(name).unlink(missing_ok=True)
    with contextlib.redirect_stdout(io.StringIO()):
        try:
            return deflake.main()
        except SystemExit as stop:
            return stop.code


deflake.subprocess.run = run
PASS, FAIL = (0, "1 passed"), (1, "the trace")
RUST = "schedule::tests::adds"
home = Path.cwd()
with tempfile.TemporaryDirectory() as scratch:
    os.chdir(scratch)
    try:
        assert start("rust", RUST, "50", PASS) == 0
        assert len(ran) == 50
        assert ran[0][-2:] == ["--exact", RUST]
        assert "0 of 50 runs failed (0%)" in Path("summary.md").read_text()
        assert not Path("deflake-trace.txt").exists()

        # The first trace stays, and the rate counts every run.
        assert start("rust", RUST, "4", PASS, FAIL, (1, "later"), PASS) == 1
        assert "2 of 4 runs failed (50%)" in Path("summary.md").read_text()
        assert Path("deflake-trace.txt").read_text() == "the trace"
        found = (1, "minimal failing input: n = 3")
        assert start("rust", RUST, "1", found) == 1
        assert "a real case" in Path("summary.md").read_text()

        # A filter that matches nothing is not a pass.
        assert "did not run" in start("rust", RUST, "1", (0, "0 passed; 9 filtered"))

        # Only a listed test and a sensible number of runs start anything.
        for suite, test, runs in (
            ("rust", "bench", "1"),
            ("rust", "adds", "1"),
            ("rust", "--help", "1"),
            ("rust", f"{RUST}; id", "1"),
            ("python", RUST, "1"),
            ("sh", RUST, "1"),
            ("rust", RUST, "0"),
            ("rust", RUST, "51"),
            ("rust", RUST, "-1"),
            ("rust", RUST, ""),
        ):
            assert isinstance(start(suite, test, runs, PASS), str), (suite, test, runs)
            assert not ran

        assert start("python", "tests/python/test_a.py::test_a[x y]", "1", PASS) == 0
        assert ran[0][-1] == "tests/python/test_a.py::test_a[x y]"
        name = "between > adds (1.5 h)"
        assert start("javascript", f"test/a.test.ts > {name}", "1", PASS) == 0
        assert ran[0][-3:-1] == ["test/a.test.ts", "-t"]
        assert re.search(ran[0][-1], name)
        assert not re.search(ran[0][-1], name.replace(".", "x"))

        deflake.BUDGET = 1
        clock = iter([0.0, 0.0, 2.0])
        deflake.time.monotonic = lambda: next(clock)
        assert start("rust", RUST, "3", PASS) == 1
        assert "before the other 2" in Path("summary.md").read_text()
    finally:
        os.chdir(home)

print("deflake: ok")
