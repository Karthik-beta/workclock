# SPDX-FileCopyrightText: 2026 Karthik P
# SPDX-License-Identifier: MIT

from __future__ import annotations

import warnings
from datetime import UTC, date, datetime, time, timedelta
from zoneinfo import ZoneInfo

import numpy as np
import pytest
from workclock import (
    Holidays,
    OutOfRangeError,
    Schedule,
    SpecialDay,
    WorkDay,
)


@pytest.fixture
def nights() -> Schedule:
    return Schedule([WorkDay(time(22), time(6))])


def utc(day: int, hour: int) -> datetime:
    return datetime(2026, 1, day, hour, tzinfo=UTC)


def test_lists_match_single_calls(nights: Schedule) -> None:
    starts = [utc(5, 20), utc(5, 23), utc(10, 12)]
    ends = [utc(6, 6), utc(5, 20), utc(12, 23)]
    hours = [timedelta(hours=h) for h in (4, -3, 0)]
    assert nights.between_many(starts, ends) == [
        nights.between(a, b) for a, b in zip(starts, ends, strict=True)
    ]
    assert nights.add_many(starts, hours) == [
        nights.add(t, d) for t, d in zip(starts, hours, strict=True)
    ]
    assert nights.sub_many(starts, hours) == [
        nights.sub(t, d) for t, d in zip(starts, hours, strict=True)
    ]


def test_empty_batch_lists(nights: Schedule) -> None:
    results = {
        "between_many": nights.between_many([], []),
        "add_many": nights.add_many([], []),
        "sub_many": nights.sub_many([], []),
        "status_many": nights.status_many([]),
        "next_change_many": nights.next_change_many([]),
        "previous_change_many": nights.previous_change_many([]),
        "is_business_day_many": nights.is_business_day_many([]),
        "business_days_many": nights.business_days_many([], []),
        "add_business_days_many": nights.add_business_days_many([], []),
    }
    for method, result in results.items():
        assert isinstance(result, list), method
        assert result == [], method


def test_empty_batch_arrays(nights: Schedule) -> None:
    instants = np.empty(0, dtype="datetime64[us]")
    durations = np.empty(0, dtype="timedelta64[us]")
    dates = np.empty(0, dtype="datetime64[D]")
    counts = np.empty(0, dtype=np.int64)
    status = nights.status_many(instants)
    assert isinstance(status, tuple)
    is_open, changes = status
    results = {
        "between_many": (
            nights.between_many(instants, instants.copy()),
            "timedelta64[us]",
        ),
        "add_many": (nights.add_many(instants, durations), "datetime64[us]"),
        "sub_many": (nights.sub_many(instants, durations), "datetime64[us]"),
        "status_many.is_open": (is_open, "bool"),
        "status_many.changes": (changes, "datetime64[us]"),
        "next_change_many": (nights.next_change_many(instants), "datetime64[us]"),
        "previous_change_many": (
            nights.previous_change_many(instants),
            "datetime64[us]",
        ),
        "is_business_day_many": (nights.is_business_day_many(dates), "bool"),
        "business_days_many": (nights.business_days_many(dates, dates.copy()), "int64"),
        "add_business_days_many": (
            nights.add_business_days_many(dates, counts),
            "datetime64[D]",
        ),
    }
    for method, (array, dtype) in results.items():
        assert isinstance(array, np.ndarray), method
        assert array.shape == (0,), method
        assert array.dtype == np.dtype(dtype), method


def test_batches_with_special_days_match_single_calls() -> None:
    # S6-S8: Tuesday's night is shorter, Monday's runs into Tuesday as usual.
    schedule = Schedule(
        [WorkDay(time(22), time(6)), SpecialDay(time(22), time(2), [date(2026, 1, 6)])]
    )
    starts = [utc(5, 22), utc(6, 0), utc(6, 22), utc(7, 1)]
    ends = [utc(7, 6), utc(6, 6), utc(7, 6), utc(8, 6)]
    hours = [timedelta(hours=h) for h in (10, 2, 4, -1)]
    assert schedule.between_many(starts, ends) == [
        schedule.between(a, b) for a, b in zip(starts, ends, strict=True)
    ]
    assert schedule.add_many(starts, hours) == [
        schedule.add(t, d) for t, d in zip(starts, hours, strict=True)
    ]
    assert schedule.sub_many(ends, hours) == [
        schedule.sub(t, d) for t, d in zip(ends, hours, strict=True)
    ]
    assert schedule.add_many([utc(6, 5)], timedelta(hours=2)) == [utc(6, 23)]


