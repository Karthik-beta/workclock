#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Karthik P
# SPDX-License-Identifier: MIT
"""Runs the Python-library cases against the original libraries.

Writes results_python.json next to this file. See README.md for the command.
"""

import json
import platform
import subprocess
import sys
from datetime import UTC, date, datetime, time
from importlib.metadata import version
from pathlib import Path

import pandas as pd

STUDY = Path(__file__).parent
FIXTURE = STUDY.parent / "tests" / "fixtures" / "design_examples.json"
# shortcut: a fixed limit stands in for "never returns"; raise it for slow hosts.
# The five-year holiday look-ahead alone takes about 10 s on a laptop.
TIMEOUT = 60
PACKAGES = ["businesstimedelta", "business-duration", "holidays", "pandas", "pytz"]
WEEKDAYS = [0, 1, 2, 3, 4]


def _iso(moment: datetime) -> str:
    return moment.astimezone(UTC).isoformat().replace("+00:00", "Z")


def _workday(start: int, end: int, **options: object) -> object:
    import businesstimedelta as btd

    return btd.WorkDayRule(time(start), time(end), **options)


def overnight() -> int:
    """#5 and #6: a 22:00 to 06:00 shift."""
    rule = _workday(22, 6, working_days=WEEKDAYS)
    start = datetime(2026, 1, 5, 22, tzinfo=UTC)
    diff = rule.difference(start, datetime(2026, 1, 6, 6, tzinfo=UTC))
    return diff.hours * 3600 + diff.seconds


def holiday_add() -> str:
    """#8: add hours across a listed holiday."""
    import businesstimedelta as btd

    rules = btd.Rules([_workday(9, 16), btd.HolidayRule([date(2021, 3, 15)])])
    return _iso(datetime(2021, 3, 13) + btd.BusinessTimeDelta(rules, hours=8))


def holiday_difference() -> int:
    """#10: difference after the last listed holiday."""
    import businesstimedelta as btd

    rules = btd.Rules([_workday(9, 17), btd.HolidayRule([date(2016, 1, 1)])])
    diff = rules.difference(
        datetime(2016, 1, 4, 9, tzinfo=UTC), datetime(2016, 1, 5, 17, tzinfo=UTC)
    )
    return diff.hours * 3600 + diff.seconds


def subtract_hang() -> str:
    """#9: subtract hours with the workday and holiday rules in different zones."""
    import businesstimedelta as btd
    from holidays import country_holidays
    from pytz import timezone

    zone = timezone("America/Los_Angeles")
    workday = _workday(8, 17, working_days=WEEKDAYS, tz=zone)
    rules = btd.Rules([workday, btd.HolidayRule(country_holidays("US"))])
    # pytz as tzinfo= gives the LMT offset; the report does the same.
    start = datetime(2021, 11, 10, 17, tzinfo=zone)
    return _iso(start - btd.BusinessTimeDelta(rules, hours=4))


def negative_difference() -> float:
    """#12: end before start."""
    diff = _workday(9, 17).difference(
        datetime(2026, 1, 5, 12, tzinfo=UTC), datetime(2026, 1, 5, 10, tzinfo=UTC)
    )
    return diff.timedelta.total_seconds()


def _business_seconds(*args: object, **options: object) -> int:
    from business_duration import businessDuration

    return int(businessDuration(*args, unit="sec", **options))


def outside_overnight() -> int:
    """#7: a range outside a Monday 17:00 to 01:00 window."""
    return _business_seconds(
        pd.Timestamp("2021-11-15 02:00"),
        pd.Timestamp("2021-11-15 04:48"),
        time(17),
        time(1),
        weekendlist=[1, 2, 3, 4, 5, 6],
    )


def full_day_holiday() -> int:
    """#8: full days after a holiday and a weekend."""
    import holidays

    days_off = holidays.HolidayBase()
    days_off.append("2021-01-01")
    return _business_seconds(
        pd.Timestamp("2021-01-01 11:10:43"),
        pd.Timestamp("2021-01-05 10:45:41"),
        time(0),
        time(23, 59, 59),
        holidaylist=days_off,
    )


def datetime_holiday() -> int:
    """#4: a holiday given as datetime.datetime."""
    return _business_seconds(
        pd.Timestamp("2018-01-01 09:00"),
        pd.Timestamp("2018-01-01 17:00"),
        time(9),
        time(17),
        holidaylist=[datetime(2018, 1, 1)],
    )


# (case id, probe, expected: a fixture id, or a value where there is no fixture)
PROBES = [
    ("businesstimedelta-overnight", overnight, "O1"),
    ("businesstimedelta-holiday-look-ahead", holiday_add, "businesstimedelta-8"),
    (
        "businesstimedelta-holiday-look-ahead",
        holiday_difference,
        "businesstimedelta-10",
    ),
    ("businesstimedelta-subtract-hang", subtract_hang, "businesstimedelta-9"),
    ("businesstimedelta-negative-difference", negative_difference, "B4"),
    ("business-duration-overnight", outside_overnight, "business-duration-7"),
    ("business-duration-full-day-holiday", full_day_holiday, "business-duration-8"),
    # The reading the report expected: the holiday counts no time.
    ("business-duration-datetime-holidays", datetime_holiday, 0),
]

# Seconds of slack. business-duration counts a 23:59:59 close as including that
# second, and the report only asks for "around 34 hours".
TOLERANCE = {"full_day_holiday": 1}


def observe(name: str) -> dict[str, object]:
    """Run one probe in its own process, so a hang becomes a timeout."""
    try:
        run = subprocess.run(
            [sys.executable, __file__, name],
            capture_output=True,
            text=True,
            timeout=TIMEOUT,
        )
    except subprocess.TimeoutExpired:
        return {"error": f"no result within {TIMEOUT} s"}
    if run.returncode:
        return {"error": run.stderr.strip().splitlines()[-1]}
    return {"value": json.loads(run.stdout)}


def main() -> None:
    """Run every probe and write the results file."""
    cases = json.loads(FIXTURE.read_text(encoding="utf-8"))["cases"]
    fixtures = {case["id"]: case["expect"] for case in cases}
    results = []
    for case, probe, expect in PROBES:
        fixture = expect if isinstance(expect, str) else None
        if fixture:
            (expect,) = fixtures[fixture].values()
        observed = observe(probe.__name__)
        slack = TOLERANCE.get(probe.__name__, 0)
        value = observed.get("value")
        matches = value == expect
        if slack and value is not None:
            matches = abs(value - expect) <= slack
        results.append(
            {
                "case": case,
                "probe": probe.__name__,
                "fixture": fixture,
                "expected": expect,
                "observed": observed,
                "tolerance": slack,
                "matches": matches,
            }
        )
        print(f"{'same' if matches else 'DIFF'}  {case}: {observed}")
    report = {
        "python": platform.python_version(),
        "versions": {name: version(name) for name in PACKAGES},
        "results": results,
    }
    out = STUDY / "results_python.json"
    out.write_text(json.dumps(report, indent=2) + "\n", "utf-8", newline="\n")


if __name__ == "__main__":
    if len(sys.argv) > 1:
        probes = {probe.__name__: probe for _, probe, _ in PROBES}
        print(json.dumps(probes[sys.argv[1]]()))
    else:
        main()
