# SPDX-FileCopyrightText: 2026 Karthik P
# SPDX-License-Identifier: MIT

from datetime import UTC, date, datetime, timedelta

import pytest
from support.fixture import (
    Add,
    AddBusinessDays,
    Between,
    Build,
    BusinessDateOf,
    BusinessDays,
    Case,
    GetStatus,
    HoursOn,
    IsBusinessDay,
    IsWorking,
    NextChange,
    NextPeriod,
    Op,
    Periods,
    PreviousChange,
    PreviousPeriod,
    RuleSpec,
    ScheduleSpec,
    SpecialDaySpec,
    Sub,
    load,
)
from support.oracle import Oracle, OracleError

FIXTURE = load()
# E4 walks ten years minute by minute, and the others a year of working time.
SLOW = {"E4", "P19", "P20", "P21", *(f"ST{i}" for i in range(20, 26))}

Outcome = (
    timedelta
    | datetime
    | tuple[datetime, datetime]
    | bool
    | tuple[bool, datetime | None]
    | list[tuple[datetime, datetime]]
    | int
    | date
    | str
    | None
)


def run(spec: ScheduleSpec, op: Op) -> Outcome:
    try:
        oracle = Oracle.build(spec)
        if isinstance(op, Between):
            return oracle.between(op.a, op.b)
        if isinstance(op, Add):
            return oracle.add(op.t, op.d)
        if isinstance(op, Sub):
            return oracle.sub(op.t, op.d)
        if isinstance(op, NextPeriod):
            return oracle.next_period(op.t)
        if isinstance(op, PreviousPeriod):
            return oracle.previous_period(op.t)
        if isinstance(op, IsWorking):
            return oracle.is_working(op.t)
        if isinstance(op, GetStatus):
            return oracle.is_working(op.t), oracle.next_change(op.t)
        if isinstance(op, NextChange):
            return oracle.next_change(op.t)
        if isinstance(op, PreviousChange):
            return oracle.previous_change(op.t)
        if isinstance(op, Periods):
            return oracle.periods(op.a, op.b)
        if isinstance(op, HoursOn):
            return oracle.hours_on(op.date)
        if isinstance(op, IsBusinessDay):
            return oracle.is_business_day(op.date)
        if isinstance(op, BusinessDays):
            return oracle.business_days(op.a, op.b)
        if isinstance(op, AddBusinessDays):
            return oracle.add_business_days(op.date, op.n, op.roll)
        if isinstance(op, BusinessDateOf):
            return oracle.business_date_of(op.t, op.cutoff)
        assert isinstance(op, Build)
        return None
    except OracleError as e:
        return e.kind


@pytest.mark.parametrize(
    "case",
    [
        pytest.param(c, id=c.id, marks=pytest.mark.slow if c.id in SLOW else ())
        for c in FIXTURE.cases
    ],
)
def test_oracle_matches_design_example(case: Case) -> None:
    assert run(FIXTURE.schedules[case.schedule], case.op) == case.expect


@pytest.mark.parametrize(
    "spec",
    [
        ScheduleSpec(
            zone="Pacific/Apia",
            workdays=[RuleSpec("09:00", "17:00", ["mon"])],
            specialdays=[SpecialDaySpec("22:00", "06:00", ["2011-12-29"])],
        ),
        ScheduleSpec(
            zone="Pacific/Apia",
            workdays=[RuleSpec("22:00", "06:00", ["thu"])],
        ),
    ],
    ids=["special_day", "workday"],
)
def test_a_skipped_day_carries_a_shift_two_dates_on(spec: ScheduleSpec) -> None:
    # Apia skipped 2011-12-30, so the shift from 22:00 on the 29th ends at
    # 06:00 on the 31st, local time.
    oracle = Oracle.build(spec)
    a = datetime(2011, 12, 30, 15, tzinfo=UTC)
    assert oracle.between(a, a + timedelta(hours=1)) == timedelta(hours=1)
