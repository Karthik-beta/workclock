# SPDX-FileCopyrightText: 2026 Karthik P
# SPDX-License-Identifier: MIT

from __future__ import annotations

from datetime import date, datetime, timedelta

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
    ScheduleSpec,
    Sub,
    load,
)
from support.typed import build, error_kind
from workclock import WorkclockError

FIXTURE = load()


def run(
    spec: ScheduleSpec, op: Op
) -> (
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
):
    try:
        schedule = build(spec)
        if isinstance(op, Between):
            return schedule.between(op.a, op.b)
        if isinstance(op, Add):
            return schedule.add(op.t, op.d)
        if isinstance(op, Sub):
            return schedule.sub(op.t, op.d)
        if isinstance(op, NextPeriod):
            return schedule.next_period(op.t)
        if isinstance(op, PreviousPeriod):
            return schedule.previous_period(op.t)
        if isinstance(op, IsWorking):
            return schedule.is_working(op.t)
        if isinstance(op, GetStatus):
            status = schedule.status(op.t)
            return status.is_open, status.closes_at or status.opens_at
        if isinstance(op, NextChange):
            return schedule.next_change(op.t)
        if isinstance(op, PreviousChange):
            return schedule.previous_change(op.t)
        if isinstance(op, Periods):
            return schedule.periods(op.a, op.b)
        if isinstance(op, HoursOn):
            return schedule.hours_on(op.date)
        if isinstance(op, IsBusinessDay):
            return schedule.is_business_day(op.date)
        if isinstance(op, BusinessDays):
            return schedule.business_days(op.a, op.b)
        if isinstance(op, AddBusinessDays):
            return schedule.add_business_days(op.date, op.n, roll=op.roll)
        if isinstance(op, BusinessDateOf):
            return schedule.business_date_of(op.t, cutoff=op.cutoff)
        assert isinstance(op, Build)
        return None
    except WorkclockError as e:
        return error_kind(e)


@pytest.mark.parametrize("case", FIXTURE.cases, ids=[c.id for c in FIXTURE.cases])
def test_typed_api_matches_design_example(case: Case) -> None:
    assert run(FIXTURE.schedules[case.schedule], case.op) == case.expect