def test_a_single_amount_applies_to_every_datetime(nights: Schedule) -> None:
    starts = [utc(5, 22), utc(6, 22)]
    assert nights.add_many(starts, timedelta(hours=4)) == [utc(6, 2), utc(7, 2)]


def test_results_keep_each_input_tzinfo(nights: Schedule) -> None:
    kolkata = datetime(2026, 1, 6, 3, 30, tzinfo=ZoneInfo("Asia/Kolkata"))
    results = nights.add_many([utc(5, 22), kolkata], timedelta(hours=1))
    assert [r.tzinfo for r in results] == [UTC, ZoneInfo("Asia/Kolkata")]
    assert results == [utc(5, 23), utc(5, 23)]


def test_numpy_arrays_are_read_and_returned_as_utc(nights: Schedule) -> None:
    starts = np.array(["2026-01-05T22:00", "2026-01-06T22:00"], dtype="datetime64[us]")
    ends = np.array(["2026-01-06T06:00", "2026-01-07T06:00"], dtype="datetime64[us]")
    assert nights.between_many(starts, ends).tolist() == [timedelta(hours=8)] * 2
    added = nights.add_many(starts, np.array([4, 5], dtype="timedelta64[h]"))
    assert added.dtype == np.dtype("datetime64[us]")
    assert added.tolist() == [datetime(2026, 1, 6, 2), datetime(2026, 1, 7, 3)]
    subtracted = nights.sub_many(ends, timedelta(hours=4))
    assert subtracted.tolist() == [datetime(2026, 1, 6, 2), datetime(2026, 1, 7, 2)]


def test_numpy_results_keep_the_input_shape(nights: Schedule) -> None:
    grid = np.array(
        [
            ["2026-01-05T22:00", "2026-01-05T23:00", "2026-01-06T05:00"],
            ["2026-01-06T22:00", "2026-01-07T05:30", "2026-01-09T05:00"],
        ],
        dtype="datetime64[us]",
    )
    added = nights.add_many(grid, timedelta(hours=1))
    assert added.shape == (2, 3)
    assert added.tolist() == [
        [
            datetime(2026, 1, 5, 23),
            datetime(2026, 1, 6, 0),
            datetime(2026, 1, 6, 6),
        ],
        [
            datetime(2026, 1, 6, 23),
            datetime(2026, 1, 7, 22, 30),
            datetime(2026, 1, 9, 6),
        ],
    ]
    worked = nights.between_many(grid, added)
    assert worked.shape == (2, 3)
    assert (worked == np.timedelta64(1, "h")).all()


def test_numpy_arguments_broadcast_together(nights: Schedule) -> None:
    start = np.array(["2026-01-05T22:00"], dtype="datetime64[us]")
    ends = np.array(
        ["2026-01-06T00:00", "2026-01-06T02:00", "2026-01-06T04:00"],
        dtype="datetime64[us]",
    )
    worked = nights.between_many(start, ends)
    assert worked.shape == (3,)
    assert worked.tolist() == [timedelta(hours=h) for h in (2, 4, 6)]
    column = np.array([["2026-01-05T22:00"], ["2026-01-06T22:00"]], dtype="M8[us]")
    added = nights.add_many(column, np.array([1, 2, 3], dtype="timedelta64[h]"))
    assert added.shape == (2, 3)
    assert added.tolist() == [
        [datetime(2026, 1, day, 22) + timedelta(hours=h) for h in (1, 2, 3)]
        for day in (5, 6)
    ]


def test_status_and_changes_match_single_calls(nights: Schedule) -> None:
    kolkata = datetime(2026, 1, 6, 3, 30, tzinfo=ZoneInfo("Asia/Kolkata"))
    dts = [utc(5, 20), utc(6, 2), kolkata]
    assert nights.status_many(dts) == [nights.status(t) for t in dts]
    following, preceding = (
        nights.next_change_many(dts),
        nights.previous_change_many(dts),
    )
    assert following == [nights.next_change(t) for t in dts]
    assert preceding == [nights.previous_change(t) for t in dts]
    assert following[2] is not None
    assert following[2].tzinfo is kolkata.tzinfo


