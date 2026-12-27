# SPDX-FileCopyrightText: 2026 Karthik P
# SPDX-License-Identifier: MIT

"""Typed API: rules and schedules over timezone-aware datetimes."""

from __future__ import annotations

import math
import operator
import re
from collections.abc import Callable, Iterable, Iterator, Sequence
from contextlib import contextmanager
from dataclasses import dataclass, field
from datetime import UTC, date, datetime, time, timedelta, timezone, tzinfo
from typing import (
    TYPE_CHECKING,
    Any,
    Literal,
    SupportsIndex,
    TypeVar,
    cast,
    overload,
)

from workclock import _arrays, _series, _workclock
from workclock._errors import (
    NoWorkingTimeError,
    OutOfRangeError,
    UnknownZoneError,
    WorkclockError,
)
from workclock._zones import zone_name

if TYPE_CHECKING:
    import numpy as np
    from numpy.typing import NDArray
    from pandas import Series

_T = TypeVar("_T")
_TimeTuple = tuple[int, int, int, int]
_DateTuple = tuple[int, int, int]
_HoursSpec = tuple[_TimeTuple, _TimeTuple, list[int], str | None]
_SpecialDaySpec = tuple[_TimeTuple, _TimeTuple, list[_DateTuple], str | None]

_EPOCH = datetime(1970, 1, 1, tzinfo=UTC)
_MICROSECOND = timedelta(microseconds=1)
# The engine's instants are jiff timestamps, in microseconds since the epoch.
_FIRST_INSTANT = -377_705_023_201_000_000
_LAST_INSTANT = 253_402_207_200_000_000
_INSTANT_RANGE = "-009999-01-02T01:59:59Z to 9999-12-30T22:00:00Z"
# The engine takes amounts as signed 64-bit microseconds.
_MIN_AMOUNT = -(2**63)
_MAX_AMOUNT = 2**63 - 1
_AMOUNT_RANGE = f"{_MIN_AMOUNT} to {_MAX_AMOUNT} microseconds"
_FINER = (
    "{!r} has digits below a microsecond, which are dropped; this is deprecated "
    "and will raise ValueError in workclock 1.0, so round it first"
)
_ERRORS: dict[str, type[WorkclockError]] = {
    "no_working_time": NoWorkingTimeError,
    "out_of_range": OutOfRangeError,
    "unknown_zone": UnknownZoneError,
}


_Operator = Literal["&", "|", "-"]

_EPOCH_DAY = date(1970, 1, 1).toordinal()

Roll = Literal["following", "preceding", "modified_following", "modified_preceding"]
"""How `Schedule.add_business_days` moves a date that is not a business day.

``"following"`` takes the next business day and ``"preceding"`` the previous
one. The modified rolls do the same unless that lands in another month, and
then roll the other way.
"""

_EMPTY_SCHEDULE = (
    "schedule has no working time: its working hours minus its breaks are empty"
)
# The extension puts this before the error of a batch item.
_ITEM = re.compile(r"item (\d+): ")


@contextmanager
def _engine_errors(
    start: Callable[[], object] | None = None, sought: str = "working time"
) -> Iterator[None]:
    """Raise engine errors as workclock exceptions.

    The engine reports an empty schedule and a failed search with the same
    error. Searches pass ``start``, which returns the input they began from,
    and what they look for as ``sought``.
    """
    try:
        yield
    except _workclock.EngineError as error:
        kind, message = error.args
        if kind == "no_working_time":
            message = (
                _EMPTY_SCHEDULE if start is None else _search_failed(sought, start())
            )
        raise _ERRORS.get(kind, WorkclockError)(message) from None


@contextmanager
def _batch_errors(
    start: Callable[[int], object], sought: str = "working time"
) -> Iterator[None]:
    """Raise engine errors as `_engine_errors` does, for a batch of searches.

    ``start(i)`` returns the input that item ``i`` began from.
    """
    try:
        yield
    except _workclock.EngineError as error:
        kind, message = error.args
        item = _ITEM.match(message)
        if kind == "no_working_time" and item:
            i = int(item[1])
            message = f"item {i}: {_search_failed(sought, start(i))}"
        raise _ERRORS.get(kind, WorkclockError)(message) from None


def _search_failed(sought: str, start: object) -> str:
    return (
        f"no {sought} within 366 days, plus seven days per holiday date and "
        f"per special date, of {start}"
    )


def _optional_zone(zone: str | tzinfo | None) -> str | None:
    return None if zone is None else zone_name(zone)


def _time_tuple(value: time) -> _TimeTuple:
    if not isinstance(value, time):
        raise TypeError(f"expected a datetime.time, got {value!r}")
    if value.tzinfo is not None:
        raise ValueError(f"{value!r} has a tzinfo; set the rule's time_zone instead")
    return (value.hour, value.minute, value.second, value.microsecond)


def _date_set(dates: Iterable[date], items: str) -> frozenset[date]:
    """Read ``dates`` once, rejecting a string and anything but dates."""
    if isinstance(dates, str):
        raise TypeError(
            f"dates must be a list of datetime.date objects, not the string {dates!r}"
        )
    result = frozenset(dates)
    for value in result:
        if isinstance(value, datetime) or not isinstance(value, date):
            raise TypeError(f"{items} must be datetime.date objects, got {value!r}")
    return result


def _date_tuples(dates: frozenset[date]) -> list[_DateTuple]:
    return [(d.year, d.month, d.day) for d in sorted(dates)]


def _micros(value: datetime) -> int:
    if not isinstance(value, datetime):
        raise TypeError(f"expected a datetime, got {value!r}")
    if value.utcoffset() is None:
        raise ValueError(
            f"{value!r} is naive; workclock needs timezone-aware datetimes"
        )
    delta = value - _EPOCH
    if type(delta) is timedelta:
        micros = delta // _MICROSECOND
    else:
        # The operator of a subclass may differ: pendulum's fails on a plain
        # timedelta. This call is slower, so other datetimes avoid it.
        micros = timedelta.__floordiv__(delta, _MICROSECOND)
        if getattr(value, "nanosecond", 0):
            _arrays.warn_deprecated(_FINER.format(value))
    if not _FIRST_INSTANT <= micros <= _LAST_INSTANT:
        raise OutOfRangeError(
            f"{value.isoformat()} is outside the supported range {_INSTANT_RANGE}"
        )
    return micros


def _days(value: date) -> int:
    """Return ``value`` as days since 1970-01-01."""
    if isinstance(value, datetime):
        raise TypeError(
            f"expected a datetime.date, got {value!r}, whose date depends on a "
            "time zone; pass its date() in the zone you mean"
        )
    if not isinstance(value, date):
        raise TypeError(f"expected a datetime.date, got {value!r}")
    return value.toordinal() - _EPOCH_DAY


def _date(days: int) -> date:
    try:
        return date.fromordinal(days + _EPOCH_DAY)
    except (ValueError, OverflowError):
        raise OutOfRangeError(
            "result is outside datetime.date's range of years 1 to 9999"
        ) from None


def _count(n: int) -> int:
    """Return ``n`` if it is an integer that fits in 64 bits."""
    if isinstance(n, bool):
        raise TypeError(f"n must be an integer, got {n!r}")
    try:
        n = operator.index(n)
    except TypeError:
        raise TypeError(f"n must be an integer, got {n!r}") from None
    if not _MIN_AMOUNT <= n <= _MAX_AMOUNT:
        raise OutOfRangeError(
            f"n={n} is outside the supported range {_MIN_AMOUNT} to {_MAX_AMOUNT}"
        )
    return n


