# SPDX-FileCopyrightText: 2026 Karthik P
# SPDX-License-Identifier: MIT

"""Batch methods on pandas Series (ADR 0026)."""

from __future__ import annotations

import subprocess
import sys
from collections.abc import Callable
from datetime import UTC, datetime, time, timedelta
from typing import Any, Literal

import numpy as np
import pandas as pd
import pytest
from support.warned import points_at
from workclock import CombinedSchedule, OutOfRangeError, Schedule, WorkDay

LONDON = "Europe/London"
HOUR = timedelta(hours=1)


@pytest.fixture(params=["schedule", "combined"])
def office(request: pytest.FixtureRequest) -> Schedule | CombinedSchedule:
    schedule = Schedule([WorkDay(time(9), time(17))], time_zone=LONDON)
    return schedule if request.param == "schedule" else schedule & schedule


def column(*values: str | None, zone: str = LONDON) -> pd.Series[pd.Timestamp]:
    index = pd.Index([f"t{i}" for i in range(len(values))])
    return pd.to_datetime(pd.Series(values, index=index)).dt.tz_localize(zone)


def us(values: list[timedelta | None], like: pd.Series[pd.Timestamp]) -> pd.Series:
    return pd.Series(values, index=like.index, dtype="timedelta64[us]")


def test_between_takes_series_or_a_single_end(
    office: Schedule | CombinedSchedule,
) -> None:
    starts = column("2026-01-05 16:00", "2026-01-06 10:00")
    ends = column("2026-01-06 10:00", "2026-01-06 12:00")
    result = office.between_many(starts, ends.dt.tz_convert("Asia/Tokyo"))
    pd.testing.assert_series_equal(result, us([2 * HOUR, 2 * HOUR], starts))

    one = datetime(2026, 1, 6, 12, tzinfo=UTC)
    for end in (one, pd.Timestamp(one)):
        result = office.between_many(starts, end)
        pd.testing.assert_series_equal(result, us([4 * HOUR, 2 * HOUR], starts))


@pytest.mark.parametrize("unit", ["s", "ms", "us", "ns"])
def test_shifts_return_the_input_zone_in_microseconds(
    office: Schedule | CombinedSchedule, unit: Literal["s", "ms", "us", "ns"]
) -> None:
    opened = column("2026-01-05 16:00", "2026-01-06 10:00", zone="Asia/Kolkata")
    opened = opened.dt.as_unit(unit)
    amounts = pd.Series([HOUR, 2 * HOUR], index=opened.index)
    for method, single, delta in (
        (office.add_many, office.add, amounts),
        (office.sub_many, office.sub, amounts),
        (office.add_many, office.add, HOUR),
        (office.add_many, office.add, pd.Timedelta(HOUR)),
        (office.sub_many, office.sub, np.timedelta64(1, "h")),
    ):
        result = method(opened, delta)
        deltas = amounts if delta is amounts else [HOUR] * 2
        expected = pd.Series(
            [single(t, d) for t, d in zip(opened, deltas, strict=True)],
            index=opened.index,
            dtype="datetime64[us, Asia/Kolkata]",
        )
        pd.testing.assert_series_equal(result, expected)


@pytest.mark.parametrize("day", ["2026-03-29", "2026-10-25"])
def test_dst_days_match_single_calls(day: str) -> None:
    always = Schedule([WorkDay(time(0), time(0), days=range(7))], time_zone=LONDON)
    starts = column(f"{day} 00:00")
    end = starts.iloc[0] + pd.DateOffset(days=1)
    worked = always.between_many(starts, end)
    assert worked.iloc[0] == always.between(starts.iloc[0], end)
    assert worked.iloc[0] != timedelta(days=1)
    assert always.add_many(starts, worked).iloc[0] == end


