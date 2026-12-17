# SPDX-FileCopyrightText: 2026 Karthik P
# SPDX-License-Identifier: MIT

"""Relations between the operations' own answers on random schedules.

They need no oracle, so unlike ``test_properties.py`` they run at microsecond
resolution, in the years 1900 to 2200 and with many holidays and special dates.
``crates/workclock/tests/relations.rs`` has the full set; these are the ones
that also exercise the conversions in the binding.
"""

from dataclasses import replace
from datetime import UTC, date, datetime, time, timedelta
from typing import NamedTuple

from hypothesis import given
from hypothesis import strategies as st
from support.fixture import HolidaySpec, RuleSpec, ScheduleSpec, SpecialDaySpec
from support.strategies import DAYS
from support.typed import build
from workclock import NoWorkingTimeError, OutOfRangeError, Schedule, Status

# Besides zones with ordinary DST: a half-hour change (Lord Howe), an offset
# with seconds until 1937 (Amsterdam) and a skipped date (Apia).
ZONES = [
    "UTC",
    "Asia/Kolkata",
    "America/New_York",
    "Europe/London",
    "Australia/Lord_Howe",
    "Europe/Amsterdam",
    "Pacific/Apia",
]
TICK = timedelta(microseconds=1)
DAY = timedelta(days=1)
# Instants stay this close to the anchor date, so that a range is shorter than
# the cap on a period's length.
REACH = 180


Period = tuple[datetime, datetime]


class Case(NamedTuple):
    """A random schedule and three instants in order, all around one date."""

    spec: ScheduleSpec
    a: datetime
    b: datetime
    c: datetime


zones = st.one_of(st.none(), st.sampled_from(ZONES))
# Mostly quarter hours, so that rules touch, and otherwise any microsecond.
times_of_day = st.one_of(
    st.builds(time, st.integers(0, 23), st.sampled_from([0, 15, 30, 45])),
    st.times(),
).map(time.isoformat)
rules = st.builds(
    RuleSpec,
    start=times_of_day,
    end=times_of_day,
    days=st.lists(st.sampled_from(DAYS), min_size=1, max_size=7, unique=True),
    zone=zones,
)
durations = st.timedeltas(timedelta(hours=-2000), timedelta(hours=2000))


@st.composite
def cases(draw: st.DrawFn) -> Case:
    anchor = draw(st.dates(date(1900, 1, 1), date(2200, 12, 31)))
    near = st.integers(-REACH, REACH).map(lambda d: (anchor + d * DAY).isoformat())
    holidays = st.builds(
        HolidaySpec, dates=st.lists(near, min_size=1, max_size=50), zone=zones
    )
    special_days = st.builds(
        SpecialDaySpec,
        start=times_of_day,
        end=times_of_day,
        dates=st.lists(near, min_size=1, max_size=20),
        zone=zones,
    )
    spec = ScheduleSpec(
        zone=draw(st.sampled_from(ZONES)),
        workdays=draw(st.lists(rules, min_size=1, max_size=3)),
        breaks=draw(st.lists(rules, max_size=2)),
        holidays=draw(st.lists(holidays, max_size=2)),
        specialdays=draw(st.lists(special_days, max_size=2)),
    )
    midnight = datetime.combine(anchor, time(), UTC)
    offsets = st.timedeltas(-REACH * DAY, REACH * DAY)
    a, b, c = sorted(midnight + draw(offsets) for _ in range(3))
    return Case(spec, a, b, c)


def engine(spec: ScheduleSpec) -> Schedule | None:
    """The schedule, or None if it has no working time."""
    try:
        return build(spec)
    except NoWorkingTimeError:
        return None


def utc(period: Period) -> Period:
    """The period in UTC: elsewhere, comparisons ignore or reject DST folds."""
    return period[0].astimezone(UTC), period[1].astimezone(UTC)


def periods(schedule: Schedule, a: datetime, b: datetime) -> list[Period]:
    return [utc(period) for period in schedule.periods(a, b)]


def joined(pieces: list[Period]) -> list[Period]:
    """The pieces, in order, with those that touch made into one."""
    result: list[Period] = []
    for start, end in pieces:
        if result and result[-1][1] == start:
            start = result.pop()[0]
        result.append((start, end))
    return result