def _cutoff(value: time) -> _TimeTuple:
    if isinstance(value, time) and value.tzinfo is not None:
        raise ValueError(
            f"cutoff {value!r} has a tzinfo; it is read in the schedule's time_zone"
        )
    return _time_tuple(value)


def _delta_micros(value: timedelta) -> int:
    if type(value) is not timedelta and getattr(value, "nanoseconds", False):
        _arrays.warn_deprecated(_FINER.format(value))
    # Not `//`, for the reason in `_micros`.
    micros = timedelta.__floordiv__(value, _MICROSECOND)
    if not _MIN_AMOUNT <= micros <= _MAX_AMOUNT:
        raise OutOfRangeError(
            f"amount {value!r} is outside the supported range {_AMOUNT_RANGE}"
        )
    return micros


def _instant(value: object) -> np.datetime64:
    """Return an aware datetime as a UTC ``datetime64``."""
    import numpy as np

    if isinstance(value, datetime) and getattr(value, "nanosecond", False):
        raise ValueError(f"{value!r} has digits below a microsecond")
    micros = _micros(value)  # type: ignore[arg-type]
    return np.datetime64(micros, "us")


def _duration(value: object) -> np.timedelta64:
    """Return a timedelta as a ``timedelta64``."""
    import numpy as np

    if isinstance(value, np.timedelta64):
        return value
    if not isinstance(value, timedelta):
        raise TypeError(f"expected a timedelta, got {value!r}")
    if getattr(value, "nanoseconds", 0):
        raise ValueError(f"{value!r} has digits below a microsecond")
    return np.timedelta64(_delta_micros(value), "us")


def _array_item(value: object, unit: Literal["datetime64", "timedelta64"]) -> object:
    """Return an object from an array, or passed with one, as a ``unit`` value."""
    import numpy as np

    scalar: Any = getattr(np, unit)
    if value is None or value != value:
        return scalar("NaT", "us")
    if isinstance(value, np.generic):
        try:
            return scalar(_arrays.to_micros(value, unit, (), list)[0], "us")
        except (TypeError, ValueError, OutOfRangeError) as error:
            # The caller names the item of the whole array.
            raise type(error)(_ITEM.sub("", str(error), count=1)) from None
    if unit == "timedelta64":
        return _duration(value)
    if isinstance(value, str | date) and getattr(value, "tzinfo", None) is None:
        _arrays.warn_deprecated(
            f"reading {value!r} as UTC with a NumPy array is deprecated and will "
            "raise an error in workclock 1.0; pass datetime64 values or aware "
            "datetimes"
        )
        if isinstance(value, str):
            return _array_item(np.datetime64(value), unit)
        if not isinstance(value, datetime):
            value = datetime.combine(value, time())
        value = value.replace(tzinfo=UTC)
    return _instant(value)


def _instants(values: Iterable[object]) -> list[np.datetime64]:
    return _each(_instant, values)


def _durations(values: Iterable[object]) -> list[np.timedelta64]:
    return _each(_duration, values)


def _array_micros(
    values: object, unit: Literal["datetime64", "timedelta64"], shape: tuple[int, ...]
) -> list[int]:
    return _arrays.to_micros(
        values, unit, shape, lambda items: _each(lambda v: _array_item(v, unit), items)
    )


def _each(convert: Callable[..., _T], *columns: Iterable[Any]) -> list[_T]:
    """Apply ``convert`` to each row of ``columns``, naming the row that fails."""
    results: list[_T] = []
    try:
        for row in zip(*columns, strict=True):
            results.append(convert(*row))
    except (TypeError, ValueError, OutOfRangeError) as error:
        raise type(error)(f"item {len(results)}: {error}") from None
    return results


def _datetime(micros: int, tz: tzinfo | None) -> datetime:
    try:
        utc = _EPOCH + timedelta(microseconds=micros)
    except OverflowError:
        raise OutOfRangeError(
            "result is before 0001-01-01T00:00:00+00:00, outside datetime's "
            "range of years 1 to 9999"
        ) from None
    try:
        return utc.astimezone(tz)
    except OverflowError:
        raise OutOfRangeError(
            f"result {utc.isoformat()} is outside datetime's range of years "
            f"1 to 9999 in {tz}"
        ) from None


def _change(micros: int | None, tz: tzinfo | None) -> datetime | None:
    return None if micros is None else _datetime(micros, tz)


def _status(is_open: bool, change: datetime | None) -> Status:
    return Status(True, closes_at=change) if is_open else Status(False, opens_at=change)


def _offset(seconds: int) -> timezone:
    """Return the fixed-offset zone ``seconds`` east of UTC."""
    return UTC if seconds == 0 else timezone(timedelta(seconds=seconds))


def _is_weekday(value: object) -> bool:
    """Return whether ``value`` is an integer from 0 to 6."""
    # bool is an int subclass, but True and False are not weekdays.
    if isinstance(value, bool):
        return False
    try:
        return 0 <= operator.index(value) <= 6  # type: ignore[arg-type]
    except TypeError:
        return False


@dataclass(frozen=True, init=False)
class _Hours:
    start: time
    end: time
    days: frozenset[int]
    time_zone: str | None

    def __init__(
        self,
        start: time,
        end: time,
        days: Iterable[SupportsIndex] = range(5),
        *,
        time_zone: str | tzinfo | None = None,
    ) -> None:
        _time_tuple(start)
        _time_tuple(end)
        if isinstance(days, str):
            raise ValueError(
                "days must be a list of integers from 0 (Monday) to 6, "
                f"not the string {days!r}"
            )
        given = tuple(days)
        bad = [day for day in given if not _is_weekday(day)]
        if bad:
            raise ValueError(
                "days must be integers from 0 (Monday) to 6, got "
                + ", ".join(map(repr, bad))
            )
        object.__setattr__(self, "start", start)
        object.__setattr__(self, "end", end)
        object.__setattr__(self, "days", frozenset(map(operator.index, given)))
        object.__setattr__(self, "time_zone", _optional_zone(time_zone))

    def _spec(self) -> _HoursSpec:
        return (
            _time_tuple(self.start),
            _time_tuple(self.end),
            sorted(self.days),
            self.time_zone,
        )


class WorkDay(_Hours):
    """Working hours on some days of the week.

    On each local date whose weekday is in ``days`` (0 is Monday), the rule
    makes the time from ``start`` to ``end`` available for work. If ``end``
    is not after ``start``, the shift is overnight and ends on the next date,
    so ``start == end`` is a 24-hour shift. A shift belongs to the day it
    starts on. ``days`` takes any integer type, such as NumPy's, but not
    ``bool``. ``time_zone`` defaults to the schedule's.

    Raises `TypeError` if ``start`` or ``end`` is not a ``datetime.time`` or
    ``time_zone`` has no IANA name, and `ValueError` if a time has a tzinfo
    or ``days`` is a string or holds anything but integers from 0 to 6.

    >>> from datetime import datetime, time, timezone
    >>> from workclock import Schedule, WorkDay
    >>> nights = Schedule([WorkDay(time(22), time(6), days=[0, 1, 2, 3, 4])])
    >>> monday = datetime(2026, 1, 5, 22, tzinfo=timezone.utc)
    >>> print(nights.add(monday, hours=4))
    2026-01-06 02:00:00+00:00
    """


class Break(_Hours):
    """Time off on some days of the week, such as a lunch break.

    Takes the same arguments as `WorkDay`, including overnight breaks, and
    removes its time from the working time. Raises the same errors as
    `WorkDay`.
    """


