# SPDX-FileCopyrightText: 2026 Karthik P
# SPDX-License-Identifier: MIT

"""The business-duration 0.68 function on the workclock engine."""

from __future__ import annotations

import sys
from collections import defaultdict
from collections.abc import Collection, Iterable
from datetime import UTC, date, datetime, time, timedelta
from math import isnan, nan
from typing import TYPE_CHECKING, Any, overload

from workclock import Holidays, Schedule, WorkDay
from workclock._zones import zone_name
from workclock.compat import _holiday_dates, localize_unlocalized_dt

if TYPE_CHECKING:
    from pandas import Series

__all__ = ["businessDuration"]

_Scalar = date | float | None
_WEEKEND = (5, 6)
_SECONDS = {"day": 86400, "hour": 3600, "min": 60, "sec": 1}
_MIDNIGHT = time()
_LAST_SECOND = time(23, 59, 59)


@overload
def businessDuration(
    startdate: _Scalar,
    enddate: _Scalar,
    starttime: time | None = None,
    endtime: time | None = None,
    weekendlist: Collection[int] | None = _WEEKEND,
    holidaylist: Iterable[date] | None = None,
    unit: str = "min",
) -> float: ...


@overload
def businessDuration(
    startdate: Series[Any],
    enddate: Series[Any],
    starttime: time | None = None,
    endtime: time | None = None,
    weekendlist: Collection[int] | None = _WEEKEND,
    holidaylist: Iterable[date] | None = None,
    unit: str = "min",
) -> Series[float]: ...


def businessDuration(  # noqa: N802 - upstream public name
    startdate: _Scalar | Series[Any],
    enddate: _Scalar | Series[Any],
    starttime: time | None = None,
    endtime: time | None = None,
    weekendlist: Collection[int] | None = _WEEKEND,
    holidaylist: Iterable[date] | None = None,
    unit: str = "min",
) -> float | Series[float]:
    """Return elapsed working time in days, hours, minutes or seconds.

    Use two scalars or two pandas Series with the same index. Missing or
    reversed ranges produce NaN. A date-valued end includes that entire day.
    Naive datetimes use UTC. The start's time zone defines the daily window.
    See the migration guide for differences from business-duration 0.68.
    """
    seconds = _SECONDS.get(unit)
    if (starttime is None) != (endtime is None):
        seconds = None
    if starttime is None and endtime is None:
        starttime, endtime = _MIDNIGHT, _LAST_SECOND
    days = [day for day in range(7) if weekendlist is None or day not in weekendlist]

    # Every Series or Timestamp already has pandas loaded. Scalar calls with
    # standard-library dates can run without importing pandas or NumPy.
    if "pandas" in sys.modules:
        import pandas as pd

        if isinstance(startdate, pd.Series) and isinstance(enddate, pd.Series):
            return _between_series(
                startdate, enddate, starttime, endtime, days, holidaylist, seconds
            )
        if isinstance(startdate, pd.Series) or isinstance(enddate, pd.Series):
            raise TypeError("pass two scalars or two pandas Series")
        if any(value is pd.NaT or value is pd.NA for value in (startdate, enddate)):
            return nan

    if seconds is None or (pair := _interval(startdate, enddate)) is None:
        return nan
    if not days or starttime == endtime:
        return 0.0
    start, end = pair
    schedule = _schedule(
        starttime,
        endtime,
        days,
        holidaylist,
        zone_name(start.tzinfo or UTC),
        (start,),
        (end,),
    )
    return schedule.between(start, end).total_seconds() / seconds


def _between_series(
    starts: Series[Any],
    ends: Series[Any],
    opens: time | None,
    closes: time | None,
    days: list[int],
    holidays: Iterable[date] | None,
    seconds: int | None,
) -> Series[float]:
    import pandas as pd

    if not starts.index.equals(ends.index):
        raise ValueError("startdate and enddate Series must have the same index")
    result = [nan] * len(starts)
    if seconds is None:
        return pd.Series(result, index=starts.index, dtype=float)
    groups: dict[str, list[tuple[int, datetime, datetime]]] = defaultdict(list)
    present = (starts.notna() & ends.notna()).to_numpy()
    for i, (a, b, valid) in enumerate(zip(starts, ends, present, strict=True)):
        if valid and (pair := _interval(a, b)) is not None:
            if not days or opens == closes:
                result[i] = 0.0
                continue
            start, end = pair
            groups[zone_name(start.tzinfo or UTC)].append((i, start, end))
    if holidays is not None and not isinstance(holidays, Collection):
        holidays = tuple(holidays)
    for zone, rows in groups.items():
        indices, first, last = zip(*rows, strict=True)
        schedule = _schedule(opens, closes, days, holidays, zone, first, last)
        for i, span in zip(indices, schedule.between_many(first, last), strict=True):
            result[i] = span.total_seconds() / seconds
    return pd.Series(result, index=starts.index, dtype=float)


def _interval(start: object, end: object) -> tuple[datetime, datetime] | None:
    if any(
        value is None or (isinstance(value, float) and isnan(value))
        for value in (start, end)
    ):
        return None
    if not isinstance(start, date) or not isinstance(end, date):
        raise TypeError("startdate and enddate must be dates or datetimes")
    if getattr(start, "nanosecond", 0) or getattr(end, "nanosecond", 0):
        raise ValueError("businessDuration does not support digits below a microsecond")
    a = start if isinstance(start, datetime) else datetime.combine(start, _MIDNIGHT)
    a = localize_unlocalized_dt(a)
    if isinstance(end, datetime):
        b = localize_unlocalized_dt(end)
        return None if a.astimezone(UTC) > b.astimezone(UTC) else (a, b)
    if a.astimezone(UTC).date() > end:
        return None
    return a, datetime.combine(end + timedelta(days=1), _MIDNIGHT, UTC)


def _schedule(
    opens: time | None,
    closes: time | None,
    days: list[int],
    holidays: Iterable[date] | None,
    zone: str,
    starts: tuple[datetime, ...],
    ends: tuple[datetime, ...],
) -> Schedule:
    # The original uses 23:59:59 to indicate that the last second is worked.
    workday = WorkDay(
        opens or _MIDNIGHT,
        _MIDNIGHT if closes == _LAST_SECOND else closes or _MIDNIGHT,
        days,
    )
    if holidays is None:
        return Schedule([workday], time_zone=zone)
    first = min(start.year for start in starts)
    last = max(
        end.astimezone(start.tzinfo).year
        for start, end in zip(starts, ends, strict=True)
    )
    dates = _holiday_dates(holidays, range(first, last + 1))
    return Schedule([workday, Holidays(dates)], time_zone=zone)
