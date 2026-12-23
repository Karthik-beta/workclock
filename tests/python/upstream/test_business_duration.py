# SPDX-FileCopyrightText: 2026 Karthik P
# SPDX-License-Identifier: MIT

"""Compatibility cases from Gnaneshwar's business-duration 0.68 README."""

import sys
import time as clock
from datetime import UTC, date, datetime, time
from itertools import repeat
from math import isnan, nan
from zoneinfo import ZoneInfo

import business_duration as upstream
import holidays
import pandas as pd
import pytest
from workclock.compat.business_duration import businessDuration


def test_us_holidays_readme_example() -> None:
    start = pd.Timestamp(2017, 7, 1, 2, 2)
    end = pd.Timestamp(2017, 7, 7, 4, 48)
    days_off = holidays.country_holidays("US", subdiv="CA")
    args = time(7), time(17), [5, 6], days_off, "hour"
    assert upstream.businessDuration(start, end, *args) == 30
    assert businessDuration(start, end, *args) == 30


def test_inclusive_dates_readme_example() -> None:
    start, end = date(2018, 1, 1), date(2018, 3, 31)
    assert upstream.businessDuration(start, end, unit="day") == 65
    assert businessDuration(start, end, unit="day") == 65


def test_pandas_map_readme_example() -> None:
    # The README's Sample.xls is absent upstream. Use a small ticket table
    # with a weekend, a holiday, and a missing end time.
    tickets = pd.DataFrame(
        {
            "created": pd.to_datetime(["2017-12-29 16:00", "2018-01-02 09:00"]),
            "resolved": [pd.Timestamp("2018-01-02 10:00"), pd.NaT],
        },
        index=pd.Index(["a", "b"], name="ticket"),
    )
    days_off = {date(2018, 1, 1): "New Year's Day"}
    args = (time(8), time(17), [5, 6], days_off, "hour")
    expected = pd.Series([3.0, float("nan")], index=tickets.index)
    before = map(
        upstream.businessDuration,
        tickets["created"],
        tickets["resolved"],
        *map(repeat, args),
    )
    pd.testing.assert_series_equal(
        pd.Series(list(before), index=tickets.index), expected
    )
    after = [
        businessDuration(start, end, *args)
        for start, end in zip(tickets["created"], tickets["resolved"], strict=True)
    ]
    pd.testing.assert_series_equal(pd.Series(after, index=tickets.index), expected)
    pd.testing.assert_series_equal(
        businessDuration(tickets["created"], tickets["resolved"], *args), expected
    )


@pytest.mark.parametrize(
    ("unit", "expected"), [("sec", 3600), ("min", 60), ("hour", 1), ("day", 1 / 24)]
)
def test_units(unit: str, expected: float) -> None:
    start, end = datetime(2026, 1, 4, 9), datetime(2026, 1, 4, 10)
    assert businessDuration(start, end) == upstream.businessDuration(start, end) == 0
    assert (
        businessDuration(start, end, weekendlist=None)
        == upstream.businessDuration(start, end, weekendlist=None)
        == 60
    )
    assert businessDuration(start, end, weekendlist=[], unit=unit) == expected


def test_invalid_ranges_and_options() -> None:
    start, end = datetime(2026, 1, 5, 9), datetime(2026, 1, 5, 10)
    for duration in (upstream.businessDuration, businessDuration):
        assert isnan(duration(end, start))
        assert isnan(duration(date(2026, 1, 6), date(2026, 1, 5)))
        assert isnan(duration(None, end))
        assert isnan(duration(start, end, starttime=time(9)))
        assert isnan(duration(start, end, unit="hours"))
        assert duration(start, end, weekendlist=list(range(7))) == 0
        assert duration(start, end, time(9), time(9)) == 0
        assert duration(start, end, holidaylist=[start.date()]) == 0