@dataclass(frozen=True, init=False)
class Holidays:
    """Dates that are not worked.

    Each date removes the time from 00:00 to the next 00:00 in ``time_zone``,
    which defaults to the schedule's. ``dates`` is read once; a
    python-holidays object contributes only the years it already holds, so
    create it with ``years=...``.

    Raises `TypeError` if ``dates`` is a string or holds anything but
    ``datetime.date`` objects, or if ``time_zone`` has no IANA name, and
    `ValueError` for a python-holidays object that holds no years.

    >>> from datetime import date, datetime, time, timezone
    >>> from workclock import Holidays, Schedule, WorkDay
    >>> office = Schedule([WorkDay(time(9), time(17)), Holidays([date(2026, 1, 1)])])
    >>> start, end = office.next_period(datetime(2026, 1, 1, 9, tzinfo=timezone.utc))
    >>> print(start, end)
    2026-01-02 09:00:00+00:00 2026-01-02 17:00:00+00:00
    """

    dates: frozenset[date]
    time_zone: str | None
    _sorted_dates: list[_DateTuple] = field(init=False, repr=False, compare=False)

    def __init__(
        self, dates: Iterable[date], *, time_zone: str | tzinfo | None = None
    ) -> None:
        if isinstance(dates, dict) and not getattr(dates, "years", True):
            raise ValueError(
                "the python-holidays object holds no years, so it lists no "
                "dates; create it with years=..., such as years=range(2026, 2031)"
            )
        dates = _date_set(dates, "holidays")
        object.__setattr__(self, "dates", dates)
        object.__setattr__(self, "time_zone", _optional_zone(time_zone))
        object.__setattr__(self, "_sorted_dates", _date_tuples(dates))

    def _spec(self) -> tuple[list[_DateTuple], str | None]:
        return (self._sorted_dates, self.time_zone)


@dataclass(frozen=True, init=False)
class SpecialDay:
    """Other working hours on some dates, such as a short day before a holiday.

    On each local date in ``dates``, the rule makes the time from ``start`` to
    ``end`` available for work, exactly as a `WorkDay` does on a matching
    weekday, overnight shifts included. It replaces every `WorkDay` shift
    that starts on one of its dates, compared as calendar dates in that
    `WorkDay`'s own zone; a shift that starts the date before is kept.

    Breaks and holidays still apply, and several special days on one date add
    up. ``dates`` is read once and duplicates are ignored. ``time_zone`` defaults
    to the schedule's. Special days do not count as working hours when a
    schedule is built, so a schedule of special days alone raises
    `NoWorkingTimeError`.

    Raises `TypeError` if ``start`` or ``end`` is not a ``datetime.time``,
    ``dates`` is a string or holds anything but ``datetime.date`` objects,
    including ``datetime`` objects, or ``time_zone`` has no IANA name, and
    `ValueError` if a time has a tzinfo.

    >>> from datetime import date, datetime, time, timezone
    >>> from workclock import Schedule, SpecialDay, WorkDay
    >>> eve = SpecialDay(time(8), time(12), [date(2026, 12, 24)])
    >>> office = Schedule([WorkDay(time(9), time(17)), eve])
    >>> start, end = office.next_period(datetime(2026, 12, 24, tzinfo=timezone.utc))
    >>> print(start, end)
    2026-12-24 08:00:00+00:00 2026-12-24 12:00:00+00:00
    """

    start: time
    end: time
    dates: frozenset[date]
    time_zone: str | None
    _sorted_dates: list[_DateTuple] = field(init=False, repr=False, compare=False)

    def __init__(
        self,
        start: time,
        end: time,
        dates: Iterable[date],
        *,
        time_zone: str | tzinfo | None = None,
    ) -> None:
        _time_tuple(start)
        _time_tuple(end)
        dates = _date_set(dates, "dates")
        object.__setattr__(self, "start", start)
        object.__setattr__(self, "end", end)
        object.__setattr__(self, "dates", dates)
        object.__setattr__(self, "time_zone", _optional_zone(time_zone))
        object.__setattr__(self, "_sorted_dates", _date_tuples(dates))

    def _spec(self) -> _SpecialDaySpec:
        return (
            _time_tuple(self.start),
            _time_tuple(self.end),
            self._sorted_dates,
            self.time_zone,
        )


Rule = WorkDay | Break | Holidays | SpecialDay
"""Any rule a `Schedule` takes: a `WorkDay`, `Break`, `Holidays` or `SpecialDay`."""


@dataclass(frozen=True)
class Status:
    """Whether a schedule is open at an instant, and until when.

    Returned by `Schedule.status`. While ``is_open``, ``closes_at`` is when
    working time ends; otherwise ``opens_at`` is when it next starts. The
    other one is ``None``, and so are both if the status does not change within
    366 days plus seven per holiday date and per special date.
    """

    is_open: bool
    closes_at: datetime | None = None
    opens_at: datetime | None = None