def test_numpy_status_and_changes_use_nat_for_no_change(nights: Schedule) -> None:
    grid = np.array([["2026-01-05T20:00"], ["2026-01-06T02:00"]], dtype="datetime64[m]")
    is_open, changes = nights.status_many(grid)
    assert is_open.dtype == np.dtype(bool)
    assert is_open.tolist() == [[False], [True]]
    assert changes.dtype == np.dtype("datetime64[us]")
    assert changes.tolist() == [[datetime(2026, 1, 5, 22)], [datetime(2026, 1, 6, 6)]]
    assert nights.next_change_many(grid).tolist() == changes.tolist()
    assert nights.previous_change_many(grid).tolist() == [
        [datetime(2026, 1, 3, 6)],
        [datetime(2026, 1, 5, 22)],
    ]
    always = Schedule([WorkDay(time(0), time(0), days=range(7))])
    is_open, changes = always.status_many(grid)
    assert is_open.all()
    assert np.isnat(changes).all()
    assert np.isnat(always.previous_change_many(grid)).all()


def test_status_and_change_errors_name_the_failing_item(nights: Schedule) -> None:
    naive = datetime(2026, 1, 5)
    for many in (
        nights.status_many,
        nights.next_change_many,
        nights.previous_change_many,
    ):
        with pytest.raises(ValueError, match=r"item 1: .* is naive"):
            many([utc(5, 9), naive])
        with pytest.raises(OutOfRangeError, match="item 1: "):
            many(np.array(["2026-01-05", "+10000-01-01"], dtype="datetime64[s]"))
        with pytest.raises(ValueError, match=r"item 0: .*NaT"):
            many(np.array(["NaT"], dtype="datetime64[s]"))
    with pytest.raises(OutOfRangeError, match="item 0: result is before 0001"):
        nights.previous_change_many([datetime(1, 1, 1, tzinfo=UTC)])


def test_numpy_digits_below_a_microsecond_are_rejected(nights: Schedule) -> None:
    starts = np.array(
        ["2026-01-05T22:00", "2026-01-05T22:00:00.000000001"], dtype="datetime64[ns]"
    )
    ends = np.array(["2026-01-06T06:00"] * 2, dtype="datetime64[ns]")
    with pytest.raises(ValueError, match=r"item 1: .* has digits below a microsecond"):
        nights.between_many(starts, ends)
    with pytest.raises(ValueError, match=r"item 0: .* has digits below a microsecond"):
        nights.add_many(starts[:1], np.array([1500], dtype="timedelta64[ns]"))


def test_numpy_nanosecond_arrays_of_whole_microseconds_work(nights: Schedule) -> None:
    starts = np.array(["2026-01-05T22:00:00.000001"], dtype="datetime64[ns]")
    ends = np.array(["2026-01-06T06:00"], dtype="datetime64[ns]")
    assert nights.between_many(starts, ends).tolist() == [
        timedelta(hours=8, microseconds=-1)
    ]
    added = nights.add_many(starts, np.array([2000], dtype="timedelta64[ns]"))
    assert added.tolist() == [datetime(2026, 1, 5, 22, 0, 0, 3)]


def test_bad_batches_are_rejected(nights: Schedule) -> None:
    with pytest.raises(ValueError, match="differ in length"):
        nights.between_many([utc(5, 22)], [])
    with pytest.raises(ValueError, match="differ in length: 2 and 1"):
        nights.add_many([utc(5, 22)] * 2, [timedelta(hours=1)])
    with pytest.raises(ValueError, match="differ in length: 1 and 2"):
        nights.sub_many([utc(5, 22)], [timedelta(hours=1)] * 2)
    with pytest.raises(
        ValueError, match=r"shapes \(2,\) and \(3,\) do not broadcast together"
    ):
        nights.add_many(
            np.array(["2026-01-05T22:00"] * 2, dtype="datetime64[us]"),
            np.array([1, 2, 3], dtype="timedelta64[h]"),
        )
    with pytest.raises(ValueError, match="naive"):
        nights.between_many([datetime(2026, 1, 5)], [utc(5, 22)])
    with pytest.raises(ValueError, match="NaT"):
        nights.between_many(
            np.array(["NaT"], dtype="datetime64[us]"),
            np.array(["2026-01-05"], dtype="datetime64[us]"),
        )


