# SPDX-FileCopyrightText: 2026 Karthik P
# SPDX-License-Identifier: MIT

from collections.abc import Callable

from workclock import CombinedSchedule, Schedule, WorkclockError

from support.fixture import (
    Add,
    AddBusinessDays,
    Between,
    Build,
    BusinessDateOf,
    BusinessDays,
    Expect,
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
    Sub,
)
from support.typed import error_kind


def run(build_schedule: Callable[[], Schedule | CombinedSchedule], op: Op) -> Expect:
    try:
        schedule = build_schedule()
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
        if isinstance(op, Build):
            return None
        assert isinstance(schedule, Schedule), op
        if isinstance(op, HoursOn):
            return schedule.hours_on(op.date)
        if isinstance(op, IsBusinessDay):
            return schedule.is_business_day(op.date)
        if isinstance(op, BusinessDays):
            return schedule.business_days(op.a, op.b)
        if isinstance(op, AddBusinessDays):
            return schedule.add_business_days(op.date, op.n, roll=op.roll)
        assert isinstance(op, BusinessDateOf), op
        return schedule.business_date_of(op.t, cutoff=op.cutoff)
    except WorkclockError as e:
        return error_kind(e)
