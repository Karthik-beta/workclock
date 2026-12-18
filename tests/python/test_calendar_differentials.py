# SPDX-FileCopyrightText: 2026 Karthik P
# SPDX-License-Identifier: MIT

"""NumPy business-date comparisons and regressions linked from MIGRATING.md."""

from __future__ import annotations

import operator
from datetime import UTC, date, datetime, time, timedelta, timezone
from typing import Literal
from zoneinfo import ZoneInfo

import businesstimedelta as upstream
import holidays
import numpy as np
import pytest
import pytz
from hypothesis import example, given
from hypothesis import strategies as st
from workclock import (
    Holidays,
    NoWorkingTimeError,
    OutOfRangeError,
    Roll,
    Schedule,
    UnknownZoneError,
    WorkclockError,
    WorkDay,
    compat,
)

dates = st.dates(min_value=date(2025, 12, 1), max_value=date(2026, 4, 30))
weekdays = st.sets(st.integers(0, 6), min_size=1)
holiday_dates = st.lists(dates, unique=True, max_size=10)


@given(days=weekdays, closed=holiday_dates, a=dates, b=dates)
@example(
    days=set(range(5)),
    closed=[date(2026, 1, 5)],
    a=date(2026, 1, 2),
    b=date(2026, 1, 5),
)
def test_business_day_counts_match_numpy(
    days: set[int], closed: list[date], a: date, b: date
) -> None:
    schedule = Schedule([WorkDay(time(9), time(17), days), Holidays(closed)])
    weekmask = [day in days for day in range(7)]
    start, end = sorted((a, b))
    count = np.busday_count(start, end, weekmask=weekmask, holidays=closed)
    # NumPy excludes the original end even when reversed. workclock negates
    # the forward range, so use the same ascending interval as the reference.
    assert schedule.business_days(start, end) == count
    assert schedule.business_days(end, start) == -count
    starts = np.array([start, end, start], dtype="datetime64[D]")
    ends = np.array([end, start, start], dtype="datetime64[D]")
    np.testing.assert_array_equal(
        schedule.business_days_many(starts, ends), [count, -count, 0]
    )


@pytest.mark.parametrize(
    ("roll", "numpy_roll"),
    [
        ("following", "following"),
        ("preceding", "preceding"),
        ("modified_following", "modifiedfollowing"),
        ("modified_preceding", "modifiedpreceding"),
    ],
)
@given(days=weekdays, closed=holiday_dates, day=dates, n=st.integers(1, 20))
@example(days=set(range(5)), closed=[], day=date(2026, 1, 31), n=1)
@example(days=set(range(5)), closed=[], day=date(2026, 2, 1), n=1)
@example(days=set(range(5)), closed=[date(2026, 1, 5)], day=date(2026, 1, 5), n=2)
def test_business_day_offsets_match_numpy(
    roll: Roll,
    numpy_roll: Literal[
        "following", "preceding", "modifiedfollowing", "modifiedpreceding"
    ],
    days: set[int],
    closed: list[date],
    day: date,
    n: int,
) -> None:
    schedule = Schedule([WorkDay(time(9), time(17), days), Holidays(closed)])
    calendar = np.busdaycalendar(
        weekmask=[weekday in days for weekday in range(7)], holidays=closed
    )
    counts = [-n, 0, n]
    # NumPy rolls before every offset. For nonzero counts, first roll
    # opposite the direction of travel to get a strictly earlier/later date.
    expected = [
        np.busday_offset(day, -n, roll="following", busdaycal=calendar),
        np.busday_offset(day, 0, roll=numpy_roll, busdaycal=calendar),
        np.busday_offset(day, n, roll="preceding", busdaycal=calendar),
    ]
    for offset, target in zip(counts, expected, strict=True):
        assert schedule.add_business_days(day, offset, roll=roll) == target.item()
    np.testing.assert_array_equal(
        schedule.add_business_days_many(
            np.array([day], dtype="datetime64[D]"), counts, roll=roll
        ),
        expected,
    )


def test_break_ending_with_the_shift_is_subtracted() -> None:
    start = datetime(2026, 1, 5, 9, tzinfo=UTC)
    end = start.replace(hour=17)
    ours = compat.Rules(
        [
            compat.WorkDayRule(time(9), time(17)),
            compat.LunchTimeRule(time(12), time(17)),
        ]
    )
    theirs = upstream.Rules(
        [
            upstream.WorkDayRule(time(9), time(17)),
            upstream.LunchTimeRule(time(12), time(17)),
        ]
    )
    assert ours.difference(start, end).hours == 3
    assert theirs.difference(start, end).hours == 8