def test_missing_values_give_missing_results(
    office: Schedule | CombinedSchedule,
) -> None:
    starts = column("2026-01-05 10:00", None, "2026-01-05 10:00")
    ends = column("2026-01-05 11:00", "2026-01-05 11:00", None)
    pd.testing.assert_series_equal(
        office.between_many(starts, ends), us([HOUR, None, None], starts)
    )
    amounts = us([HOUR, HOUR, None], starts)
    for shift in (office.add_many, office.sub_many):
        assert shift(starts, amounts).isna().tolist() == [False, True, True]
        assert shift(starts, HOUR).isna().tolist() == [False, True, False]
    for missing in (None, pd.NaT):
        assert office.between_many(starts, missing).isna().all()  # type: ignore[arg-type]
        assert office.add_many(starts, missing).isna().all()  # type: ignore[arg-type]


def test_empty_series(office: Schedule | CombinedSchedule) -> None:
    empty = column()
    pd.testing.assert_series_equal(office.between_many(empty, empty), us([], empty))
    result = office.add_many(empty, HOUR)
    assert str(result.dtype) == "datetime64[us, Europe/London]"
    assert result.empty


def test_different_indexes_are_not_aligned(
    office: Schedule | CombinedSchedule,
) -> None:
    starts = column("2026-01-05 10:00", "2026-01-05 11:00")
    with pytest.raises(ValueError, match="same index"):
        office.between_many(starts, starts.iloc[::-1])
    with pytest.raises(ValueError, match="same index"):
        office.add_many(starts, pd.Series([HOUR, HOUR]))


def test_naive_values_are_rejected(office: Schedule | CombinedSchedule) -> None:
    aware = column("2026-01-05 10:00")
    naive = aware.dt.tz_localize(None)
    calls: list[Callable[[], object]] = [
        lambda: office.between_many(naive, aware),
        lambda: office.between_many(aware, naive),
        lambda: office.add_many(naive, HOUR),
        lambda: office.sub_many(naive.iloc[:0], HOUR),
    ]
    for call in calls:
        with pytest.raises(ValueError, match=r"dt\.tz_localize"):
            call()
    with pytest.raises(ValueError, match="naive"):
        office.between_many(aware, datetime(2026, 1, 5))


def test_wrong_second_arguments_are_rejected(
    office: Schedule | CombinedSchedule,
) -> None:
    starts = column("2026-01-05 10:00")
    for end in (list(starts), starts.astype(str), "2026-01-05T11:00Z"):
        with pytest.raises(TypeError):
            office.between_many(starts, end)  # type: ignore[arg-type]
    for delta in ([HOUR], pd.Series([1], index=starts.index), 1):
        with pytest.raises(TypeError):
            office.add_many(starts, delta)  # type: ignore[arg-type]


def test_digits_below_a_microsecond_are_rejected(
    office: Schedule | CombinedSchedule,
) -> None:
    whole = column("2026-01-05 10:00", None, "2026-01-05 10:00").dt.as_unit("ns")
    fine = whole + pd.Series(
        np.array([0, 0, 1], dtype="timedelta64[ns]"), index=whole.index
    )
    nanos = pd.Timedelta(1, unit="ns")
    calls: list[tuple[Callable[[], object], int]] = [
        (lambda: office.between_many(fine, whole), 2),
        (lambda: office.between_many(whole, fine), 2),
        (lambda: office.between_many(whole, fine.iloc[2]), 0),
        (lambda: office.add_many(fine, HOUR), 2),
        (lambda: office.add_many(whole, nanos), 0),
        (lambda: office.add_many(whole, nanos.to_timedelta64()), 0),
    ]
    for call, item in calls:
        with pytest.raises(ValueError, match=rf"item {item}: .*below a microsecond"):
            call()


def test_errors_name_the_row_in_the_column() -> None:
    office = Schedule([WorkDay(time(9), time(17))], time_zone=LONDON)
    starts = column(None, "2026-01-05 10:00")
    far = np.array([0, 10**18], dtype="timedelta64[us]")
    with pytest.raises(OutOfRangeError, match="item 1"):
        office.add_many(starts, pd.Series(far, index=starts.index))