class _WorkingTime:
    """The operations on datetimes, shared by `Schedule` and `CombinedSchedule`."""

    _schedule: _workclock.WorkingTime

    def __and__(self, other: Schedule | CombinedSchedule) -> CombinedSchedule:
        """Return the working time that both schedules share."""
        if not isinstance(other, _WorkingTime):
            return NotImplemented
        return CombinedSchedule._of(self, "&", other)

    def __or__(self, other: Schedule | CombinedSchedule) -> CombinedSchedule:
        """Return the working time of either schedule."""
        if not isinstance(other, _WorkingTime):
            return NotImplemented
        return CombinedSchedule._of(self, "|", other)

    def __sub__(self, other: Schedule | CombinedSchedule) -> CombinedSchedule:
        """Return the working time of this schedule outside that of ``other``."""
        if not isinstance(other, _WorkingTime):
            return NotImplemented
        return CombinedSchedule._of(self, "-", other)

    def between(self, a: datetime, b: datetime) -> timedelta:
        """Return the working time between ``a`` and ``b``.

        The result is negative when ``b`` is before ``a``. Raises `TypeError`,
        `ValueError` or `OutOfRangeError` for ``a`` or ``b`` as described on
        `Schedule`.
        """
        with _engine_errors():
            micros = self._schedule.between(_micros(a), _micros(b))
        return timedelta(microseconds=micros)

    def add(
        self,
        dt: datetime,
        delta: timedelta | None = None,
        /,
        *,
        hours: float = 0,
        minutes: float = 0,
        seconds: float = 0,
    ) -> datetime:
        """Return the earliest datetime with the given working time after ``dt``.

        The amount is ``delta`` plus ``hours``, ``minutes`` and ``seconds``.
        Zero returns ``dt`` unchanged, and a negative amount subtracts. The
        result has the same ``tzinfo`` as ``dt``.

        Raises the errors described on `Schedule` for ``dt``, `TypeError` if
        ``delta`` is not a timedelta, `ValueError` if an amount is NaN,
        `NoWorkingTimeError` if the search crosses 366 days plus seven per
        holiday date and per special date without finding working time, and
        `OutOfRangeError` if the amount does not fit in 64-bit microseconds or
        the result is outside the supported range or the years 1 to 9999 of
        ``datetime``.
        """
        amount = _amount(delta, hours, minutes, seconds)
        t = _micros(dt)
        with _engine_errors(dt.isoformat):
            micros = self._schedule.add(t, amount)
        return _datetime(micros, dt.tzinfo)

    def sub(
        self,
        dt: datetime,
        delta: timedelta | None = None,
        /,
        *,
        hours: float = 0,
        minutes: float = 0,
        seconds: float = 0,
    ) -> datetime:
        """Return the latest datetime with the given working time before ``dt``.

        The amount is ``delta`` plus ``hours``, ``minutes`` and ``seconds``.
        Zero returns ``dt`` unchanged, and a negative amount adds. The result
        has the same ``tzinfo`` as ``dt``. Raises the same errors as `add`.
        """
        amount = _amount(delta, hours, minutes, seconds)
        t = _micros(dt)
        with _engine_errors(dt.isoformat):
            micros = self._schedule.sub(t, amount)
        return _datetime(micros, dt.tzinfo)

    def next_period(self, dt: datetime) -> tuple[datetime, datetime]:
        """Return the working period that contains ``dt``, or the first after it.

        A period is a maximal stretch of working time, returned as
        ``(start, end)`` in the ``tzinfo`` of ``dt``. If ``dt`` is inside one,
        ``start`` is ``dt``. A period never runs longer than the search bound
        of 366 days plus seven per holiday date and per special date.

        Raises the errors described on `Schedule` for ``dt``,
        `NoWorkingTimeError` if no working time starts within the search
        bound, and `OutOfRangeError` if the period reaches past the supported
        range or the years 1 to 9999 of ``datetime``.
        """
        t = _micros(dt)
        with _engine_errors(dt.isoformat):
            start, end = self._schedule.next_period(t)
        return _datetime(start, dt.tzinfo), _datetime(end, dt.tzinfo)

    def previous_period(self, dt: datetime) -> tuple[datetime, datetime]:
        """Return the working period that contains ``dt``, or the last before it.

        Mirrors `next_period`: if ``dt`` is inside a period, ``end`` is ``dt``.
        Raises the same errors as `next_period`.
        """
        t = _micros(dt)
        with _engine_errors(dt.isoformat):
            start, end = self._schedule.previous_period(t)
        return _datetime(start, dt.tzinfo), _datetime(end, dt.tzinfo)

    def is_working(self, dt: datetime) -> bool:
        """Return whether ``dt`` is working time.

        A period's start is working time and its end is not. Raises
        `TypeError`, `ValueError` or `OutOfRangeError` for ``dt`` as described
        on `Schedule`.

        >>> from datetime import datetime, time, timezone
        >>> from workclock import Schedule, WorkDay
        >>> office = Schedule([WorkDay(time(9), time(17))])
        >>> office.is_working(datetime(2026, 1, 5, 9, tzinfo=timezone.utc))
        True
        >>> office.is_working(datetime(2026, 1, 5, 17, tzinfo=timezone.utc))
        False
        """
        t = _micros(dt)
        with _engine_errors():
            return self._schedule.is_working(t)

    def status(self, dt: datetime) -> Status:
        """Return whether ``dt`` is working time, and when that next changes.

        The `Status` holds `is_working` and `next_change` of ``dt``, as
        ``closes_at`` or ``opens_at``. Raises the same errors as `next_change`.

        >>> from datetime import datetime, time, timezone
        >>> from workclock import Schedule, WorkDay
        >>> office = Schedule([WorkDay(time(9), time(17))])
        >>> now = office.status(datetime(2026, 1, 5, 10, tzinfo=timezone.utc))
        >>> now.is_open, str(now.closes_at)
        (True, '2026-01-05 17:00:00+00:00')
        >>> now = office.status(datetime(2026, 1, 5, 17, tzinfo=timezone.utc))
        >>> now.is_open, str(now.opens_at)
        (False, '2026-01-06 09:00:00+00:00')
        """
        t = _micros(dt)
        with _engine_errors():
            is_open, change = self._schedule.status(t)
        return _status(is_open, _change(change, dt.tzinfo))

    def next_change(self, dt: datetime) -> datetime | None:
        """Return the first datetime after ``dt`` when working time starts or ends.

        Periods that touch count as one, so there is no change between them.
        The result has the same ``tzinfo`` as ``dt``. It is ``None`` if there
        is no change within 366 days plus seven per holiday date and per
        special date, or before the end of the supported range.

        Raises the errors described on `Schedule` for ``dt``, and
        `OutOfRangeError` if the result is outside the years 1 to 9999 of
        ``datetime``.

        >>> from datetime import datetime, time, timezone
        >>> from workclock import Schedule, WorkDay
        >>> office = Schedule([WorkDay(time(9), time(17))])
        >>> print(office.next_change(datetime(2026, 1, 5, 9, tzinfo=timezone.utc)))
        2026-01-05 17:00:00+00:00
        """
        t = _micros(dt)
        with _engine_errors():
            change = self._schedule.next_change(t)
        return _change(change, dt.tzinfo)

    def previous_change(self, dt: datetime) -> datetime | None:
        """Return the last datetime up to ``dt`` when working time started or ended.

        That is ``dt`` itself if a period starts or ends there. Otherwise
        mirrors `next_change`, and raises the same errors.

        >>> from datetime import datetime, time, timezone
        >>> from workclock import Schedule, WorkDay
        >>> office = Schedule([WorkDay(time(9), time(17))])
        >>> print(office.previous_change(datetime(2026, 1, 10, tzinfo=timezone.utc)))
        2026-01-09 17:00:00+00:00
        """
        t = _micros(dt)
        with _engine_errors():
            change = self._schedule.previous_change(t)
        return _change(change, dt.tzinfo)

    def periods(self, a: datetime, b: datetime) -> list[tuple[datetime, datetime]]:
        """Return the working periods inside ``a`` to ``b``, in order.

        Each period is a maximal stretch of working time, clipped to the
        range and returned as ``(start, end)`` in the ``tzinfo`` of ``a``. A
        period that contains ``a`` starts at ``a``, and one that runs past
        ``b`` ends at ``b``. The list is empty if ``b`` is at or before ``a``,
        or if the range holds no working time; unlike `next_period`, this
        never searches past the range.

        Raises `TypeError`, `ValueError` or `OutOfRangeError` for ``a`` or
        ``b`` as described on `Schedule`.

        >>> from datetime import datetime, time, timezone
        >>> from workclock import Break, Schedule, WorkDay
        >>> office = Schedule([WorkDay(time(9), time(17)), Break(time(12), time(13))])
        >>> monday = datetime(2026, 1, 5, tzinfo=timezone.utc)
        >>> for start, end in office.periods(monday, monday.replace(day=6)):
        ...     print(start.time(), end.time())
        09:00:00 12:00:00
        13:00:00 17:00:00
        """
        lo, hi = _micros(a), _micros(b)
        with _engine_errors():
            periods = self._schedule.periods(lo, hi)
        tz = a.tzinfo
        return [(_datetime(start, tz), _datetime(end, tz)) for start, end in periods]

    def iter_periods(
        self, a: datetime, b: datetime
    ) -> Iterator[tuple[datetime, datetime]]:
        """Yield the working periods inside ``a`` to ``b``, in order.

        The same periods as `periods`, computed as they are read, so memory
        stays bounded however long the range. ``a`` and ``b`` are checked
        when this is called, not when the first period is read.

        Raises `TypeError`, `ValueError` or `OutOfRangeError` for ``a`` or
        ``b`` as described on `Schedule`.

        >>> from datetime import datetime, time, timezone
        >>> from itertools import islice
        >>> from workclock import Schedule, WorkDay
        >>> office = Schedule([WorkDay(time(9), time(17))])
        >>> start = datetime(2026, 1, 5, tzinfo=timezone.utc)
        >>> periods = office.iter_periods(start, start.replace(year=9999))
        >>> for begin, end in islice(periods, 2):
        ...     print(begin, end)
        2026-01-05 09:00:00+00:00 2026-01-05 17:00:00+00:00
        2026-01-06 09:00:00+00:00 2026-01-06 17:00:00+00:00
        """
        lo, hi = _micros(a), _micros(b)
        with _engine_errors():
            periods = self._schedule.iter_periods(lo, hi)
        tz = a.tzinfo
        return ((_datetime(start, tz), _datetime(end, tz)) for start, end in periods)

    @overload
    def between_many(
        self, starts: Sequence[datetime], ends: Sequence[datetime]
    ) -> list[timedelta]: ...
    @overload
    def between_many(
        self,
        starts: NDArray[np.datetime64],
        ends: NDArray[np.datetime64] | np.datetime64 | datetime,
    ) -> NDArray[np.timedelta64]: ...
    @overload
    def between_many(
        self, starts: Series[Any], ends: Series[Any] | datetime | None
    ) -> Series[Any]: ...
    def between_many(
        self,
        starts: Sequence[datetime] | NDArray[np.datetime64] | Series[Any],
        ends: Sequence[datetime]
        | NDArray[np.datetime64]
        | Series[Any]
        | np.datetime64
        | datetime
        | None,
    ) -> list[timedelta] | NDArray[np.timedelta64] | Series[Any]:
        """Return `between` for each pair of ``starts`` and ``ends`` in one call.

        Takes two sequences of aware datetimes of the same length and returns
        a list. If ``starts`` is a NumPy array, both arguments are read as
        ``datetime64`` values in UTC or aware datetimes and broadcast together
        under NumPy's rules, so ``ends`` may be a single value, and the result
        is a ``timedelta64[us]`` array of the broadcast shape.

        Raises the errors of `between`, with ``item {i}:`` before the message,
        where ``{i}`` is the position of the failing item in the flattened
        broadcast input. Also raises `ValueError` if the sequences differ in
        length, if the arrays' shapes do not broadcast together, or if an
        array holds NaT, a masked value or a value with digits below a
        microsecond, which would otherwise be rounded, and `TypeError` if an
        array holds plain numbers, which carry no unit, or values of another
        kind.

        Deprecated, and an error from 1.0: strings, naive datetimes and dates
        in or beside an array, which are read as UTC, and any other array
        type, such as a pandas Index, which is read as a sequence.

        If ``starts`` is a pandas Series of zone-aware datetimes, ``ends`` is
        such a Series with an equal index, or one aware datetime, and the
        result is a ``timedelta64[us]`` Series with the index of ``starts``. A
        missing value gives a missing result. Raises `ValueError` if the
        indexes differ, a Series is naive or a value has digits below a
        microsecond, and `TypeError` for any other input.
        """
        if _series.is_datetime_series(starts):
            x, y, missing = _series.columns(starts, ends, _series.instants, _instants)
            return _series.result(self.between_many(x, y), starts, missing)
        if _arrays.is_array(starts):
            shape = _arrays.broadcast_shape(starts, ends)
            with _engine_errors():
                micros = self._schedule.between_many(
                    _array_micros(starts, "datetime64", shape),
                    _array_micros(ends, "datetime64", shape),
                )
            return _arrays.from_micros(micros, "timedelta64", shape)
        _arrays.warn_array_like(starts)
        a, b = _each(_micros, starts), _each(_micros, ends)  # type: ignore[arg-type]
        with _engine_errors():
            micros = self._schedule.between_many(a, b)
        return [timedelta(microseconds=m) for m in micros]

    @overload
    def add_many(
        self, dts: Sequence[datetime], deltas: Sequence[timedelta] | timedelta
    ) -> list[datetime]: ...
    @overload
    def add_many(
        self,
        dts: NDArray[np.datetime64],
        deltas: NDArray[np.timedelta64] | np.timedelta64 | timedelta,
    ) -> NDArray[np.datetime64]: ...
    @overload
    def add_many(
        self,
        dts: Series[Any],
        deltas: Series[Any] | timedelta | np.timedelta64 | None,
    ) -> Series[Any]: ...
    def add_many(
        self,
        dts: Sequence[datetime] | NDArray[np.datetime64] | Series[Any],
        deltas: Sequence[timedelta]
        | NDArray[np.timedelta64]
        | Series[Any]
        | timedelta
        | np.timedelta64
        | None,
    ) -> list[datetime] | NDArray[np.datetime64] | Series[Any]:
        """Return `add` for each datetime and amount in one call.

        ``deltas`` is a sequence of timedeltas, one per datetime, or a single
        timedelta for all, and the results keep the ``tzinfo`` of each
        datetime. If ``dts`` is a NumPy array, it is read as ``datetime64``
        values in UTC, ``deltas`` is read as ``timedelta64`` in weeks or a
        smaller unit, the two are broadcast together under NumPy's rules, and
        the result is a ``datetime64[us]`` array of the broadcast shape.

        If ``dts`` is a pandas Series of zone-aware datetimes, ``deltas`` is a
        timedelta Series with an equal index, or one amount, and the result is
        a ``datetime64[us]`` Series in the zone of ``dts`` with its index.
        Missing values and errors are as for `between_many`.

        Raises the errors of `add` and `between_many`, with ``item {i}:``
        before the message.
        """
        return self._shift_many(self._schedule.add_many, dts, deltas)

    @overload
    def sub_many(
        self, dts: Sequence[datetime], deltas: Sequence[timedelta] | timedelta
    ) -> list[datetime]: ...
    @overload
    def sub_many(
        self,
        dts: NDArray[np.datetime64],
        deltas: NDArray[np.timedelta64] | np.timedelta64 | timedelta,
    ) -> NDArray[np.datetime64]: ...
    @overload
    def sub_many(
        self,
        dts: Series[Any],
        deltas: Series[Any] | timedelta | np.timedelta64 | None,
    ) -> Series[Any]: ...
    def sub_many(
        self,
        dts: Sequence[datetime] | NDArray[np.datetime64] | Series[Any],
        deltas: Sequence[timedelta]
        | NDArray[np.timedelta64]
        | Series[Any]
        | timedelta
        | np.timedelta64
        | None,
    ) -> list[datetime] | NDArray[np.datetime64] | Series[Any]:
        """Return `sub` for each datetime and amount in one call.

        Takes the same arguments and raises the same errors as `add_many`.
        """
        return self._shift_many(self._schedule.sub_many, dts, deltas)

    def _shift_many(
        self,
        shift: Callable[[list[int], list[int]], list[int]],
        dts: Sequence[datetime] | NDArray[np.datetime64] | Series[Any],
        deltas: Sequence[timedelta]
        | NDArray[np.timedelta64]
        | Series[Any]
        | timedelta
        | np.timedelta64
        | None,
    ) -> list[datetime] | NDArray[np.datetime64] | Series[Any]:
        if _series.is_datetime_series(dts):
            a, d, missing = _series.columns(dts, deltas, _series.durations, _durations)
            shifted = cast("NDArray[Any]", self._shift_many(shift, a, d))
            return _series.result(shifted, dts, missing)
        if _arrays.is_array(dts):
            shape = _arrays.broadcast_shape(dts, deltas)
            with _batch_errors(lambda i: _arrays.item(dts, shape, i)):
                micros = shift(
                    _array_micros(dts, "datetime64", shape),
                    _array_micros(deltas, "timedelta64", shape),
                )
            return _arrays.from_micros(micros, "datetime64", shape)
        _arrays.warn_array_like(dts)
        dts = list(dts)
        if isinstance(deltas, timedelta):
            deltas = [deltas] * len(dts)
        elif not isinstance(deltas, Iterable):
            raise TypeError(
                "deltas must be a timedelta or a sequence of timedeltas, "
                f"got {deltas!r}"
            )
        amounts = _each(_delta_micros, deltas)
        with _batch_errors(lambda i: dts[i].isoformat()):
            micros = shift(_each(_micros, dts), amounts)
        return _each(_datetime, micros, [t.tzinfo for t in dts])

    @overload
    def status_many(self, dts: Sequence[datetime]) -> list[Status]: ...
    @overload
    def status_many(
        self, dts: NDArray[np.datetime64]
    ) -> tuple[NDArray[np.bool_], NDArray[np.datetime64]]: ...
    def status_many(
        self, dts: Sequence[datetime] | NDArray[np.datetime64]
    ) -> list[Status] | tuple[NDArray[np.bool_], NDArray[np.datetime64]]:
        """Return `status` for each datetime in one call.

        Takes a sequence of aware datetimes and returns a list. If ``dts`` is a
        NumPy array, it is read as ``datetime64`` values in UTC, and the result
        is two arrays of the same shape: ``bool``, true where open, and
        ``datetime64[us]``, the next change, with NaT where there is none.

        Raises the errors of `status`, with ``item {i}:`` before the message,
        and those of `between_many` for what an array may hold.
        """
        if _arrays.is_array(dts):
            shape = _arrays.shape(dts)
            micros = _array_micros(dts, "datetime64", shape)
            with _engine_errors():
                results = self._schedule.status_many(micros)
            return (
                _arrays.from_list([is_open for is_open, _ in results], "bool", shape),
                _arrays.from_changes([change for _, change in results], shape),
            )
        _arrays.warn_array_like(dts)
        dts = list(dts)
        micros = _each(_micros, dts)
        with _engine_errors():
            results = self._schedule.status_many(micros)
        changes = _each(_change, [c for _, c in results], [t.tzinfo for t in dts])
        return [
            _status(is_open, c)
            for (is_open, _), c in zip(results, changes, strict=True)
        ]

    @overload
    def next_change_many(self, dts: Sequence[datetime]) -> list[datetime | None]: ...
    @overload
    def next_change_many(
        self, dts: NDArray[np.datetime64]
    ) -> NDArray[np.datetime64]: ...
    def next_change_many(
        self, dts: Sequence[datetime] | NDArray[np.datetime64]
    ) -> list[datetime | None] | NDArray[np.datetime64]:
        """Return `next_change` for each datetime in one call.

        Takes a sequence of aware datetimes and returns a list. If ``dts`` is a
        NumPy array, it is read as ``datetime64`` values in UTC, and the result
        is a ``datetime64[us]`` array of the same shape, with NaT where there
        is no change.

        Raises the errors of `next_change`, with ``item {i}:`` before the
        message, and those of `between_many` for what an array may hold.
        """
        return self._change_many(self._schedule.next_change_many, dts)

    @overload
    def previous_change_many(
        self, dts: Sequence[datetime]
    ) -> list[datetime | None]: ...
    @overload
    def previous_change_many(
        self, dts: NDArray[np.datetime64]
    ) -> NDArray[np.datetime64]: ...
    def previous_change_many(
        self, dts: Sequence[datetime] | NDArray[np.datetime64]
    ) -> list[datetime | None] | NDArray[np.datetime64]:
        """Return `previous_change` for each datetime in one call.

        Takes a sequence of aware datetimes and returns a list. If ``dts`` is a
        NumPy array, it is read as ``datetime64`` values in UTC, and the result
        is a ``datetime64[us]`` array of the same shape, with NaT where there
        is no change.

        Raises the errors of `previous_change`, with ``item {i}:`` before the
        message, and those of `between_many` for what an array may hold.
        """
        return self._change_many(self._schedule.previous_change_many, dts)

    def _change_many(
        self,
        find: Callable[[list[int]], list[int | None]],
        dts: Sequence[datetime] | NDArray[np.datetime64],
    ) -> list[datetime | None] | NDArray[np.datetime64]:
        if _arrays.is_array(dts):
            shape = _arrays.shape(dts)
            micros = _array_micros(dts, "datetime64", shape)
            with _engine_errors():
                changes = find(micros)
            return _arrays.from_changes(changes, shape)
        _arrays.warn_array_like(dts)
        dts = list(dts)
        micros = _each(_micros, dts)
        with _engine_errors():
            changes = find(micros)
        return _each(_change, changes, [t.tzinfo for t in dts])