def test_empty_workday_periods_and_arithmetic_raise() -> None:
    ours = compat.WorkDayRule(time(9), time(9))
    theirs = upstream.WorkDayRule(time(9), time(9))
    start = datetime(2026, 1, 6, 12, tzinfo=UTC)
    assert ours.difference(start, start + timedelta(days=1)).hours == 0
    assert theirs.difference(start, start + timedelta(days=1)).hours == 0
    assert theirs.next(start) == (datetime(2026, 1, 7, 9, tzinfo=UTC),) * 2
    assert theirs.previous(start) == (start.replace(hour=9),) * 2
    with pytest.raises(NoWorkingTimeError):
        ours.next(start)
    with pytest.raises(NoWorkingTimeError):
        ours.previous(start)
    with pytest.raises(NoWorkingTimeError):
        start + compat.BusinessTimeDelta(ours, hours=1)
    # Near the end of the date range upstream exhausts the few remaining
    # dates, demonstrating the search without waiting for millions of steps.
    with pytest.raises(OverflowError):
        datetime(9999, 12, 30, 12, tzinfo=UTC) + upstream.BusinessTimeDelta(
            theirs, hours=1
        )


def test_combined_rules_stop_searching_for_work() -> None:
    # The schedule had working time before São Paulo abolished DST.
    workday = compat.WorkDayRule(time(9), time(10), range(7), tz="Etc/GMT+3")
    lunch = compat.LunchTimeRule(time(9), time(10), range(7), tz="America/Sao_Paulo")
    start = datetime(2021, 1, 1, tzinfo=UTC)
    with pytest.raises(NoWorkingTimeError, match=r"366 days"):
        compat.Rules([workday, lunch]).next(start)


def test_results_keep_input_zone_when_moving_to_a_new_period() -> None:
    start = datetime(2026, 1, 5, 17, tzinfo=ZoneInfo("Asia/Tokyo"))
    ours = start + compat.BusinessTimeDelta(compat.WorkDayRule(), hours=1)
    theirs = start + upstream.BusinessTimeDelta(upstream.WorkDayRule(), hours=1)
    assert ours == theirs == datetime(2026, 1, 5, 10, tzinfo=UTC)
    assert ours.tzinfo is start.tzinfo
    assert theirs.tzinfo is pytz.utc


def test_negative_deltas_cross_shift_boundaries() -> None:
    monday = datetime(2026, 1, 5, 10, tzinfo=UTC)
    friday = datetime(2026, 1, 2, 16, tzinfo=UTC)
    ours = compat.BusinessTimeDelta(compat.WorkDayRule(time(9), time(17)), hours=-2)
    theirs = upstream.BusinessTimeDelta(
        upstream.WorkDayRule(time(9), time(17)), hours=-2
    )
    assert monday + ours == friday
    assert friday - ours == monday
    assert monday + theirs == monday.replace(hour=8)
    assert friday - theirs == friday.replace(hour=18)


def test_repeated_shift_start_uses_earlier_instant() -> None:
    start = datetime(2026, 11, 1, 4, tzinfo=UTC)
    ours = compat.WorkDayRule(time(1, 30), time(2, 30), [6], tz="America/New_York")
    theirs = upstream.WorkDayRule(
        time(1, 30), time(2, 30), [6], tz=pytz.timezone("America/New_York")
    )
    assert ours.next(start)[0] == start.replace(hour=5, minute=30)
    assert theirs.next(start)[0] == start.replace(hour=6, minute=30)


@pytest.mark.parametrize(("month", "day", "hours"), [(3, 8, 23), (11, 1, 25)])
def test_dst_holidays_end_at_local_midnight(month: int, day: int, hours: int) -> None:
    holiday = date(2026, month, day)
    query = datetime(2026, month, day, tzinfo=UTC)
    ours = compat.HolidayRule([holiday], tz="America/New_York").next(query)
    theirs = upstream.HolidayRule([holiday], tz=pytz.timezone("America/New_York")).next(
        query
    )
    assert ours[1] - ours[0] == timedelta(hours=hours)
    assert theirs[1] - theirs[0] == timedelta(hours=24)
    midnight = datetime.combine(holiday + timedelta(days=1), time())
    local_end = ours[1].astimezone(ZoneInfo("America/New_York"))
    assert local_end.replace(tzinfo=None) == midnight


