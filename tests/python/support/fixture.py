# SPDX-FileCopyrightText: 2026 Karthik P
# SPDX-License-Identifier: MIT

"""Loader for `tests/fixtures/design_examples.json`."""

import json
from dataclasses import dataclass, field
from datetime import date, datetime, time, timedelta
from pathlib import Path
from typing import Any

from workclock import Roll

PATH = Path(__file__).parents[2] / "fixtures" / "design_examples.json"


@dataclass(frozen=True)
class RuleSpec:
    start: str
    end: str
    days: list[str]
    zone: str | None = None


@dataclass(frozen=True)
class HolidaySpec:
    dates: list[str] = field(default_factory=list)
    ranges: list[list[str]] = field(default_factory=list)
    zone: str | None = None

    def all_dates(self) -> set[date]:
        """Every date listed or inside a range."""
        dates = {date.fromisoformat(d) for d in self.dates}
        for start, end in self.ranges:
            d = date.fromisoformat(start)
            while d <= date.fromisoformat(end):
                dates.add(d)
                d += timedelta(days=1)
        return dates


@dataclass(frozen=True)
class SpecialDaySpec:
    start: str
    end: str
    dates: list[str]
    zone: str | None = None

    def all_dates(self) -> set[date]:
        return {date.fromisoformat(d) for d in self.dates}


@dataclass(frozen=True)
class ScheduleSpec:
    zone: str
    workdays: list[RuleSpec] = field(default_factory=list)
    breaks: list[RuleSpec] = field(default_factory=list)
    holidays: list[HolidaySpec] = field(default_factory=list)
    specialdays: list[SpecialDaySpec] = field(default_factory=list)

    @classmethod
    def from_json(cls, data: dict[str, Any]) -> "ScheduleSpec":
        return cls(
            zone=data["zone"],
            workdays=[RuleSpec(**r) for r in data.get("workdays", [])],
            breaks=[RuleSpec(**r) for r in data.get("breaks", [])],
            holidays=[HolidaySpec(**h) for h in data.get("holidays", [])],
            specialdays=[SpecialDaySpec(**s) for s in data.get("specialdays", [])],
        )


@dataclass(frozen=True)
class Between:
    a: datetime
    b: datetime


@dataclass(frozen=True)
class Add:
    t: datetime
    d: timedelta


@dataclass(frozen=True)
class Sub:
    t: datetime
    d: timedelta


@dataclass(frozen=True)
class NextPeriod:
    t: datetime


@dataclass(frozen=True)
class PreviousPeriod:
    t: datetime


@dataclass(frozen=True)
class IsWorking:
    t: datetime


@dataclass(frozen=True)
class GetStatus:
    t: datetime


@dataclass(frozen=True)
class NextChange:
    t: datetime


@dataclass(frozen=True)
class PreviousChange:
    t: datetime


@dataclass(frozen=True)
class Periods:
    a: datetime
    b: datetime


@dataclass(frozen=True)
class HoursOn:
    date: date


@dataclass(frozen=True)
class IsBusinessDay:
    date: date


@dataclass(frozen=True)
class BusinessDays:
    a: date
    b: date


@dataclass(frozen=True)
class AddBusinessDays:
    date: date
    n: int
    roll: Roll


@dataclass(frozen=True)
class BusinessDateOf:
    t: datetime
    cutoff: time | None


@dataclass(frozen=True)
class Build:
    pass


Op = (
    Between
    | Add
    | Sub
    | NextPeriod
    | PreviousPeriod
    | IsWorking
    | GetStatus
    | NextChange
    | PreviousChange
    | Periods
    | HoursOn
    | IsBusinessDay
    | BusinessDays
    | AddBusinessDays
    | BusinessDateOf
    | Build
)
# A `between` result, an `add`/`sub` result, a period, an `is_working` or
# `is_business_day` result, a status as whether it is open and the next change,
# a change or None, a list of periods, a count of business days, a date, or the
# kind of error.
Expect = (
    timedelta
    | datetime
    | tuple[datetime, datetime]
    | bool
    | tuple[bool, datetime | None]
    | None
    | list[tuple[datetime, datetime]]
    | int
    | date
    | str
)