def test_numbers_are_not_read_as_instants_or_durations(nights: Schedule) -> None:
    starts = np.array(["2026-01-05T22:00"], dtype="datetime64[us]")
    with pytest.raises(TypeError, match=r"^expected timedelta64 values, got int"):
        nights.add_many(starts, 3600)  # type: ignore[call-overload]
    with pytest.raises(TypeError, match=r"^expected timedelta64 values, got float"):
        nights.sub_many(starts, np.array([1.5]))
    with pytest.raises(TypeError, match=r"^expected datetime64 values, got int"):
        nights.between_many(np.array([0]), starts)
    with pytest.raises(
        TypeError,
        match=r"^deltas must be a timedelta or a sequence of timedeltas, got 3600$",
    ):
        nights.add_many([utc(5, 22)], 3600)  # type: ignore[call-overload]


def test_arrays_take_aware_datetimes_without_a_warning(nights: Schedule) -> None:
    starts = np.array(["2026-01-05T22", "2026-01-05T23"], dtype="datetime64[us]")
    kolkata = datetime(2026, 1, 6, 6, 30, tzinfo=ZoneInfo("Asia/Kolkata"))
    objects = np.array([utc(5, 22), utc(5, 23)], dtype=object)
    with warnings.catch_warnings():
        warnings.simplefilter("error")
        worked = nights.between_many(starts, kolkata)
        assert worked.tolist() == [timedelta(hours=3), timedelta(hours=2)]
        assert nights.between_many(objects, starts).tolist() == [timedelta(0)] * 2
        assert nights.between_many(objects[:0], starts[:0]).shape == (0,)
        mixed = np.array([starts[0], utc(5, 23)], dtype=object)
        assert nights.between_many(mixed, starts).tolist() == [timedelta(0)] * 2


def test_values_without_a_zone_are_rejected_beside_arrays(nights: Schedule) -> None:
    starts = np.array(["2026-01-05T22"], dtype="datetime64[us]")
    for end, error, match in (
        ("2026-01-06T00:00", TypeError, "expected a datetime, got '2026"),
        (datetime(2026, 1, 6), ValueError, "is naive"),
        (date(2026, 1, 6), TypeError, r"expected a datetime, got datetime\.date"),
        (np.str_("2026-01-06"), TypeError, "expected a datetime, got"),
    ):
        for given in (end, np.array([end], dtype=object)):
            with pytest.raises(error, match=rf"^item 0: .*{match}"):
                nights.between_many(starts, given)  # type: ignore[arg-type]
    with pytest.raises(TypeError, match=r"^item 0: expected a datetime, got"):
        nights.next_change_many(np.array(["2026-01-05T22"]))


def test_values_without_a_length_or_of_the_wrong_kind_are_rejected(
    nights: Schedule,
) -> None:
    starts = np.array(["2026-01-05T22", "2026-01-05T23"], dtype="datetime64[us]")
    hours = np.array([1, 2], dtype="timedelta64[h]")
    for unit in ("M", "Y"):
        months = np.array([1], dtype=f"timedelta64[{unit}]")
        with pytest.raises(
            TypeError, match=rf"smaller unit, got timedelta64\[{unit}\]"
        ):
            nights.add_many(starts, months)
    unitless = np.array([1, 2]).view("timedelta64")
    with pytest.raises(TypeError, match=r"smaller unit, got timedelta64$"):
        nights.add_many(starts, unitless)
    with pytest.raises(
        TypeError, match=r"^expected datetime64 values, got timedelta64"
    ):
        nights.between_many(starts, hours)
    with pytest.raises(
        TypeError, match=r"^expected timedelta64 values, got datetime64"
    ):
        nights.add_many(starts, starts)
    for number in (5, "5"):
        amounts = np.array([timedelta(0), number], dtype=object)
        with pytest.raises(TypeError, match=r"^item 1: expected a timedelta, got"):
            nights.add_many(starts, amounts)
    with pytest.raises(TypeError, match=r"^item 1: expected a datetime, got 5"):
        nights.between_many(np.array([starts[0], 5], dtype=object), starts)
    fine = np.datetime64("2026-01-05T22:00:00.000000001")
    with pytest.raises(ValueError, match=r"^item 1: np\.datetime64.* below a micro"):
        nights.between_many(starts, np.array([starts[0], fine], dtype=object))