@given(case=cases(), d=durations)
def test_add_and_sub_are_exact(case: Case, d: timedelta) -> None:
    schedule = engine(case.spec)
    if schedule is None:
        return
    try:
        x = schedule.add(case.a, d).astimezone(UTC)
    except (NoWorkingTimeError, OutOfRangeError):
        # Out of range when a shift lasts a moment a week.
        return
    assert schedule.between(case.a, x) == d
    assert schedule.sub(case.a, -d) == x
    if d > timedelta():
        assert schedule.is_working(x - TICK)
    if d < timedelta():
        assert schedule.is_working(x)


@given(case=cases())
def test_between_is_antisymmetric_and_additive(case: Case) -> None:
    schedule = engine(case.spec)
    if schedule is None:
        return
    _, a, b, c = case
    assert schedule.between(b, a) == -schedule.between(a, b)
    assert schedule.between(a, b) + schedule.between(b, c) == schedule.between(a, c)


@given(case=cases())
def test_periods_sum_to_between_and_join_up(case: Case) -> None:
    schedule = engine(case.spec)
    if schedule is None:
        return
    _, a, b, c = case
    whole = periods(schedule, a, c)
    total = sum((end - start for start, end in whole), timedelta())
    assert total == schedule.between(a, c)
    assert joined(periods(schedule, a, b) + periods(schedule, b, c)) == whole


@given(case=cases())
def test_next_and_previous_period_agree_with_periods(case: Case) -> None:
    schedule = engine(case.spec)
    if schedule is None:
        return
    _, a, _, c = case
    found = periods(schedule, a, c)
    if not found:
        return
    start, end = utc(schedule.next_period(a))
    assert (start, min(end, c)) == found[0]
    start, end = utc(schedule.previous_period(c))
    assert (max(start, a), end) == found[-1]


@given(case=cases())
def test_changes_are_the_edges_of_periods(case: Case) -> None:
    schedule = engine(case.spec)
    if schedule is None:
        return
    a, b, c = case.a, case.b, case.c
    # Periods are clipped to the range, so its own ends are not edges.
    edges = [x for p in schedule.periods(a, c) for x in p if a < x < c]
    following = next((x for x in edges if x > b), None)
    preceding = next((x for x in reversed(edges) if x <= b), None)
    change, last = schedule.next_change(b), schedule.previous_change(b)
    assert (change if change is not None and change < c else None) == following
    assert (last if last is not None and last > a else None) == preceding
    is_open = schedule.is_working(b)
    assert schedule.status(b) == Status(
        is_open, change if is_open else None, None if is_open else change
    )


@given(case=cases(), zone=zones)
def test_a_holiday_never_adds_working_time(case: Case, zone: str | None) -> None:
    schedule = engine(case.spec)
    if schedule is None:
        return
    spec, a, b, c = case
    holiday = HolidaySpec(dates=[b.date().isoformat()], zone=zone)
    with_holiday = build(replace(spec, holidays=[*spec.holidays, holiday]))
    assert with_holiday.between(a, c) <= schedule.between(a, c)


@given(case=cases())
def test_rule_order_and_duplicates_do_not_matter(case: Case) -> None:
    schedule = engine(case.spec)
    if schedule is None:
        return
    spec, a, _, c = case
    shuffled = build(
        replace(
            spec,
            workdays=spec.workdays[::-1] + spec.workdays,
            breaks=spec.breaks[::-1] + spec.breaks,
            holidays=spec.holidays[::-1] + spec.holidays,
            specialdays=spec.specialdays[::-1] + spec.specialdays,
        )
    )
    assert periods(shuffled, a, c) == periods(schedule, a, c)


@given(case=cases(), m=st.integers(1, 100), n=st.integers(0, 100), back=st.booleans())
def test_business_days_add_up_in_one_direction(
    case: Case, m: int, n: int, back: bool
) -> None:
    """``m`` is not 0, which rolls a date that is not a business day."""
    schedule = engine(case.spec)
    if schedule is None:
        return
    if back:
        m, n = -m, -n
    d = case.b.date()
    try:
        once = schedule.add_business_days(d, m + n)
        twice = schedule.add_business_days(schedule.add_business_days(d, m), n)
    except NoWorkingTimeError:
        return
    assert twice == once