def test_issue_295_empty_windows_preserve_invalid_ranges() -> None:
    start, end = datetime(2026, 1, 5, 9), datetime(2026, 1, 5, 10)
    starts = pd.Series([start, end, pd.NaT])
    ends = pd.Series([end, start, end])
    expected = pd.Series([0.0, float("nan"), float("nan")])
    for opens, closes, weekend in [
        (time(9), time(9), []),
        (None, None, list(range(7))),
    ]:
        assert businessDuration(start, end, opens, closes, weekend) == 0
        pd.testing.assert_series_equal(
            businessDuration(starts, ends, opens, closes, weekend), expected
        )


def test_business_duration_issue_7_outside_overnight_shift() -> None:
    start = datetime(2021, 11, 15, 2)
    end = datetime(2021, 11, 15, 4, 48)
    assert businessDuration(start, end, time(17), time(1), unit="hour") == 0


def test_business_duration_issue_8_full_day_after_holiday_weekend() -> None:
    start = datetime(2021, 1, 1, 11, 10, 43)
    end = datetime(2021, 1, 5, 10, 45, 41)
    assert (
        businessDuration(
            start,
            end,
            time(0),
            time(23, 59, 59),
            holidaylist=[start.date()],
            unit="sec",
        )
        == 125_141
    )


def test_exact_midnight_and_fractional_seconds() -> None:
    start, end = datetime(2026, 1, 5, 23, 59, 58), datetime(2026, 1, 5, 23, 59, 59)
    assert upstream.businessDuration(start, end, unit="sec") == 2
    assert businessDuration(start, end, unit="sec") == 1
    assert businessDuration(start, end.replace(microsecond=500000), unit="sec") == 1.5


def test_overnight_tail_and_holiday() -> None:
    start, end = datetime(2026, 1, 10, 0), datetime(2026, 1, 10, 2)
    assert upstream.businessDuration(start, end, time(21), time(3), unit="hour") == 0
    assert businessDuration(start, end, time(21), time(3), unit="hour") == 2
    assert (
        businessDuration(
            start, end, time(21), time(3), holidaylist=[end.date()], unit="hour"
        )
        == 0
    )


def test_elapsed_time_across_dst_in_scalar_and_series() -> None:
    zone = ZoneInfo("America/New_York")
    start = datetime(2026, 3, 8, 0, tzinfo=zone)
    end = datetime(2026, 3, 8, 4, tzinfo=zone)
    assert upstream.businessDuration(start, end, weekendlist=None, unit="hour") == 4
    assert businessDuration(start, end, weekendlist=None, unit="hour") == 3
    assert (
        businessDuration(start, end.astimezone(UTC), weekendlist=None, unit="hour") == 3
    )
    starts = pd.Series([start, start, end])
    ends = pd.Series([end, pd.NaT, start])
    pd.testing.assert_series_equal(
        businessDuration(starts, ends, weekendlist=None, unit="hour"),
        pd.Series([3.0, float("nan"), float("nan")]),
    )


def test_pandas_index_and_date_series() -> None:
    starts = pd.Series([date(2026, 1, 5), date(2026, 1, 6)], index=["x", "x"])
    ends = starts.copy()
    pd.testing.assert_series_equal(
        businessDuration(starts, ends, unit="day"),
        pd.Series([1.0, 1.0], index=["x", "x"]),
    )
    with pytest.raises(ValueError, match="same index"):
        businessDuration(starts, ends.set_axis(["x", "y"]))
    pd.testing.assert_series_equal(
        businessDuration(starts.iloc[:0], ends.iloc[:0]),
        pd.Series(dtype=float, index=starts.index[:0]),
    )


def test_one_series_with_one_scalar_is_rejected() -> None:
    start = datetime(2026, 1, 5, 9)
    series = pd.Series([start, start])
    for first, second in [(series, start), (start, series)]:
        with pytest.raises(TypeError, match="pass two scalars or two pandas Series"):
            businessDuration(first, second)  # type: ignore[call-overload]


def test_missing_scalars_without_pandas(monkeypatch: pytest.MonkeyPatch) -> None:
    monkeypatch.delitem(sys.modules, "pandas")
    end = datetime(2026, 1, 5, 10)
    for missing in (None, nan):
        assert isnan(businessDuration(missing, end))
        assert isnan(businessDuration(end, missing))


