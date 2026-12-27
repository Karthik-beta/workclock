# SPDX-FileCopyrightText: 2026 Karthik P
# SPDX-License-Identifier: MIT

"""Holidays that come back every year, and the dates they fall on."""

from __future__ import annotations

import operator
from collections.abc import Iterable
from dataclasses import dataclass
from datetime import MAXYEAR, MINYEAR, date, tzinfo
from typing import Literal, SupportsIndex, get_args

from workclock import _workclock
from workclock._schedule import Holidays, _is_weekday

_INT16 = range(-(2**15), 2**15)
_RecurringSpec = tuple[str, list[int], int | None, int | None]

Observed = Literal["none", "nearest", "next", "previous"]
"""Where `HolidayRules` observes a holiday that falls on the weekend.

- ``"none"``: on its own date.
- ``"nearest"``: on the closest free day, or the later one if two are equally
  close.
- ``"next"``: on the next free day.
- ``"previous"``: on the previous free day.

A day is free if it is neither on the weekend nor already a holiday. Holidays
on other days keep their dates, and those on the weekend then move in date
order.
"""


def _weekday(day: SupportsIndex) -> int:
    if not _is_weekday(day):
        raise ValueError(
            f"weekday must be an integer from 0 (Monday) to 6, got {day!r}"
        )
    return operator.index(day)


def _year(year: SupportsIndex) -> int:
    number = operator.index(year)
    if not MINYEAR <= number <= MAXYEAR:
        raise ValueError(f"years must be from {MINYEAR} to {MAXYEAR}, got {number}")
    return number


@dataclass(frozen=True, init=False, repr=False, match_args=False)
class RecurringHoliday:
    """A holiday that comes back every year.

    Create one with a class method. In each, ``weekday`` is 0 for Monday to 6
    for Sunday, and ``first_year`` and ``last_year`` are the first and last
    years that have the holiday.

    The class methods raise `ValueError` for a month, day, count or offset
    that no year has, a weekday that is not an integer from 0 to 6, or a year
    outside 1 to 9999, and `TypeError` for a number that is not an integer.

    >>> from workclock import HolidayRules, RecurringHoliday
    >>> thanksgiving = RecurringHoliday.nth_weekday(11, 4, 3)
    >>> [str(d) for d in HolidayRules([thanksgiving]).expand(2026).dates]
    ['2026-11-26']
    """

    _kind: str
    _numbers: tuple[int, ...]
    _first_year: int | None
    _last_year: int | None

    def __init__(self) -> None:
        """Raise `TypeError`: the class methods check what they are given."""
        raise TypeError(
            "create a RecurringHoliday with a class method, such as "
            "RecurringHoliday.fixed(12, 25)"
        )

    @classmethod
    def _new(
        cls,
        kind: str,
        numbers: tuple[SupportsIndex, ...],
        first_year: SupportsIndex | None,
        last_year: SupportsIndex | None,
    ) -> RecurringHoliday:
        ints = tuple(map(operator.index, numbers))
        if any(number not in _INT16 for number in ints):
            raise ValueError(f"numbers out of range for {kind}: {ints}")
        first, last = (
            None if year is None else _year(year) for year in (first_year, last_year)
        )
        holiday = cls.__new__(cls)
        object.__setattr__(holiday, "_kind", kind)
        object.__setattr__(holiday, "_numbers", ints)
        object.__setattr__(holiday, "_first_year", first)
        object.__setattr__(holiday, "_last_year", last)
        # Expanding no years only checks the numbers.
        _workclock.expand_holidays([holiday._spec()], "none", [], [])
        return holiday

    @classmethod
    def fixed(
        cls,
        month: SupportsIndex,
        day: SupportsIndex,
        *,
        first_year: SupportsIndex | None = None,
        last_year: SupportsIndex | None = None,
    ) -> RecurringHoliday:
        """Return the same month and day every year.

        29 February is a holiday in leap years only.
        """
        return cls._new("fixed", (month, day), first_year, last_year)

    @classmethod
    def nth_weekday(
        cls,
        month: SupportsIndex,
        n: SupportsIndex,
        weekday: SupportsIndex,
        *,
        first_year: SupportsIndex | None = None,
        last_year: SupportsIndex | None = None,
    ) -> RecurringHoliday:
        """Return the ``n``th ``weekday`` of a month, with ``n`` from 1 to 5.

        A month without a fifth one has no holiday.
        """
        numbers = (month, n, _weekday(weekday))
        return cls._new("nth_weekday", numbers, first_year, last_year)

    @classmethod
    def last_weekday(
        cls,
        month: SupportsIndex,
        weekday: SupportsIndex,
        *,
        first_year: SupportsIndex | None = None,
        last_year: SupportsIndex | None = None,
    ) -> RecurringHoliday:
        """Return the last ``weekday`` of a month."""
        numbers = (month, _weekday(weekday))
        return cls._new("last_weekday", numbers, first_year, last_year)

    @classmethod
    def weekday_before(
        cls,
        month: SupportsIndex,
        day: SupportsIndex,
        weekday: SupportsIndex,
        *,
        first_year: SupportsIndex | None = None,
        last_year: SupportsIndex | None = None,
    ) -> RecurringHoliday:
        """Return the last ``weekday`` before a month and day, never that day."""
        numbers = (month, day, _weekday(weekday))
        return cls._new("weekday_before", numbers, first_year, last_year)

    @classmethod
    def weekday_after(
        cls,
        month: SupportsIndex,
        day: SupportsIndex,
        weekday: SupportsIndex,
        *,
        first_year: SupportsIndex | None = None,
        last_year: SupportsIndex | None = None,
    ) -> RecurringHoliday:
        """Return the first ``weekday`` after a month and day, never that day."""
        numbers = (month, day, _weekday(weekday))
        return cls._new("weekday_after", numbers, first_year, last_year)

    @classmethod
    def easter(
        cls,
        offset: SupportsIndex = 0,
        *,
        first_year: SupportsIndex | None = None,
        last_year: SupportsIndex | None = None,
    ) -> RecurringHoliday:
        """Return the day ``offset`` days after Western Easter Sunday.

        A negative offset counts back: Good Friday is -2 and Easter Monday is
        1. ``offset`` is from -100 to 100.
        """
        return cls._new("easter", (offset,), first_year, last_year)

    @classmethod
    def orthodox_easter(
        cls,
        offset: SupportsIndex = 0,
        *,
        first_year: SupportsIndex | None = None,
        last_year: SupportsIndex | None = None,
    ) -> RecurringHoliday:
        """Return the day ``offset`` days after Orthodox Easter Sunday.

        A negative offset counts back. ``offset`` is from -100 to 100.
        """
        return cls._new("orthodox_easter", (offset,), first_year, last_year)

    def __repr__(self) -> str:
        args = [str(number) for number in self._numbers]
        if self._first_year is not None:
            args.append(f"first_year={self._first_year}")
        if self._last_year is not None:
            args.append(f"last_year={self._last_year}")
        return f"RecurringHoliday.{self._kind}({', '.join(args)})"

    def _spec(self) -> _RecurringSpec:
        return (self._kind, list(self._numbers), self._first_year, self._last_year)


