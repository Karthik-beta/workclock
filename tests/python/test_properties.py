# SPDX-FileCopyrightText: 2026 Karthik P
# SPDX-License-Identifier: MIT

"""Compares the typed API with the brute-force oracle on random schedules.

The oracle is slow, so spans and durations stay short. The example count comes
from the Hypothesis profile set up in ``conftest.py``.
"""

from __future__ import annotations

from collections.abc import Callable
from datetime import date, datetime, time, timedelta
from typing import TypeVar

import pytest
from hypothesis import given, settings
from hypothesis import strategies as st
from support.fixture import ScheduleSpec
from support.oracle import MINUTE, Oracle, OracleError
from support.strategies import dates, durations, moments, rolls, schedules
from support.typed import build, error_kind
from workclock import NoWorkingTimeError, Roll, Schedule, WorkclockError

_T = TypeVar("_T")


def test_deep_profile_tries_new_examples_each_run() -> None:
    assert not settings.get_profile("deep").derandomize


def both(spec: ScheduleSpec) -> tuple[Schedule, Oracle] | None:
    """Builds both, or returns None if neither has working time."""
    try:
        oracle = Oracle.build(spec)
    except OracleError as e:
        if e.kind != "no_working_time":
            raise
        with pytest.raises(NoWorkingTimeError):
            build(spec)
        return None
    return build(spec), oracle


# How far the period tests walk the oracle from each end of a period or gap.
REACH = timedelta(hours=48)


def working_minutes(oracle: Oracle, start: datetime, end: datetime) -> list[bool]:
    """Whether each minute in ``[start, end)`` is working time."""
    result = []
    m = start
    while m < end:
        result.append(oracle.is_working(m))
        m += MINUTE
    return result


def outcome(call: Callable[[], _T]) -> _T | str:
    try:
        return call()
    except WorkclockError as e:
        return error_kind(e)
    except OracleError as e:
        return e.kind


@given(spec=schedules, a=moments, length=durations(72))
def test_between_matches_oracle(
    spec: ScheduleSpec, a: datetime, length: timedelta
) -> None:
    pair = both(spec)
    if pair is None:
        return
    schedule, oracle = pair
    b = a + length
    assert schedule.between(a, b) == oracle.between(a, b)


@given(spec=schedules, t=moments, d=durations(24))
def test_add_matches_oracle(spec: ScheduleSpec, t: datetime, d: timedelta) -> None:
    pair = both(spec)
    if pair is None:
        return
    schedule, oracle = pair
    assert outcome(lambda: schedule.add(t, d)) == outcome(lambda: oracle.add(t, d))


@given(spec=schedules, t=moments, d=durations(24))
def test_sub_matches_oracle(spec: ScheduleSpec, t: datetime, d: timedelta) -> None:
    pair = both(spec)
    if pair is None:
        return
    schedule, oracle = pair
    assert outcome(lambda: schedule.sub(t, d)) == outcome(lambda: oracle.sub(t, d))


@given(spec=schedules, t=moments)
def test_next_period_matches_oracle(spec: ScheduleSpec, t: datetime) -> None:
    pair = both(spec)
    if pair is None:
        return
    schedule, oracle = pair
    start, end = schedule.next_period(t)
    assert t <= start < end
    assert not any(working_minutes(oracle, t, min(start, t + REACH)))
    assert all(working_minutes(oracle, start, min(end, start + REACH)))
    if end - start < REACH:
        assert not oracle.is_working(end)


@given(spec=schedules, t=moments)
def test_previous_period_matches_oracle(spec: ScheduleSpec, t: datetime) -> None:
    pair = both(spec)
    if pair is None:
        return
    schedule, oracle = pair
    start, end = schedule.previous_period(t)
    assert start < end <= t
    assert not any(working_minutes(oracle, max(end, t - REACH), t))
    assert all(working_minutes(oracle, max(start, end - REACH), end))
    if end - start < REACH:
        assert not oracle.is_working(start - MINUTE)


@given(spec=schedules, t=moments)
def test_is_working_matches_oracle(spec: ScheduleSpec, t: datetime) -> None:
    pair = both(spec)
    if pair is None:
        return
    schedule, oracle = pair
    assert schedule.is_working(t) == oracle.is_working(t)


