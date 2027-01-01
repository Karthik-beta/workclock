# SPDX-FileCopyrightText: 2026 Karthik P
# SPDX-License-Identifier: MIT

"""Runs the examples, so they keep working and printing what they claim."""

import subprocess
import sys
from pathlib import Path

EXAMPLES = Path(__file__).parents[2] / "examples" / "python"


def test_sla() -> None:
    output = subprocess.run(
        [sys.executable, str(EXAMPLES / "sla.py")],
        capture_output=True,
        text=True,
        check=True,
    ).stdout.splitlines()
    assert output == [
        "opened Thu 24 Dec 16:30, due Wed 30 Dec 09:30",
        "used by Tue 11:00: 2:30:00",
        "working until 12:00",
        "Thu 24 Dec 16:30 -> Wed 30 Dec 09:30",
        "Thu 24 Dec 17:30 -> Wed 30 Dec 10:00",
        "Tue 29 Dec 11:00 -> Wed 30 Dec 12:00",
    ]


def test_overnight() -> None:
    output = subprocess.run(
        [sys.executable, str(EXAMPLES / "overnight.py")],
        capture_output=True,
        text=True,
        check=True,
    ).stdout.splitlines()
    assert output == [
        "Sat 21 Mar 22:00 -> Sun 22 Mar 06:00: 8:00:00",
        "Sat 28 Mar 22:00 -> Sun 29 Mar 06:00: 7:00:00",
        "Sat 24 Oct 22:00 -> Sun 25 Oct 06:00: 9:00:00",
    ]

def test_croniter_example() -> None:
    output = subprocess.run(
        [sys.executable, str(EXAMPLES / "croniter_example.py")],
        capture_output=True,
        text=True,
        check=True,
    ).stdout.splitlines()
    assert output == [
        "Fri 01 Jan 18:30 -> Mon 04 Jan 09:00",
        "Fri 01 Jan 13:30 -> Fri 01 Jan 14:00",
        "Fri 01 Jan 10:30 -> Fri 01 Jan 10:30",
    ]