def test_holiday_dates_are_snapshotted() -> None:
    dates_at_creation = [date(2026, 1, 6)]
    ours = compat.HolidayRule(dates_at_creation)
    theirs = upstream.HolidayRule(dates_at_creation)
    query = datetime(2026, 1, 5, tzinfo=UTC)
    dates_at_creation.append(query.date())
    assert ours.next(query)[0] == query + timedelta(days=1)
    assert theirs.next(query)[0] == query
    ours.holidays = theirs.holidays = [date(2026, 1, 7)]
    assert ours.next(query)[0] == query + timedelta(days=1)
    assert theirs.next(query)[0] == query + timedelta(days=2)


def test_python_holidays_are_preloaded_only_when_expandable() -> None:
    expanding = holidays.country_holidays("US", years=2026)
    frozen = holidays.country_holidays("US", years=2026, expand=False)
    rules = compat.HolidayRule(expanding), compat.HolidayRule(frozen)
    assert expanding.years == set(range(1970, 2101))
    assert frozen.years == {2026}
    with pytest.raises(NoWorkingTimeError):
        rules[0].next(datetime(2101, 1, 1, tzinfo=UTC))
    # The US calendar ends in 2100. Exercise on-demand expansion before 1970.
    query = datetime(1969, 1, 1, tzinfo=UTC)
    assert upstream.HolidayRule(expanding).next(query)[0] == query
    assert 1969 in expanding.years
    assert rules[0].next(query)[0] == query.replace(year=1970)
    frozen[date(2027, 1, 1)] = "New Year's Day"
    with pytest.raises(NoWorkingTimeError):
        rules[1].next(datetime(2027, 1, 1, tzinfo=UTC))


def test_holiday_lists_require_dates() -> None:
    new_year = datetime(2026, 1, 1, tzinfo=UTC)
    with pytest.raises(TypeError, match=r"datetime\.date"):
        compat.HolidayRule([new_year])
    assert upstream.HolidayRule([new_year]).next_holiday(new_year.date()) is None


@pytest.mark.parametrize("invalid_day", [1.0, 7])
def test_invalid_weekdays_are_rejected_when_used(invalid_day: float) -> None:
    query = datetime(2026, 1, 6, tzinfo=UTC)
    ours = compat.WorkDayRule(working_days=[0, invalid_day])  # type: ignore[list-item]
    theirs = upstream.WorkDayRule(working_days=[0, invalid_day])
    with pytest.raises(ValueError, match="days must be integers"):
        ours.difference(query, query + timedelta(days=1))
    assert theirs.difference(query, query + timedelta(days=1)).hours == (
        9 if invalid_day == 1.0 else 0
    )


def test_overlapping_shifts_form_one_period() -> None:
    monday = datetime(2026, 1, 5, tzinfo=UTC)
    ours = compat.Rules(
        [compat.WorkDayRule(time(9), time(14)), compat.WorkDayRule(time(13), time(17))]
    )
    theirs = upstream.Rules(
        [
            upstream.WorkDayRule(time(9), time(14)),
            upstream.WorkDayRule(time(13), time(17)),
        ]
    )
    assert (
        ours.next(monday)
        == ours.previous(monday.replace(hour=18))
        == (
            monday.replace(hour=9),
            monday.replace(hour=17),
        )
    )
    assert theirs.next(monday) == (monday.replace(hour=9), monday.replace(hour=14))
    assert theirs.previous(monday.replace(hour=18)) == (
        monday.replace(hour=13),
        monday.replace(hour=17),
    )


def test_holiday_previous_at_start_and_subtraction_across_holidays() -> None:
    first = datetime(2026, 1, 1, tzinfo=UTC)
    second = datetime(2026, 1, 4, tzinfo=UTC)
    closed = [first.date(), second.date()]
    ours = compat.HolidayRule(closed)
    theirs = upstream.HolidayRule(closed)
    assert ours.previous(second) == (first, first + timedelta(days=1))
    assert theirs.previous(second) == (second, second + timedelta(days=1))
    query = second + timedelta(days=1, hours=6)
    assert query - compat.BusinessTimeDelta(ours, hours=30) == first.replace(hour=18)
    upstream_delta = upstream.BusinessTimeDelta(theirs, hours=30)
    assert query - upstream_delta == second.replace(hour=18)