def test_masked_values_are_rejected(nights: Schedule, office: Schedule) -> None:
    starts = np.array(["2026-01-05", "2026-01-06"], dtype="datetime64[us]")
    days = starts.astype("datetime64[D]")
    counts = np.ma.array([1, 2], mask=[False, True])
    with pytest.raises(ValueError, match="must not contain masked values"):
        nights.between_many(starts, np.ma.array(starts, mask=[False, True]))
    with pytest.raises(ValueError, match="must not contain masked values"):
        office.business_days_many(days, np.ma.array(days, mask=[False, True]))
    with pytest.raises(ValueError, match="must not contain masked values"):
        office.add_business_days_many(days, counts)


def test_values_past_64_bit_microseconds_name_the_item(nights: Schedule) -> None:
    # NumPy before 2.5 wraps such values around, and later releases raise.
    starts = np.array(["2026-01-05", "2026-01-06"], dtype="datetime64[us]")
    with pytest.raises(OutOfRangeError, match=r"^item 1: .* does not fit"):
        nights.next_change_many(np.array([0, 2**62], dtype="datetime64[s]"))
    with pytest.raises(OutOfRangeError, match=r"^item 0: .* does not fit"):
        nights.add_many(starts, np.array([2**62], dtype="timedelta64[h]"))


def test_the_memory_layout_of_an_array_does_not_matter(nights: Schedule) -> None:
    starts = np.array(["2026-01-05T22", "2026-01-05T23"], dtype="datetime64[us]")
    expected = nights.next_change_many(starts).tolist()
    readonly = starts.copy()
    readonly.flags.writeable = False
    for same in (readonly, np.repeat(starts, 2)[::2], starts.astype(">M8[us]")):
        assert nights.next_change_many(same).tolist() == expected
    assert nights.add_many(readonly, timedelta(0)).flags.writeable


def test_conversion_errors_name_the_failing_item(nights: Schedule) -> None:
    with pytest.raises(ValueError, match=r"item 1: .* is naive"):
        nights.between_many([utc(5, 22), datetime(2026, 1, 5)], [utc(5, 22)] * 2)
    with pytest.raises(TypeError, match="item 1: expected a datetime"):
        nights.add_many([utc(5, 22), 3], timedelta(hours=1))  # type: ignore[list-item]
    with pytest.raises(TypeError, match="item 1: "):
        nights.sub_many([utc(5, 22)] * 2, [timedelta(hours=1), 3])  # type: ignore[list-item]
    early = datetime(1, 1, 1, 1, tzinfo=UTC)
    with pytest.raises(OutOfRangeError, match="item 1: "):
        nights.sub_many([utc(5, 22), early], timedelta(hours=8))
    starts = np.array(
        ["2026-01-05", "2026-01-06", "NaT", "NaT"], dtype="datetime64[us]"
    )
    with pytest.raises(ValueError, match="item 2: batch inputs must not contain NaT"):
        nights.between_many(starts, np.array(["2026-01-05"], dtype="datetime64[us]"))


def test_errors_name_the_failing_item(nights: Schedule) -> None:
    near_end = datetime(9999, 12, 30, 21, tzinfo=UTC)
    with pytest.raises(OutOfRangeError, match="item 1"):
        nights.add_many([utc(5, 22), near_end], timedelta(hours=8))


def test_amounts_past_the_engine_range_name_the_item(nights: Schedule) -> None:
    huge = timedelta(days=999_999_999)
    with pytest.raises(OutOfRangeError, match=r"item 0: amount .* is outside"):
        nights.add_many([utc(5, 22)], huge)
    with pytest.raises(OutOfRangeError, match=r"item 1: amount .* is outside"):
        nights.sub_many([utc(5, 22), utc(5, 22)], [timedelta(hours=1), huge])


@pytest.fixture
def office() -> Schedule:
    return Schedule([WorkDay(time(9), time(17)), Holidays([date(2026, 1, 7)])])


def jan(day: int) -> date:
    return date(2026, 1, day)


