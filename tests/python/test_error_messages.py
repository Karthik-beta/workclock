# SPDX-FileCopyrightText: 2026 Karthik P
# SPDX-License-Identifier: MIT

"""The full text of each error message, which names what went wrong and how
to fix it. Other tests check the error types and the start of a message."""

from __future__ import annotations

import datetime
from collections.abc import Callable

import holidays
import numpy as np
import pytest
from workclock import (
    Break,
    Holidays,
    NoWorkingTimeError,
    OutOfRangeError,
    Schedule,
    WorkDay,
    compat,
)

UTC = datetime.UTC
MONDAY = datetime.datetime(2026, 1, 5, tzinfo=UTC)
OFFICE = Schedule([WorkDay(datetime.time(9), datetime.time(17))])
ALWAYS = Schedule([WorkDay(datetime.time(0), datetime.time(0), days=range(7))])
# Brazil dropped summer time in 2019; since then the break covers the shift.
STOPPED = Schedule(
    [
        WorkDay(datetime.time(9), datetime.time(10), time_zone="Etc/GMT+3"),
        Break(datetime.time(9), datetime.time(10), time_zone="America/Sao_Paulo"),
    ]
)
AMOUNT_RANGE = "-9223372036854775808 to 9223372036854775807 microseconds"


class Custom(compat.Rule):
    pass


def office_rule() -> compat.WorkDayRule:
    return compat.WorkDayRule(datetime.time(9), datetime.time(17))


CASES: list[tuple[str, Callable[[], object], type[Exception], str]] = [
    (
        "result before year 1",
        lambda: ALWAYS.sub(datetime.datetime(1, 1, 1, 1, tzinfo=UTC), hours=2),
        OutOfRangeError,
        "result is before 0001-01-01T00:00:00+00:00, outside datetime's range "
        "of years 1 to 9999",
    ),
    (
        "days as a string",
        lambda: WorkDay(datetime.time(9), datetime.time(17), days="12345"),  # type: ignore[arg-type]
        ValueError,
        "days must be a list of integers from 0 (Monday) to 6, not the string '12345'",
    ),
    (
        "day out of range",
        lambda: WorkDay(datetime.time(9), datetime.time(17), days=[7]),
        ValueError,
        "days must be integers from 0 (Monday) to 6, got 7",
    ),
    (
        "python-holidays without years",
        lambda: Holidays(holidays.country_holidays("US")),
        ValueError,
        "the python-holidays object holds no years, so it lists no dates; "
        "create it with years=..., such as years=range(2026, 2031)",
    ),
    (
        "holiday as a datetime",
        lambda: Holidays([datetime.datetime(2026, 1, 1)]),
        TypeError,
        "holidays must be datetime.date objects, got "
        "datetime.datetime(2026, 1, 1, 0, 0)",
    ),
    (
        "ends as one date",
        lambda: OFFICE.business_days_many(
            [datetime.date(2026, 1, 5)],
            datetime.date(2026, 1, 9),  # type: ignore[call-overload]
        ),
        TypeError,
        "ends must be a sequence of dates when starts is not a NumPy array, got "
        "datetime.date(2026, 1, 9)",
    ),
    (
        "no business day in an array",
        lambda: STOPPED.add_business_days_many(
            np.array(["2021-01-01"], dtype="datetime64[D]"), 1
        ),
        NoWorkingTimeError,
        "item 0: no business day within 366 days, plus seven days per holiday "
        "date and per special date, of 2021-01-01",
    ),
    (
        "amount too large",
        lambda: OFFICE.add(MONDAY, datetime.timedelta(days=999_999_999), hours=1e10),
        OutOfRangeError,
        f"amount datetime.timedelta(days=999999999) + hours=10000000000.0 is "
        f"outside the supported range {AMOUNT_RANGE}",
    ),
    (
        "delta not a timedelta",
        lambda: OFFICE.add(MONDAY, "1h"),  # type: ignore[arg-type]
        TypeError,
        "delta must be a timedelta, got '1h'; pass a number of hours, minutes or "
        "seconds as hours=, minutes= or seconds=",
    ),
    (
        "hours not a number",
        lambda: OFFICE.add(MONDAY, hours="x"),  # type: ignore[arg-type]
        TypeError,
        "unsupported type for timedelta hours component: str",
    ),
    (
        "datetime in a date array",
        lambda: OFFICE.is_business_day_many(
            np.array([datetime.datetime(2026, 1, 5)], dtype=object)
        ),
        TypeError,
        "expected dates, got a datetime, whose date depends on a time zone",
    ),
    (
        "nanoseconds in an array",
        lambda: OFFICE.add_many(
            np.array(["2026-01-05T10:00:00.000000001"], dtype="datetime64[ns]"),
            np.array([1], dtype="timedelta64[h]"),
        ),
        ValueError,
        "item 0: np.datetime64('2026-01-05T10:00:00.000000001') has digits below "
        "a microsecond",
    ),
    (
        "zone without a name",
        lambda: Schedule(
            [
                WorkDay(
                    datetime.time(9),
                    datetime.time(17),
                    time_zone=datetime.timezone(datetime.timedelta(hours=1)),
                )
            ]
        ),
        TypeError,
        "datetime.timezone(datetime.timedelta(seconds=3600)) has no IANA name; "
        "pass a name such as 'Europe/London', a zoneinfo.ZoneInfo or a pytz zone",
    ),
    (
        "compat: custom rule",
        lambda: Custom().difference(MONDAY, MONDAY),
        TypeError,
        "Custom is not supported by workclock.compat, which runs WorkDayRule, "
        "LunchTimeRule, HolidayRule and Rules on its engine",
    ),
    (
        "compat: holidays as working time",
        lambda: compat.Rules(
            [compat.HolidayRule([datetime.date(2026, 1, 1)], time_off=False)]
        ).difference(MONDAY, MONDAY),
        TypeError,
        "HolidayRule cannot be used as working time in Rules under "
        "workclock.compat; see MIGRATING.md",
    ),
    (
        "compat: Rules as time off",
        lambda: compat.Rules(
            [office_rule(), compat.Rules([], time_off=True)]
        ).difference(MONDAY, MONDAY),
        TypeError,
        "Rules cannot be used as time off in Rules under workclock.compat; "
        "see MIGRATING.md",
    ),
    (
        "compat: no holiday after",
        lambda: compat.HolidayRule([datetime.date(2026, 1, 1)]).next(MONDAY),
        NoWorkingTimeError,
        "no holiday after 2026-01-05 00:00:00+00:00",
    ),
    (
        "compat: no holiday before",
        lambda: compat.HolidayRule([datetime.date(2027, 1, 1)]).previous(MONDAY),
        NoWorkingTimeError,
        "no holiday before 2026-01-05 00:00:00+00:00",
    ),
]


@pytest.mark.parametrize(
    ("call", "error", "message"),
    [case[1:] for case in CASES],
    ids=[case[0] for case in CASES],
)
def test_error_message(
    call: Callable[[], object], error: type[Exception], message: str
) -> None:
    with pytest.raises(error) as raised:
        call()
    assert str(raised.value) == message