class Schedule(_WorkingTime):
    """Working time defined by rules, evaluated in IANA time zones.

    Working time is the union of every `WorkDay` and `SpecialDay` minus every
    `Break` and `Holidays` date, so the order of rules never matters. A
    special day replaces the `WorkDay` shifts that start on its dates.
    ``a & b``, ``a | b`` and ``a - b`` combine two schedules into a
    `CombinedSchedule`.
    ``time_zone`` is the default for rules that do not set their own, and is
    UTC if omitted. A schedule pickles and deep-copies as its rules and zone,
    and is built again from them. Schedules compare by identity; to compare
    what they were built from, compare `rules` and `time_zone`.

    Raises `TypeError` for a rule that is not a `WorkDay`, `Break`,
    `Holidays` or `SpecialDay`, or a ``time_zone`` with no IANA name,
    `UnknownZoneError` for a zone that is not in the IANA database, and
    `NoWorkingTimeError` if the working hours minus the breaks are empty.

    Every method that takes datetimes raises `TypeError` for a value that is
    not a ``datetime``, `ValueError` for a naive one, and `OutOfRangeError`
    for one outside the supported range, -009999-01-02T01:59:59Z to
    9999-12-30T22:00:00Z. Every method that takes dates raises `TypeError`
    for a value that is not a ``datetime.date``, including a ``datetime``,
    whose date depends on a time zone. A pandas ``Timestamp`` or ``Timedelta``
    with digits below a microsecond loses them with a ``DeprecationWarning``;
    from 1.0 it raises `ValueError`.

    A business day is a date with a shift of its own that keeps working time
    after breaks and holidays: a `WorkDay` shift that starts on that date in
    its rule's zone, or a `SpecialDay` on that date. A night shift therefore
    belongs to the date it starts on.

    >>> from datetime import datetime, time, timezone
    >>> from workclock import Break, Schedule, WorkDay
    >>> office = Schedule([WorkDay(time(9), time(17)), Break(time(12), time(13))])
    >>> monday = datetime(2026, 1, 5, 9, tzinfo=timezone.utc)
    >>> print(office.add(monday, hours=4))
    2026-01-05 14:00:00+00:00
    >>> print(office.between(monday, datetime(2026, 1, 6, 9, tzinfo=timezone.utc)))
    7:00:00
    """

    _schedule: _workclock.Schedule

    def __init__(
        self, rules: Iterable[Rule], *, time_zone: str | tzinfo | None = None
    ) -> None:
        self._rules = tuple(rules)
        self._time_zone = _optional_zone(time_zone)
        workdays, breaks, holidays, special_days = [], [], [], []
        for rule in self._rules:
            if isinstance(rule, WorkDay):
                workdays.append(rule._spec())
            elif isinstance(rule, Break):
                breaks.append(rule._spec())
            elif isinstance(rule, Holidays):
                holidays.append(rule._spec())
            elif isinstance(rule, SpecialDay):
                special_days.append(rule._spec())
            else:
                raise TypeError(
                    f"expected WorkDay, Break, Holidays or SpecialDay, got {rule!r}"
                )
        with _engine_errors():
            self._schedule = _workclock.Schedule(
                self._time_zone, workdays, breaks, holidays, special_days
            )

    def __repr__(self) -> str:
        """Return the rules and zone the schedule was built from."""
        return f"Schedule({list(self._rules)!r}, time_zone={self._time_zone!r})"

    def __reduce__(self) -> tuple[Callable[..., Schedule], tuple[Any, ...]]:
        """Pickle the schedule as its rules and zone, to be built again."""
        return _rebuild, (type(self), self._rules, self._time_zone)

    @property
    def rules(self) -> tuple[Rule, ...]:
        """The rules the schedule was built from."""
        return self._rules

    @property
    def time_zone(self) -> str | None:
        """The default time zone of the rules."""
        return self._time_zone

    def hours_on(self, d: date) -> list[tuple[datetime, datetime]]:
        """Return the working time of the shifts whose date is ``d``, in order.

        These are the `WorkDay` shifts that start on ``d`` and the
        `SpecialDay` blocks on ``d``, minus breaks and holidays. The periods
        are not clipped to ``d``, so a night shift runs into the next date,
        and time worked by shifts of two dates belongs to both. The list is
        empty if ``d`` is not a business day.

        Periods are ``(start, end)`` in local time of the schedule's
        ``time_zone`` (UTC without one), each with a fixed-offset
        ``datetime.timezone`` of its UTC offset at that instant.

        Raises `TypeError` if ``d`` is not a ``datetime.date``.

        >>> from datetime import date, time
        >>> from workclock import Schedule, WorkDay
        >>> nights = Schedule([WorkDay(time(22), time(6))])
        >>> for start, end in nights.hours_on(date(2026, 1, 9)):
        ...     print(start, end)
        2026-01-09 22:00:00+00:00 2026-01-10 06:00:00+00:00
        >>> nights.hours_on(date(2026, 1, 10))
        []
        """
        return [
            (
                _datetime(start, _offset(start_offset)),
                _datetime(end, _offset(end_offset)),
            )
            for start, start_offset, end, end_offset in self._schedule.hours_on(
                _days(d)
            )
        ]

    def is_business_day(self, d: date) -> bool:
        """Return whether ``d`` is a business day: whether `hours_on` is not empty.

        Raises `TypeError` if ``d`` is not a ``datetime.date``.

        >>> from datetime import date, time
        >>> from workclock import Holidays, Schedule, WorkDay
        >>> new_year = Holidays([date(2026, 1, 1)])
        >>> office = Schedule([WorkDay(time(9), time(17)), new_year])
        >>> office.is_business_day(date(2026, 1, 2))
        True
        >>> office.is_business_day(date(2026, 1, 1))
        False
        """
        return self._schedule.is_business_day(_days(d))

    def business_days(self, a: date, b: date) -> int:
        """Return the number of business days from ``a`` up to but not including ``b``.

        The count is negative when ``b`` is before ``a``, so counts over
        consecutive ranges add up. Raises `TypeError` if ``a`` or ``b`` is not
        a ``datetime.date``.

        >>> from datetime import date, time
        >>> from workclock import Schedule, WorkDay
        >>> office = Schedule([WorkDay(time(9), time(17))])
        >>> office.business_days(date(2026, 1, 8), date(2026, 1, 11))
        2
        >>> office.business_days(date(2026, 1, 11), date(2026, 1, 8))
        -2
        """
        return self._schedule.business_days(_days(a), _days(b))

    def add_business_days(self, d: date, n: int, *, roll: Roll = "following") -> date:
        """Return the ``n``th business day after ``d``; before it if ``n`` < 0.

        ``d`` itself is never counted, so starting on a weekend gives the same
        result as starting on the Friday before it. With ``n == 0``, returns
        ``d`` moved by ``roll`` (see `Roll`) if it is not a business day;
        ``roll`` applies only then. For a business day ``a``,
        ``business_days(a, add_business_days(a, n)) == n``.

        Raises `TypeError` if ``d`` is not a ``datetime.date`` or ``n`` is not
        an integer, `ValueError` for an unknown ``roll``,
        `NoWorkingTimeError` if the search crosses 366 days plus seven per
        holiday date and per special date without finding a business day,
        and `OutOfRangeError` if ``n`` does not fit in 64 bits or the result
        is outside the years 1 to 9999 of ``datetime.date``.

        >>> from datetime import date, time
        >>> from workclock import Schedule, WorkDay
        >>> office = Schedule([WorkDay(time(9), time(17))])
        >>> office.add_business_days(date(2026, 1, 9), 1)
        datetime.date(2026, 1, 12)
        >>> office.add_business_days(date(2026, 1, 31), 0, roll="modified_following")
        datetime.date(2026, 1, 30)
        """
        days, count = _days(d), _count(n)
        with _engine_errors(d.isoformat, "business day"):
            return _date(self._schedule.add_business_days(days, count, roll))

    def business_date_of(self, dt: datetime, *, cutoff: time | None = None) -> date:
        """Return the business day that ``dt`` counts towards.

        Reads the local date and time of ``dt`` in the schedule's
        ``time_zone``. With a ``cutoff``, a naive ``datetime.time`` in that
        zone, a time at or after the cutoff counts towards the next date. The
        date is then rolled forward to a business day.

        Raises the errors described on `Schedule` for ``dt``, `TypeError` if
        ``cutoff`` is not a ``datetime.time``, `ValueError` if it has a
        tzinfo, and the errors of `add_business_days`.

        >>> from datetime import datetime, time
        >>> from zoneinfo import ZoneInfo
        >>> from workclock import Schedule, WorkDay
        >>> new_york = ZoneInfo("America/New_York")
        >>> office = Schedule([WorkDay(time(9), time(17))], time_zone=new_york)
        >>> friday = datetime(2026, 1, 9, 16, tzinfo=new_york)
        >>> office.business_date_of(friday)
        datetime.date(2026, 1, 9)
        >>> office.business_date_of(friday, cutoff=time(15))
        datetime.date(2026, 1, 12)
        """
        t = _micros(dt)
        limit = None if cutoff is None else _cutoff(cutoff)
        with _engine_errors(dt.isoformat, "business day"):
            return _date(self._schedule.business_date_of(t, limit))

    @overload
    def is_business_day_many(self, dates: Sequence[date]) -> list[bool]: ...
    @overload
    def is_business_day_many(
        self, dates: NDArray[np.datetime64]
    ) -> NDArray[np.bool_]: ...
    def is_business_day_many(
        self, dates: Sequence[date] | NDArray[np.datetime64]
    ) -> list[bool] | NDArray[np.bool_]:
        """Return `is_business_day` for each date in one call.

        Takes a sequence of ``datetime.date`` objects and returns a list. If
        ``dates`` is a NumPy array, it must hold ``datetime64[D]`` values, and
        the result is a ``bool`` array of the same shape.

        Raises the errors of `is_business_day`, with ``item {i}:`` before the
        message, where ``{i}`` is the position of the failing item in the
        flattened input. Also raises `TypeError` if an array holds numbers or
        ``datetime64`` values of another unit, `ValueError` if it holds NaT,
        and `OutOfRangeError` for a date outside -9999-01-01 to 9999-12-31.
        """
        if _arrays.is_array(dates):
            shape = _arrays.shape(dates)
            with _engine_errors():
                result = self._schedule.is_business_day_many(
                    _arrays.to_days(dates, shape)
                )
            return _arrays.from_list(result, "bool", shape)
        _arrays.warn_array_like(dates)
        return self._schedule.is_business_day_many(_each(_days, dates))

    @overload
    def business_days_many(
        self, starts: Sequence[date], ends: Sequence[date]
    ) -> list[int]: ...
    @overload
    def business_days_many(
        self, starts: NDArray[np.datetime64], ends: NDArray[np.datetime64] | date
    ) -> NDArray[np.int64]: ...
    def business_days_many(
        self,
        starts: Sequence[date] | NDArray[np.datetime64],
        ends: Sequence[date] | NDArray[np.datetime64] | date,
    ) -> list[int] | NDArray[np.int64]:
        """Return `business_days` for each pair of ``starts`` and ``ends`` in one call.

        Takes two sequences of dates of the same length and returns a list.
        If ``starts`` is a NumPy array, both arguments are read as
        ``datetime64[D]`` values and broadcast together under NumPy's rules,
        so ``ends`` may be a single date, and the result is an ``int64`` array
        of the broadcast shape.

        Raises the errors of `is_business_day_many`, and `ValueError` if the
        sequences differ in length or the arrays' shapes do not broadcast
        together.
        """
        if _arrays.is_array(starts):
            shape = _arrays.broadcast_shape(starts, ends)
            with _engine_errors():
                counts = self._schedule.business_days_many(
                    _arrays.to_days(starts, shape), _arrays.to_days(ends, shape)
                )
            return _arrays.from_list(counts, "int64", shape)
        _arrays.warn_array_like(starts)
        if isinstance(ends, date):
            raise TypeError(
                "ends must be a sequence of dates when starts is not a NumPy "
                f"array, got {ends!r}"
            )
        return self._schedule.business_days_many(
            _each(_days, starts), _each(_days, ends)
        )

    @overload
    def add_business_days_many(
        self, dates: Sequence[date], n: Sequence[int] | int, *, roll: Roll = ...
    ) -> list[date]: ...
    @overload
    def add_business_days_many(
        self,
        dates: NDArray[np.datetime64],
        n: NDArray[np.integer[Any]] | Sequence[int] | int,
        *,
        roll: Roll = ...,
    ) -> NDArray[np.datetime64]: ...
    def add_business_days_many(
        self,
        dates: Sequence[date] | NDArray[np.datetime64],
        n: NDArray[np.integer[Any]] | Sequence[int] | int,
        *,
        roll: Roll = "following",
    ) -> list[date] | NDArray[np.datetime64]:
        """Return `add_business_days` for each date and count in one call.

        ``n`` is a sequence of integers, one per date, or a single integer
        for all, and ``roll`` applies to every date. If ``dates`` is a NumPy
        array of ``datetime64[D]`` values, ``n`` is read as integers, the two
        are broadcast together under NumPy's rules, and the result is a
        ``datetime64[D]`` array of the broadcast shape.

        Raises the errors of `add_business_days` and `business_days_many`,
        with ``item {i}:`` before the message, and `TypeError` if an array
        ``n`` holds anything but integers that convert to ``int64``.
        """
        if not isinstance(n, Iterable):
            n = _count(n)
        if _arrays.is_array(dates):
            shape = _arrays.broadcast_shape(dates, n)
            days = _arrays.to_days(dates, shape)
            counts = _arrays.to_counts(n, shape)
            with _batch_errors(lambda i: _arrays.item(dates, shape, i), "business day"):
                result = self._schedule.add_business_days_many(days, counts, roll)
            return _arrays.from_list(result, "datetime64[D]", shape)
        _arrays.warn_array_like(dates)
        dates = list(dates)
        counts = _each(_count, n) if isinstance(n, Iterable) else [n] * len(dates)
        days = _each(_days, dates)
        with _batch_errors(lambda i: dates[i].isoformat(), "business day"):
            result = self._schedule.add_business_days_many(days, counts, roll)
        return _each(_date, result)