def test_pandas_is_not_imported_without_a_series() -> None:
    code = """
import sys
from datetime import datetime, time, timedelta, timezone
import numpy as np
from workclock import Schedule, WorkDay

office = Schedule([WorkDay(time(9), time(17))])
start = datetime(2026, 1, 5, 9, tzinfo=timezone.utc)
office.between_many([start], [start])
office.add_many([start], timedelta(hours=1))
office.sub_many(np.array([0], dtype="datetime64[us]"), timedelta(hours=1))
assert "pandas" not in sys.modules
"""
    subprocess.run([sys.executable, "-c", code], check=True)


def test_object_series_are_still_sequences(
    office: Schedule | CombinedSchedule,
) -> None:
    starts = column("2026-01-05 10:00").astype(object)
    end = [starts.iloc[0] + HOUR]
    with pytest.warns(DeprecationWarning, match="reading a Series as a sequence"):
        assert office.between_many(starts, end) == [HOUR]  # type: ignore[call-overload]
    with pytest.warns(DeprecationWarning, match="reading a Series as a sequence"):
        assert office.add_many(starts, HOUR) == end


def test_other_array_types_are_deprecated_sequences(
    office: Schedule | CombinedSchedule,
) -> None:
    starts: Any = column("2026-01-05 10:00")
    index: Any = pd.DatetimeIndex(starts)
    calls: list[Callable[[], object]] = [
        lambda: office.status_many(starts),
        lambda: office.next_change_many(starts),
        lambda: office.previous_change_many(starts),
        lambda: office.between_many(index, [starts.iloc[0]]),
    ]
    for call in calls:
        with pytest.warns(DeprecationWarning, match=r"pass list\(values\)") as caught:
            assert isinstance(call(), list)
        assert points_at(caught[0], __file__)


def test_series_of_dates_are_deprecated_sequences() -> None:
    office = Schedule([WorkDay(time(9), time(17))])
    day = datetime(2026, 1, 5).date()
    days = pd.Series([day])
    calls: list[tuple[Callable[[], object], object]] = [
        (lambda: office.is_business_day_many(days), [True]),  # type: ignore[call-overload]
        (lambda: office.business_days_many(days, [day]), [0]),  # type: ignore[call-overload]
        (lambda: office.add_business_days_many(days, 0), [day]),  # type: ignore[call-overload]
    ]
    for call, expected in calls:
        with pytest.warns(DeprecationWarning, match="reading a Series as a sequence"):
            assert call() == expected


def test_dropping_digits_below_a_microsecond_is_deprecated(
    office: Schedule | CombinedSchedule,
) -> None:
    fine = pd.Timestamp("2026-01-05T10:00:00.000000999Z")
    end = datetime(2026, 1, 5, 12, tzinfo=UTC)
    nanos = pd.Timedelta(1999, unit="ns")
    match = "digits below a microsecond, which are dropped"
    with pytest.warns(DeprecationWarning, match=match) as caught:
        assert office.between(fine, end) == 2 * HOUR
    assert points_at(caught[0], __file__)
    with pytest.warns(DeprecationWarning, match=match):
        assert office.between_many([fine], [end]) == [2 * HOUR]
    with pytest.warns(DeprecationWarning, match=match):
        assert office.add(end, nanos) == end + timedelta(microseconds=1)


def test_arrays_read_series_and_timestamps_exactly(
    office: Schedule | CombinedSchedule,
) -> None:
    starts = np.array(["2026-01-05T10", "2026-01-05T11"], dtype="datetime64[us]")
    ends = column("2026-01-05 12:00", "2026-01-05 12:00")
    assert office.between_many(starts, ends).tolist() == [2 * HOUR, HOUR]  # type: ignore[call-overload]
    fine = pd.Timestamp("2026-01-05T12:00:00.000000001Z")
    for bad in (fine, [ends.iloc[0], fine]):
        with pytest.raises(ValueError, match=r"^item \d: Timestamp.*below a micro"):
            office.between_many(starts, bad)  # type: ignore[arg-type]