@given(spec=schedules, t=moments)
def test_changes_match_oracle(spec: ScheduleSpec, t: datetime) -> None:
    pair = both(spec)
    if pair is None:
        return
    schedule, oracle = pair
    assert schedule.next_change(t) == oracle.next_change(t)
    assert schedule.previous_change(t) == oracle.previous_change(t)


@given(spec=schedules, a=moments, length=durations(72))
def test_periods_match_oracle(
    spec: ScheduleSpec, a: datetime, length: timedelta
) -> None:
    pair = both(spec)
    if pair is None:
        return
    schedule, oracle = pair
    b = a + length
    periods = schedule.periods(a, b)
    assert periods == oracle.periods(a, b)
    assert list(schedule.iter_periods(a, b)) == periods
    total = sum((end - start for start, end in periods), timedelta())
    assert total == max(schedule.between(a, b), timedelta())


@given(spec=schedules, d=dates)
def test_hours_on_matches_oracle(spec: ScheduleSpec, d: date) -> None:
    pair = both(spec)
    if pair is None:
        return
    schedule, oracle = pair
    hours = oracle.hours_on(d)
    assert schedule.hours_on(d) == hours
    assert schedule.is_business_day(d) == bool(hours)


@given(spec=schedules, a=dates, length=st.integers(-14, 14))
def test_business_days_match_oracle(spec: ScheduleSpec, a: date, length: int) -> None:
    pair = both(spec)
    if pair is None:
        return
    schedule, oracle = pair
    b = a + timedelta(days=length)
    assert schedule.business_days(a, b) == oracle.business_days(a, b)


@given(spec=schedules, d=dates, n=st.integers(-3, 3), roll=rolls)
def test_add_business_days_matches_oracle(
    spec: ScheduleSpec, d: date, n: int, roll: Roll
) -> None:
    pair = both(spec)
    if pair is None:
        return
    schedule, oracle = pair
    assert outcome(lambda: schedule.add_business_days(d, n, roll=roll)) == outcome(
        lambda: oracle.add_business_days(d, n, roll)
    )


@given(
    spec=schedules,
    t=moments,
    cutoff=st.builds(time, st.integers(0, 23), st.integers(0, 59)),
)
def test_business_date_of_matches_oracle(
    spec: ScheduleSpec, t: datetime, cutoff: time
) -> None:
    pair = both(spec)
    if pair is None:
        return
    schedule, oracle = pair
    assert outcome(lambda: schedule.business_date_of(t)) == outcome(
        lambda: oracle.business_date_of(t, None)
    )
    assert outcome(lambda: schedule.business_date_of(t, cutoff=time.min)) == outcome(
        lambda: oracle.business_date_of(t, time.min)
    )
    assert outcome(lambda: schedule.business_date_of(t, cutoff=cutoff)) == outcome(
        lambda: oracle.business_date_of(t, cutoff)
    )


@given(spec=schedules, a=dates, b=dates, c=dates)
def test_business_days_are_antisymmetric_and_add_up(
    spec: ScheduleSpec, a: date, b: date, c: date
) -> None:
    pair = both(spec)
    if pair is None:
        return
    schedule, _ = pair
    assert schedule.business_days(a, b) == -schedule.business_days(b, a)
    assert schedule.business_days(a, b) + schedule.business_days(
        b, c
    ) == schedule.business_days(a, c)


@given(spec=schedules, d=dates, n=st.integers(-30, 30))
def test_adding_business_days_round_trips(spec: ScheduleSpec, d: date, n: int) -> None:
    pair = both(spec)
    if pair is None:
        return
    schedule, _ = pair
    try:
        a = schedule.add_business_days(d, 0)
        b = schedule.add_business_days(a, n)
    except NoWorkingTimeError:
        return
    assert schedule.business_days(a, b) == n


@given(spec=schedules, d=dates, roll=rolls)
def test_rolled_dates_are_business_days(
    spec: ScheduleSpec, d: date, roll: Roll
) -> None:
    pair = both(spec)
    if pair is None:
        return
    schedule, _ = pair
    try:
        rolled = schedule.add_business_days(d, 0, roll=roll)
    except NoWorkingTimeError:
        return
    assert schedule.is_business_day(rolled)
    if schedule.is_business_day(d):
        assert rolled == d