def test_custom_and_nested_rules() -> None:
    class Custom(compat.WorkDayRule):
        def next(self, dt: datetime) -> tuple[datetime, datetime]:
            return dt.replace(hour=11), dt.replace(hour=12)

    query = datetime(2026, 1, 5, tzinfo=UTC)
    ours = compat.Rules([compat.Rules([compat.WorkDayRule()])])
    theirs = upstream.Rules([upstream.Rules([upstream.WorkDayRule()])])
    with pytest.raises(TypeError, match="Rules cannot be used as working time"):
        ours.next(query)
    assert theirs.next(query)[0] == query.replace(hour=9)
    custom = Custom()
    assert custom.next(query)[0] == query.replace(hour=11)
    with pytest.raises(TypeError, match="not supported"):
        compat.Rules([custom]).next(query)


def test_rules_read_time_off_from_one_shot_iterable() -> None:
    query = datetime(2026, 1, 5, 9, tzinfo=UTC)
    end = query.replace(hour=17)
    ours = compat.Rules(iter([compat.WorkDayRule(), compat.LunchTimeRule()]))
    theirs = upstream.Rules(iter([upstream.WorkDayRule(), upstream.LunchTimeRule()]))
    assert ours.difference(query, end).hours == 7
    assert theirs.difference(query, end).hours == 8


def test_holiday_search_helpers_differ() -> None:
    first = datetime(2020, 1, 1, tzinfo=UTC)
    last = datetime(2026, 1, 1, tzinfo=UTC)
    ours = compat.HolidayRule([last.date()])
    theirs = upstream.HolidayRule([last.date()])
    assert theirs.next_holiday(first.date()) is None
    with pytest.raises(TypeError, match="date"):
        theirs.next(first)
    assert ours.next(first)[0] == last
    assert not hasattr(ours, "next_holiday")
    assert theirs.next(last, reverse=True) == theirs.previous(last)
    with pytest.raises(TypeError, match="reverse"):
        ours.next(last, reverse=True)  # type: ignore[call-arg]


def test_compat_accepts_iana_zone_objects_and_utc() -> None:
    query = datetime(2026, 1, 5, tzinfo=UTC)
    assert compat.WorkDayRule().tz is UTC
    assert upstream.WorkDayRule().tz is pytz.utc
    expected = query.replace(hour=3, minute=30)
    for tz in ("Asia/Kolkata", ZoneInfo("Asia/Kolkata"), pytz.timezone("Asia/Kolkata")):
        assert compat.WorkDayRule(tz=tz).next(query)[0] == expected
    fixed = timezone(timedelta(hours=1))
    with pytest.raises(TypeError, match="no IANA name"):
        compat.WorkDayRule(tz=fixed).next(query)
    with pytest.raises(AttributeError, match="localize"):
        upstream.WorkDayRule(tz=fixed).next(query)


def test_unsupported_delta_operands() -> None:
    ours = compat.BusinessTimeDelta(compat.WorkDayRule(), hours=1)
    theirs = upstream.BusinessTimeDelta(upstream.WorkDayRule(), hours=1)
    other = object()
    assert not operator.eq(ours, other)
    with pytest.raises(AttributeError, match="timedelta"):
        operator.eq(theirs, other)
    with pytest.raises(TypeError, match="unsupported operand"):
        operator.sub(ours, other)
    assert operator.sub(theirs, other) is None


def test_compat_errors_also_use_builtin_exception_hierarchy() -> None:
    last = date(9999, 12, 31)
    rule = compat.HolidayRule([last])
    with pytest.raises(OverflowError) as out_of_range:
        rule.next(datetime.combine(last - timedelta(days=1), time(12), UTC))
    assert isinstance(out_of_range.value, OutOfRangeError)
    assert isinstance(out_of_range.value, WorkclockError)
    new_year = compat.HolidayRule([date(2026, 1, 1)])
    with pytest.raises(ValueError, match="no holiday before") as no_work:
        new_year.previous(datetime(2026, 1, 1, tzinfo=UTC))
    assert isinstance(no_work.value, NoWorkingTimeError)
    assert isinstance(no_work.value, WorkclockError)
    unknown = compat.WorkDayRule(tz="Mars/Olympus_Mons")
    with pytest.raises(ValueError, match="Mars/Olympus_Mons") as unknown_zone:
        unknown.next(datetime(2026, 1, 5, tzinfo=UTC))
    assert isinstance(unknown_zone.value, UnknownZoneError)
    assert isinstance(unknown_zone.value, WorkclockError)