def test_business_day_lists_match_single_calls(office: Schedule) -> None:
    days = [jan(5), jan(7), jan(10), jan(31)]
    ends = [jan(12), jan(5), jan(12), jan(1)]
    counts = [1, -1, 0, 5]
    assert office.is_business_day_many(days) == [
        office.is_business_day(d) for d in days
    ]
    assert office.business_days_many(days, ends) == [
        office.business_days(a, b) for a, b in zip(days, ends, strict=True)
    ]
    assert office.add_business_days_many(days, counts) == [
        office.add_business_days(d, n) for d, n in zip(days, counts, strict=True)
    ]
    assert office.add_business_days_many(days, 0, roll="modified_following") == [
        office.add_business_days(d, 0, roll="modified_following") for d in days
    ]


def test_business_day_arrays_keep_shape_and_dtype(office: Schedule) -> None:
    days = np.array(
        [["2026-01-05", "2026-01-07"], ["2026-01-10", "2026-01-31"]],
        dtype="datetime64[D]",
    )
    business = office.is_business_day_many(days)
    assert business.dtype == np.bool_
    assert business.tolist() == [[True, False], [False, False]]
    counts = office.business_days_many(days, date(2026, 2, 2))
    assert counts.dtype == np.int64
    assert counts.tolist() == [[19, 17], [15, 0]]
    added = office.add_business_days_many(days, np.array([1, -1]))
    assert added.dtype == np.dtype("datetime64[D]")
    assert added.tolist() == [[jan(6), jan(6)], [jan(12), jan(30)]]


def test_business_day_counts_broadcast(office: Schedule) -> None:
    friday = np.array(["2026-01-09"], dtype="datetime64[D]")
    assert office.add_business_days_many(friday, [1, 2, 3]).tolist() == [
        jan(12),
        jan(13),
        jan(14),
    ]
    assert office.add_business_days_many(friday, 1).tolist() == [jan(12)]
    assert office.add_business_days_many([jan(9), jan(10)], 1) == [jan(12), jan(12)]
    starts = np.array(["2026-01-05"], dtype="datetime64[D]")
    ends = np.array(["2026-01-06", "2026-01-07", "2026-01-09"], dtype="datetime64[D]")
    assert office.business_days_many(starts, ends).tolist() == [
        office.business_days(jan(5), end) for end in ends.tolist()
    ]


def test_bad_business_day_batches_are_rejected(office: Schedule) -> None:
    with pytest.raises(ValueError, match="differ in length: 2 and 1"):
        office.business_days_many([jan(5), jan(6)], [jan(9)])
    with pytest.raises(ValueError, match="differ in length: 1 and 2"):
        office.add_business_days_many([jan(5)], [1, 2])
    with pytest.raises(
        ValueError, match=r"shapes \(2,\) and \(3,\) do not broadcast together"
    ):
        office.add_business_days_many(
            np.array(["2026-01-05"] * 2, dtype="datetime64[D]"), [1, 2, 3]
        )
    with pytest.raises(ValueError, match="item 1: batch inputs must not contain NaT"):
        office.is_business_day_many(np.array(["2026-01-05", "NaT"], dtype="M8[D]"))
    with pytest.raises(ValueError, match="roll must be 'following', 'preceding'"):
        office.add_business_days_many([jan(5)], 0, roll="next")  # type: ignore[call-overload]


def test_business_day_arrays_must_hold_whole_dates(office: Schedule) -> None:
    with pytest.raises(
        TypeError, match=r"expected datetime64\[D\] values, got datetime64\[us\]"
    ):
        office.is_business_day_many(np.array(["2026-01-05"], dtype="datetime64[us]"))
    with pytest.raises(TypeError, match=r"expected datetime64\[D\] values, got int64"):
        office.business_days_many(np.array([0]), date(2026, 1, 5))
    with pytest.raises(TypeError, match=r"expected datetime64\[D\] values, got <U10"):
        office.is_business_day_many(np.array(["2026-01-05"]))
    mixed = np.array(
        [date(2026, 1, 5), np.datetime64("2026-01-05T12:00")], dtype=object
    )
    with pytest.raises(TypeError, match=r"expected datetime.date objects, got"):
        office.is_business_day_many(mixed)
    days = np.array(["2026-01-05"], dtype="datetime64[D]")
    with pytest.raises(TypeError, match="got a datetime, whose date depends"):
        office.business_days_many(days, datetime(2026, 1, 9, tzinfo=UTC))
    with pytest.raises(TypeError, match="expected integers, got float64"):
        office.add_business_days_many(days, np.array([1.0]))
    with pytest.raises(TypeError, match="uint64"):
        office.add_business_days_many(days, np.array([1], dtype=np.uint64))


