# SPDX-FileCopyrightText: 2026 Karthik P
# SPDX-License-Identifier: MIT

"""Combined schedules: the shared fixture and the Python API."""

from __future__ import annotations

import copy
import operator
import pickle
from collections.abc import Callable
from datetime import UTC, datetime, time, timedelta
from typing import Any

import numpy as np
import pytest
from support.fixture import (
    Add,
    Between,
    Case,
    GetStatus,
    NextChange,
    NextPeriod,
    Op,
    Periods,
    PreviousChange,
    PreviousPeriod,
    Sub,
    load,
)
from support.typed import build, error_kind
from workclock import (
    CombinedSchedule,
    NoWorkingTimeError,
    Schedule,
    WorkclockError,
    WorkDay,
)

FIXTURE = load()
OPERATORS: dict[str, Any] = {
    "intersect": operator.and_,
    "union": operator.or_,
    "minus": operator.sub,
}

LONDON = Schedule([WorkDay(time(9), time(17))], time_zone="Europe/London")
NEW_YORK = Schedule([WorkDay(time(9), time(17))], time_zone="America/New_York")
MONDAY = datetime(2026, 1, 5, tzinfo=UTC)


def find(name: str) -> Schedule | CombinedSchedule:
    if name not in FIXTURE.combined_schedules:
        return build(FIXTURE.schedules[name])
    left, operation, right = FIXTURE.combined_schedules[name]
    combined = OPERATORS[operation](find(left), find(right))
    assert isinstance(combined, CombinedSchedule)
    return combined


METHODS: dict[type[Op], str] = {
    Between: "between",
    Add: "add",
    Sub: "sub",
    NextPeriod: "next_period",
    PreviousPeriod: "previous_period",
    NextChange: "next_change",
    PreviousChange: "previous_change",
    Periods: "periods",
}


def run(schedule: Schedule | CombinedSchedule, op: Op) -> object:
    try:
        if isinstance(op, GetStatus):
            status = schedule.status(op.t)
            return status.is_open, status.closes_at or status.opens_at
        return getattr(schedule, METHODS[type(op)])(*vars(op).values())
    except WorkclockError as e:
        return error_kind(e)


@pytest.mark.parametrize(
    "case", FIXTURE.combinations, ids=[c.id for c in FIXTURE.combinations]
)
def test_matches_design_example(case: Case) -> None:
    assert run(find(case.schedule), case.op) == case.expect


def test_batch_methods_match_the_single_ones() -> None:
    both = LONDON & NEW_YORK
    starts = [MONDAY + timedelta(hours=7 * i) for i in range(50)]
    ends = [t + timedelta(days=3) for t in starts]
    hour = timedelta(hours=1)
    assert both.between_many(starts, ends) == [
        both.between(a, b) for a, b in zip(starts, ends, strict=True)
    ]
    assert both.add_many(starts, hour) == [both.add(t, hour) for t in starts]
    assert both.sub_many(starts, hour) == [both.sub(t, hour) for t in starts]
    assert both.status_many(starts) == [both.status(t) for t in starts]
    assert both.next_change_many(starts) == [both.next_change(t) for t in starts]
    assert both.previous_change_many(starts) == [
        both.previous_change(t) for t in starts
    ]
    end = MONDAY.replace(year=2027)
    assert list(both.iter_periods(MONDAY, end)) == both.periods(MONDAY, end)
    assert [both.is_working(MONDAY.replace(hour=h)) for h in (13, 14, 17)] == [
        False,
        True,
        False,
    ]


def test_numpy_batches() -> None:
    starts = np.array(["2026-01-05", "2026-01-10"], "datetime64[D]")
    worked = (LONDON & NEW_YORK).between_many(
        starts, np.array("2026-01-12", "datetime64[D]")
    )
    assert worked.tolist() == [timedelta(hours=15), timedelta(0)]


def test_a_combined_schedule_has_no_operations_on_dates() -> None:
    both = LONDON & NEW_YORK
    for name in (
        "add_business_days",
        "add_business_days_many",
        "business_date_of",
        "business_days",
        "business_days_many",
        "hours_on",
        "is_business_day",
        "is_business_day_many",
    ):
        assert callable(getattr(Schedule, name)), name
        assert not hasattr(both, name), name


@pytest.mark.parametrize("operation", OPERATORS.values())
@pytest.mark.parametrize("other", [None, 1, "office", WorkDay(time(9), time(17))])
def test_only_schedules_combine(
    operation: Callable[[object, object], object], other: object
) -> None:
    with pytest.raises(TypeError, match="unsupported operand"):
        operation(LONDON, other)
    with pytest.raises(TypeError, match="unsupported operand"):
        operation(other, LONDON & NEW_YORK)


def test_the_constructor_is_not_public() -> None:
    with pytest.raises(TypeError, match="combine schedules with"):
        CombinedSchedule()


def test_repr_is_the_expression() -> None:
    combined = (LONDON | NEW_YORK) - LONDON
    assert repr(combined) == f"(({LONDON!r} | {NEW_YORK!r}) - {LONDON!r})"


@pytest.mark.parametrize(
    "clone", [copy.deepcopy, lambda s: pickle.loads(pickle.dumps(s))]
)
def test_copies_give_the_same_answers(
    clone: Callable[[CombinedSchedule], CombinedSchedule],
) -> None:
    combined = (LONDON | NEW_YORK) - LONDON
    end = MONDAY + timedelta(days=30)
    copied = clone(combined)
    assert repr(copied) == repr(combined)
    assert copied.periods(MONDAY, end) == combined.periods(MONDAY, end)


def test_a_failed_search_names_the_bound() -> None:
    with pytest.raises(NoWorkingTimeError, match="no working time within 366 days"):
        (LONDON - LONDON).add(MONDAY, hours=1)