def test_other_scalars_are_rejected() -> None:
    end = datetime(2026, 1, 5, 10)
    for first, second in [("2026-01-05", end), (end, "2026-01-05")]:
        with pytest.raises(TypeError, match="must be dates or datetimes"):
            businessDuration(first, second)  # type: ignore[call-overload]


def test_nanoseconds_are_rejected_at_either_end() -> None:
    start, end = pd.Timestamp(2026, 1, 5, 9), pd.Timestamp(2026, 1, 5, 10)
    nanosecond = pd.Timedelta(1, unit="ns")
    for first, second in [(start + nanosecond, end), (start, end + nanosecond)]:
        with pytest.raises(
            ValueError,
            match="businessDuration does not support digits below a microsecond",
        ):
            businessDuration(first, second)


def test_an_empty_range_is_zero() -> None:
    start = datetime(2026, 1, 5, 9)
    assert businessDuration(start, start) == 0


@pytest.mark.skipif(not hasattr(clock, "tzset"), reason="needs time.tzset")
def test_date_end_ignores_the_host_time_zone(monkeypatch: pytest.MonkeyPatch) -> None:
    try:
        with monkeypatch.context() as patch:
            patch.setenv("TZ", "Etc/GMT-14")
            clock.tzset()
            start = datetime(2026, 1, 5, 23)
            assert businessDuration(start, date(2026, 1, 5), unit="hour") == 1
    finally:
        clock.tzset()


@pytest.mark.parametrize("days_off", [None, []])
def test_the_start_zone_defines_the_daily_window(days_off: list[date] | None) -> None:
    starts = [
        datetime(2026, 1, 5, 8, tzinfo=ZoneInfo(zone))
        for zone in ("America/New_York", "Asia/Kolkata")
    ]
    ends = [start.replace(hour=10) for start in starts]
    args = time(9), time(17), [5, 6], days_off, "hour"
    for start, end in zip(starts, ends, strict=True):
        assert businessDuration(start, end, *args) == 1
    pd.testing.assert_series_equal(
        businessDuration(
            pd.Series(starts, dtype=object), pd.Series(ends, dtype=object), *args
        ),
        pd.Series([1.0, 1.0]),
    )


def test_one_shot_holidays_apply_to_every_time_zone() -> None:
    starts = pd.Series(
        [
            datetime(2026, 1, 5, 9, tzinfo=ZoneInfo(zone))
            for zone in ("America/New_York", "Asia/Kolkata")
        ],
        dtype=object,
    )
    ends = pd.Series([start.replace(hour=10) for start in starts], dtype=object)
    days_off = (day for day in [date(2026, 1, 5)])
    pd.testing.assert_series_equal(
        businessDuration(starts, ends, holidaylist=days_off), pd.Series([0.0, 0.0])
    )


def test_every_row_of_an_empty_window_is_zero() -> None:
    starts = pd.Series([datetime(2026, 1, 5, 9), datetime(2026, 1, 6, 9)])
    pd.testing.assert_series_equal(
        businessDuration(starts, starts, time(9), time(9)), pd.Series([0.0, 0.0])
    )


def test_an_unknown_unit_keeps_the_index_and_float_dtype() -> None:
    starts = pd.Series([datetime(2026, 1, 5, 9)] * 2, index=["x", "y"])
    for series in (starts, starts.iloc[:0]):
        pd.testing.assert_series_equal(
            businessDuration(series, series, unit="hours"),
            pd.Series(nan, index=series.index, dtype=float),
        )


def test_holiday_objects_are_filled_for_years_before_1970() -> None:
    day = date(1969, 12, 25)
    days_off = holidays.country_holidays("US")
    assert businessDuration(day, day, holidaylist=days_off, unit="day") == 0


def test_holiday_years_follow_the_start_zone() -> None:
    start = datetime(2026, 12, 31, tzinfo=ZoneInfo("Asia/Kolkata"))
    end = datetime(2026, 12, 31, 20, tzinfo=UTC)  # 1 January in Kolkata
    days_off = holidays.country_holidays("US")
    assert businessDuration(start, end, holidaylist=days_off, unit="hour") == 24