class CombinedSchedule(_WorkingTime):
    """Two schedules combined with ``&``, ``|`` or ``-``.

    ``a & b`` is the working time that both share, ``a | b`` that of either,
    and ``a - b`` that of ``a`` outside ``b``. They are combined as instants,
    so each schedule keeps its own time zones.

    A combined schedule has the methods of `Schedule` that take datetimes,
    and can be combined again. It has none that take dates, because no single
    schedule's shifts decide its dates. The search bound is 366 days plus
    seven per holiday date and per special date of every schedule in it. It
    can have no working time, which is not an error: `between` is then zero,
    and `add` raises `NoWorkingTimeError`. It pickles and deep-copies as the
    schedules it was made from.

    >>> from datetime import datetime, time, timezone
    >>> from workclock import Schedule, WorkDay
    >>> london = Schedule([WorkDay(time(9), time(17))], time_zone="Europe/London")
    >>> new_york = Schedule([WorkDay(time(9), time(17))], time_zone="America/New_York")
    >>> both = london & new_york
    >>> monday = datetime(2026, 1, 5, tzinfo=timezone.utc)
    >>> for start, end in both.periods(monday, monday.replace(day=6)):
    ...     print(start.time(), end.time())
    14:00:00 17:00:00
    """

    _left: _WorkingTime
    _operator: _Operator
    _right: _WorkingTime

    def __init__(self) -> None:
        """Raise `TypeError`: operators make combined schedules."""
        raise TypeError("combine schedules with &, | or -")

    @classmethod
    def _of(
        cls, left: _WorkingTime, operator: _Operator, right: _WorkingTime
    ) -> CombinedSchedule:
        combined = cls.__new__(cls)
        combined._left, combined._operator, combined._right = left, operator, right
        combined._schedule = left._schedule.combine(operator, right._schedule)
        return combined

    def __repr__(self) -> str:
        """Return the expression that made the combined schedule."""
        return f"({self._left!r} {self._operator} {self._right!r})"

    def __reduce__(self) -> tuple[Callable[..., CombinedSchedule], tuple[Any, ...]]:
        """Pickle the schedule as its operands, to be combined again."""
        return CombinedSchedule._of, (self._left, self._operator, self._right)


def _rebuild(
    kind: type[Schedule], rules: tuple[Rule, ...], time_zone: str | None
) -> Schedule:
    return kind(rules, time_zone=time_zone)


def _amount(
    delta: timedelta | None, hours: float, minutes: float, seconds: float
) -> int:
    keywords = {"hours": hours, "minutes": minutes, "seconds": seconds}
    for name, value in keywords.items():
        if isinstance(value, float) and math.isnan(value):
            raise ValueError(f"amount {name}={value!r} is not a number")
    try:
        total = timedelta(**keywords)
        if delta is not None:
            total += delta
    except OverflowError:
        given = [] if delta is None else [repr(delta)]
        given += [f"{name}={value!r}" for name, value in keywords.items() if value]
        raise OutOfRangeError(
            f"amount {' + '.join(given)} is outside the supported range {_AMOUNT_RANGE}"
        ) from None
    except TypeError:
        if delta is None or isinstance(delta, timedelta):
            raise
        raise TypeError(
            f"delta must be a timedelta, got {delta!r}; pass a number of hours, "
            "minutes or seconds as hours=, minutes= or seconds="
        ) from None
    return _delta_micros(total)