@dataclass(frozen=True)
class Case:
    id: str
    schedule: str
    op: Op
    expect: Expect


@dataclass(frozen=True)
class Fixture:
    schedules: dict[str, ScheduleSpec]
    cases: list[Case]
    combined_schedules: dict[str, tuple[str, str, str]]
    combinations: list[Case]


def instant(text: str) -> datetime:
    return datetime.fromisoformat(text)


def _duration(value: dict[str, Any]) -> timedelta:
    nanoseconds = value.get("nanoseconds", 0)
    assert nanoseconds % 1000 == 0, "timedelta holds whole microseconds"
    return timedelta(seconds=value["seconds"], microseconds=nanoseconds // 1000)


def parse_op(case: dict[str, Any]) -> Op:
    if case["op"] == "between":
        return Between(instant(case["a"]), instant(case["b"]))
    if case["op"] == "add":
        return Add(instant(case["t"]), _duration(case))
    if case["op"] == "sub":
        return Sub(instant(case["t"]), _duration(case))
    if case["op"] == "next_period":
        return NextPeriod(instant(case["t"]))
    if case["op"] == "previous_period":
        return PreviousPeriod(instant(case["t"]))
    if case["op"] == "is_working":
        return IsWorking(instant(case["t"]))
    if case["op"] == "status":
        return GetStatus(instant(case["t"]))
    if case["op"] == "next_change":
        return NextChange(instant(case["t"]))
    if case["op"] == "previous_change":
        return PreviousChange(instant(case["t"]))
    if case["op"] == "periods":
        return Periods(instant(case["a"]), instant(case["b"]))
    if case["op"] == "hours_on":
        return HoursOn(date.fromisoformat(case["date"]))
    if case["op"] == "is_business_day":
        return IsBusinessDay(date.fromisoformat(case["date"]))
    if case["op"] == "business_days":
        return BusinessDays(
            date.fromisoformat(case["a"]), date.fromisoformat(case["b"])
        )
    if case["op"] == "add_business_days":
        return AddBusinessDays(
            date.fromisoformat(case["date"]),
            case["n"],
            case.get("roll", "following"),
        )
    if case["op"] == "business_date_of":
        cutoff = case.get("cutoff")
        return BusinessDateOf(
            instant(case["t"]), None if cutoff is None else time.fromisoformat(cutoff)
        )
    assert case["op"] == "build", case["op"]
    return Build()


def _change(expect: dict[str, Any]) -> datetime | None:
    return None if expect["change"] is None else instant(expect["change"])


def _expect(expect: dict[str, Any]) -> Expect:
    if "seconds" in expect:
        return _duration(expect)
    if "instant" in expect:
        return instant(expect["instant"])
    if "period" in expect:
        start, end = expect["period"]
        return instant(start), instant(end)
    if "working" in expect:
        return bool(expect["working"])
    if "status" in expect:
        return bool(expect["status"]["is_open"]), _change(expect["status"])
    if "change" in expect:
        return _change(expect)
    if "periods" in expect:
        return [(instant(start), instant(end)) for start, end in expect["periods"]]
    if "business_day" in expect:
        return bool(expect["business_day"])
    if "count" in expect:
        return int(expect["count"])
    if "date" in expect:
        return date.fromisoformat(expect["date"])
    return str(expect["error"])


def _cases(cases: list[dict[str, Any]]) -> list[Case]:
    return [
        Case(c["id"], c["schedule"], parse_op(c), _expect(c["expect"])) for c in cases
    ]


def load() -> Fixture:
    data = json.loads(PATH.read_text(encoding="utf-8"))
    return Fixture(
        schedules={
            name: ScheduleSpec.from_json(s) for name, s in data["schedules"].items()
        },
        cases=_cases(data["cases"]),
        combined_schedules=data["combined_schedules"],
        combinations=_cases(data["combinations"]),
    )