def test_business_day_errors_name_the_failing_item(office: Schedule) -> None:
    with pytest.raises(TypeError, match=r"item 1: expected a datetime\.date, got"):
        office.is_business_day_many([jan(5), utc(5, 9)])
    with pytest.raises(TypeError, match="item 1: n must be an integer"):
        office.add_business_days_many([jan(5), jan(6)], [1, 1.5])  # type: ignore[list-item]
    with pytest.raises(OutOfRangeError, match=r"item 1: n=\d+ is outside"):
        office.add_business_days_many([jan(5), jan(6)], [1, 2**63])
    last = date(9999, 12, 31)
    with pytest.raises(OutOfRangeError, match="item 1: date is outside the supported"):
        office.add_business_days_many([jan(5), last], 1)
    with pytest.raises(
        OutOfRangeError, match=r"item 1: result is outside datetime\.date"
    ):
        office.add_business_days_many([jan(5), date(1, 1, 1)], -1)
    far = np.array(["2026-01-05", "20000-01-01"], dtype="datetime64[D]")
    with pytest.raises(OutOfRangeError, match="item 1: date is outside the supported"):
        office.is_business_day_many(far)


def test_numpy_scalars_are_not_arrays(office: Schedule) -> None:
    with pytest.raises(TypeError, match="not iterable"):
        office.is_business_day_many(np.datetime64("2026-01-05"))  # type: ignore[call-overload]


def test_lists_and_tuples_give_no_deprecation_warning(nights: Schedule) -> None:
    starts, ends = [utc(5, 22)], [utc(6, 0)]
    day = date(2026, 1, 5)
    with warnings.catch_warnings():
        warnings.simplefilter("error")
        for kind in (list, tuple):
            nights.between_many(kind(starts), kind(ends))
            nights.add_many(kind(starts), kind([timedelta(hours=1)]))
            nights.status_many(kind(starts))
            nights.next_change_many(kind(starts))
            nights.previous_change_many(kind(starts))
            nights.is_business_day_many(kind([day]))
            nights.business_days_many(kind([day]), kind([day]))
            nights.add_business_days_many(kind([day]), 1)


def test_missing_values_beside_an_array_are_nat(nights: Schedule) -> None:
    starts = np.array(["2026-01-05T22", "2026-01-05T23"], dtype="datetime64[us]")
    for missing in (None, float("nan"), np.datetime64("NaT", "us")):
        ends = np.array([utc(6, 0), missing], dtype=object)
        with pytest.raises(
            ValueError, match=r"^item 1: batch inputs must not contain NaT$"
        ):
            nights.between_many(starts, ends)
    amounts = np.array([timedelta(hours=1), None], dtype=object)
    with pytest.raises(
        ValueError, match=r"^item 1: batch inputs must not contain NaT$"
    ):
        nights.add_many(starts, amounts)


def test_objects_broadcast_and_errors_name_the_item_of_the_result(
    nights: Schedule,
) -> None:
    starts = np.array([["2026-01-05T22"], ["2026-01-05T23"]], dtype="datetime64[us]")
    ends = np.array([utc(6, 0), utc(6, 1)], dtype=object)
    hours = [[2, 3], [1, 2]]
    assert nights.between_many(starts, ends).tolist() == [
        [timedelta(hours=n) for n in row] for row in hours
    ]
    grid = np.array([[utc(6, 0), utc(6, 1)], [utc(6, 1), utc(6, 2)]], dtype=object)
    assert nights.between_many(starts, grid).tolist() == [
        [timedelta(hours=n) for n in row] for row in [[2, 3], [2, 3]]
    ]
    column = np.array([[utc(6, 0)], [5]], dtype=object)
    wide = np.array(["2026-01-05T22", "2026-01-05T23"], dtype="datetime64[us]")
    with pytest.raises(TypeError, match=r"^item 2: expected a datetime, got 5"):
        nights.between_many(wide, column)