@dataclass(frozen=True, init=False)
class HolidayRules:
    """Recurring holidays, and where those on a weekend are observed.

    `expand` turns them into `Holidays` for the years a schedule needs.
    ``observed`` is described on `Observed`, and ``weekend`` is the days that
    count as the weekend, where 0 is Monday.

    Raises `TypeError` if ``holidays`` holds anything but `RecurringHoliday`
    objects, and `ValueError` for another ``observed``, or if ``weekend``
    holds anything but integers from 0 to 6 or is all seven days.

    >>> from workclock import HolidayRules, RecurringHoliday
    >>> christmas = [RecurringHoliday.fixed(12, 25), RecurringHoliday.fixed(12, 26)]
    >>> rules = HolidayRules(christmas, observed="next")
    >>> [str(d) for d in sorted(rules.expand(2021).dates)]
    ['2021-12-27', '2021-12-28']
    """

    holidays: tuple[RecurringHoliday, ...]
    observed: Observed
    weekend: frozenset[int]

    def __init__(
        self,
        holidays: Iterable[RecurringHoliday],
        *,
        observed: Observed = "none",
        weekend: Iterable[SupportsIndex] = (5, 6),
    ) -> None:
        holidays = tuple(holidays)
        for holiday in holidays:
            if not isinstance(holiday, RecurringHoliday):
                raise TypeError(f"expected a RecurringHoliday, got {holiday!r}")
        if observed not in get_args(Observed):
            raise ValueError(
                f"observed must be one of {', '.join(map(repr, get_args(Observed)))}, "
                f"got {observed!r}"
            )
        object.__setattr__(self, "holidays", holidays)
        object.__setattr__(self, "observed", observed)
        object.__setattr__(self, "weekend", frozenset(map(_weekday, weekend)))
        self._dates([])

    def expand(
        self,
        years: SupportsIndex | Iterable[SupportsIndex],
        *,
        time_zone: str | tzinfo | None = None,
    ) -> Holidays:
        """Return the `Holidays` whose dates, once observed, fall in ``years``.

        ``years`` is one year or several, such as ``range(2026, 2031)``. It
        holds every year to include, so ``[2026, 2030]`` means only those two;
        the ``years`` of a schedule document is a ``[first, last]`` pair
        instead. The years next to each one are worked out too, so a holiday observed
        across New Year is included in the year it is observed in.
        ``time_zone`` is that of the `Holidays`. Each date extends the search
        bound of a schedule by seven days, so expand only the years it needs.

        Raises `ValueError` for a year outside 1 to 9999, and `TypeError` for
        one that is not an integer or a ``time_zone`` without an IANA name.

        >>> from datetime import time
        >>> from workclock import HolidayRules, RecurringHoliday, Schedule, WorkDay
        >>> christmas = HolidayRules([RecurringHoliday.fixed(12, 25)])
        >>> office = Schedule(
        ...     [WorkDay(time(9), time(17)), christmas.expand(range(2026, 2031))]
        ... )
        >>> office.is_business_day(date(2028, 12, 25))
        False
        """
        given = years if isinstance(years, Iterable) else [years]
        return Holidays(
            self._dates([_year(year) for year in given]), time_zone=time_zone
        )

    def _dates(self, years: list[int]) -> list[date]:
        specs = [holiday._spec() for holiday in self.holidays]
        dates = _workclock.expand_holidays(
            specs, self.observed, sorted(self.weekend), years
        )
        return [date(*parts) for parts in dates]
