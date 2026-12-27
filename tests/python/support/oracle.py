# SPDX-FileCopyrightText: 2026 Karthik P
# SPDX-License-Identifier: MIT

"""Brute-force reference implementation of DESIGN.md.

It decides for every minute separately whether that minute is working time,
and never builds or merges intervals. That makes it slow but easy to check
against the spec by reading. Most operations assume whole minutes.
`between` uses whole seconds or milliseconds for finer inputs, and `add` and
`sub` use milliseconds for amounts that are not whole minutes. Change searches
allow sub-minute queries on minute-aligned rules.
"""

from collections.abc import Callable
from datetime import UTC, date, datetime, time, timedelta
from itertools import chain
from typing import Literal
from zoneinfo import ZoneInfo, ZoneInfoNotFoundError

from support.fixture import RuleSpec, ScheduleSpec, SpecialDaySpec

ErrorKind = Literal["no_working_time", "out_of_range", "unknown_zone"]
Block = tuple[datetime, datetime]

ZERO = timedelta(0)
MINUTE = timedelta(minutes=1)
MILLISECOND = timedelta(milliseconds=1)
DAY = timedelta(days=1)
WEEKDAYS = ["mon", "tue", "wed", "thu", "fri", "sat", "sun"]
# The engine's range ends at jiff's last instant. Python's starts much later
# than jiff's, and a day's margin keeps every local date representable.
FIRST = datetime(1, 1, 2, tzinfo=UTC)
LAST = datetime(9999, 12, 30, 22, tzinfo=UTC)
PY_MIN = datetime.min.replace(tzinfo=UTC)
PY_MAX = datetime.max.replace(tzinfo=UTC)


class OracleError(Exception):
    def __init__(self, kind: ErrorKind) -> None:
        super().__init__(kind)
        self.kind: ErrorKind = kind


class Oracle:
    def __init__(
        self,
        workdays: list["Rule"],
        breaks: list["Rule"],
        holidays: list["Holidays"],
        special_days: list["SpecialDay"],
        tz: ZoneInfo,
    ) -> None:
        # The schedule's zone, in which dates are read from instants.
        self.tz = tz
        self.workdays = workdays
        self.breaks = breaks
        self.holidays = holidays
        self.special_days = special_days
        holiday_dates = sum(len(h.dates) for h in holidays)
        special_dates = len({d for s in special_days for d in s.dates})
        self.search_limit = timedelta(days=366 + 7 * (holiday_dates + special_dates))

    @classmethod
    def build(cls, spec: ScheduleSpec) -> "Oracle":
        def tz(name: str | None) -> ZoneInfo:
            return zone(spec.zone if name is None else name)

        default = tz(None)
        holidays = [Holidays(h.all_dates(), tz(h.zone)) for h in spec.holidays]
        special_days = [SpecialDay(s, tz(s.zone)) for s in spec.specialdays]
        special_dates = frozenset(d for s in special_days for d in s.dates)
        breaks = [Rule(r, tz(r.zone)) for r in spec.breaks]

        # Like holidays, special days take no part in the check: their blocks do
        # not count, and the shifts they replace still do.
        check = cls(
            [Rule(r, tz(r.zone)) for r in spec.workdays], breaks, [], [], default
        )
        window_start = datetime(2001, 1, 1, tzinfo=UTC)
        m = window_start
        while m < window_start + 14 * DAY:
            if check._available(m) and not check._on_break(m):
                workdays = [Rule(r, tz(r.zone), special_dates) for r in spec.workdays]
                return cls(workdays, breaks, holidays, special_days, default)
            m += MINUTE
        raise OracleError("no_working_time")

    def is_working(self, t: datetime) -> bool:
        """Whether `t` is working time."""
        return (
            self._available(t)
            and not self._on_break(t)
            and not any(h.contains(t) for h in self.holidays)
        )

    def between(self, a: datetime, b: datetime) -> timedelta:
        if b < a:
            return -self.between(b, a)
        m = a.astimezone(UTC)
        b = b.astimezone(UTC)
        shifts = chain(self.workdays, self.breaks, self.special_days)
        tick = MINUTE
        if m.microsecond or b.microsecond:
            tick = MILLISECOND
        elif (
            m.second or b.second or any(r.start.second or r.end.second for r in shifts)
        ):
            tick = timedelta(seconds=1)
        total = ZERO
        while m < b:
            if self.is_working(m):
                total += tick
            m += tick
        return total

    def add(self, t: datetime, d: timedelta) -> datetime:
        if d < ZERO:
            return self.sub(t, -d)
        tick = walk_tick(d)
        left = d
        idle = ZERO
        x = t.astimezone(UTC)
        while left > ZERO:
            next_ = step(x, tick)
            if self.is_working(x):
                left -= tick
                idle = ZERO
            else:
                idle += tick
                if idle > self.search_limit:
                    raise OracleError("no_working_time")
            x = next_
        return x

    def sub(self, t: datetime, d: timedelta) -> datetime:
        if d < ZERO:
            return self.add(t, -d)
        tick = walk_tick(d)
        left = d
        idle = ZERO
        x = t.astimezone(UTC)
        while left > ZERO:
            prev = step(x, -tick)
            if self.is_working(prev):
                left -= tick
                idle = ZERO
            else:
                idle += tick
                if idle > self.search_limit:
                    raise OracleError("no_working_time")
            x = prev
        return x

    def next_period(self, t: datetime) -> Block:
        t = t.astimezone(UTC)
        start = t
        while not self.is_working(start):
            start = step(start, MINUTE)
            if start - t > self.search_limit:
                raise OracleError("no_working_time")
        end = start
        while (
            end - start < self.search_limit
            and end + MINUTE <= LAST
            and self.is_working(end)
        ):
            end += MINUTE
        return start, end

    def previous_period(self, t: datetime) -> Block:
        t = t.astimezone(UTC)
        end = t
        while not self.is_working(step(end, -MINUTE)):
            end -= MINUTE
            if t - end > self.search_limit:
                raise OracleError("no_working_time")
        start = end
        while (
            end - start < self.search_limit
            and start - MINUTE >= FIRST
            and self.is_working(start - MINUTE)
        ):
            start -= MINUTE
        return start, end

    def next_change(self, t: datetime) -> datetime | None:
        """The first minute after ``t`` whose status differs from the one before."""
        t = t.astimezone(UTC)
        x = t.replace(second=0, microsecond=0) + MINUTE
        previous = self.is_working(t)
        while x - t <= self.search_limit and x <= LAST:
            working = self.is_working(x)
            if working != previous:
                return x
            previous = working
            x += MINUTE
        return None

    def previous_change(self, t: datetime) -> datetime | None:
        """The last minute up to ``t`` whose status differs from the one before."""
        t = t.astimezone(UTC)
        x = t.replace(second=0, microsecond=0)
        while t - x <= self.search_limit and x - MINUTE >= FIRST:
            if self.is_working(x - MINUTE) != self.is_working(x):
                return x
            x -= MINUTE
        return None

    def periods(self, a: datetime, b: datetime) -> list[Block]:
        """The maximal runs of working minutes inside ``[a, b)``."""
        periods: list[Block] = []
        m, b = a.astimezone(UTC), b.astimezone(UTC)
        while m < b:
            if self.is_working(m):
                if periods and periods[-1][1] == m:
                    periods[-1] = (periods[-1][0], m + MINUTE)
                else:
                    periods.append((m, m + MINUTE))
            m += MINUTE
        return periods

    def hours_on(self, day: date) -> list[Block]:
        """The runs of working minutes inside the shifts whose date is `day`."""
        shifts: list[Shifts] = [*self.workdays, *self.special_days]
        blocks = [s.shift(day) for s in shifts if s.on(day)]
        periods: list[Block] = []
        if not blocks:
            return periods
        m = min(start for start, _ in blocks)
        end = max(end for _, end in blocks)
        while m < end:
            if (
                any(start <= m < end for start, end in blocks)
                and not self._on_break(m)
                and not any(h.contains(m) for h in self.holidays)
            ):
                if periods and periods[-1][1] == m:
                    periods[-1] = (periods[-1][0], m + MINUTE)
                else:
                    periods.append((m, m + MINUTE))
            m += MINUTE
        return periods

    def is_business_day(self, day: date) -> bool:
        return bool(self.hours_on(day))

    def business_days(self, a: date, b: date) -> int:
        """Counts the business days in `[a, b)` one date at a time."""
        if b < a:
            return -self.business_days(b, a)
        count = 0
        d = a
        while d < b:
            count += self.is_business_day(d)
            d += DAY
        return count

    def add_business_days(self, day: date, n: int, roll: str = "following") -> date:
        """Steps one date at a time, giving up after more consecutive dates
        without a business day than the search bound has days.
        """
        if n == 0:
            return self._roll(day, roll)
        by = DAY if n > 0 else -DAY
        left = abs(n)
        idle = 0
        d = day
        while left:
            try:
                d += by
            except OverflowError:
                raise OracleError("out_of_range") from None
            if self.is_business_day(d):
                left -= 1
                idle = 0
            else:
                idle += 1
                if idle > self.search_limit.days:
                    raise OracleError("no_working_time")
        return d

    def business_date_of(self, t: datetime, cutoff: time | None) -> date:
        local = t.astimezone(self.tz)
        day = local.date()
        if cutoff is not None and local.time() >= cutoff:
            try:
                day += DAY
            except OverflowError:
                raise OracleError("out_of_range") from None
        return self._roll(day, "following")

    def _roll(self, day: date, roll: str) -> date:
        def following() -> date:
            return day if self.is_business_day(day) else self.add_business_days(day, 1)

        def preceding() -> date:
            return day if self.is_business_day(day) else self.add_business_days(day, -1)

        def same_month(first: Callable[[], date]) -> date | None:
            try:
                d = first()
            except OracleError:
                return None
            return d if (d.year, d.month) == (day.year, day.month) else None

        if roll == "following":
            return following()
        if roll == "preceding":
            return preceding()
        if roll == "modified_following":
            return same_month(following) or preceding()
        assert roll == "modified_preceding", roll
        return same_month(preceding) or following()

    def _available(self, t: datetime) -> bool:
        """Workday shifts that do not start on a special date, and special days."""
        return any(r.contains(t) for r in self.workdays) or any(
            s.contains(t) for s in self.special_days
        )

    def _on_break(self, t: datetime) -> bool:
        return any(r.contains(t) for r in self.breaks)


class Blocks:
    """Blocks of one rule, looked up by the local date of an instant.

    The blocks near each local date are resolved once and cached, because the
    oracle asks about every minute of that date.
    """

    def __init__(self, tz: ZoneInfo) -> None:
        self.tz = tz
        self._near: dict[date, list[Block]] = {}

    def contains(self, t: datetime) -> bool:
        today = t.astimezone(self.tz).date()
        blocks = self._near.get(today)
        if blocks is None:
            blocks = self._near[today] = self.blocks_near(today)
        for start, end in blocks:
            if start <= t < end:
                return True
        return False

    def blocks_near(self, today: date) -> list[Block]:
        raise NotImplementedError


class Shifts(Blocks):
    """Shifts from `start` to `end` on the local dates for which `on` holds."""

    def __init__(self, start: str, end: str, tz: ZoneInfo) -> None:
        super().__init__(tz)
        self.start = time.fromisoformat(start)
        self.end = time.fromisoformat(end)

    def on(self, day: date) -> bool:
        raise NotImplementedError

    def shift(self, day: date) -> Block:
        overnight = self.end <= self.start
        return resolve(day, self.start, self.tz), resolve(
            day, self.end, self.tz, overnight
        )

    def blocks_near(self, today: date) -> list[Block]:
        """A shift belongs to the date it starts on and nominally ends on the
        next date. A zone gap of up to 24 hours (Pacific/Apia skipped
        2011-12-30) can move that end one date later, so `t` can fall in the
        shift of its own local date or of either of the two days before.
        """
        return [
            self.shift(d) for d in dates_around(today, before=2, after=0) if self.on(d)
        ]


class Rule(Shifts):
    """A WorkDay or a Break, without the shifts that start on one of `skip`."""

    def __init__(
        self, spec: RuleSpec, tz: ZoneInfo, skip: frozenset[date] = frozenset()
    ) -> None:
        super().__init__(spec.start, spec.end, tz)
        self.days = {WEEKDAYS.index(d) for d in spec.days}
        self.skip = skip

    def on(self, day: date) -> bool:
        return day.weekday() in self.days and day not in self.skip


class SpecialDay(Shifts):
    def __init__(self, spec: SpecialDaySpec, tz: ZoneInfo) -> None:
        super().__init__(spec.start, spec.end, tz)
        self.dates = spec.all_dates()

    def on(self, day: date) -> bool:
        return day in self.dates


class Holidays(Blocks):
    def __init__(self, dates: set[date], tz: ZoneInfo) -> None:
        super().__init__(tz)
        self.dates = dates

    def blocks_near(self, today: date) -> list[Block]:
        """A holiday is `[00:00 on its date, 00:00 on the next date)`. Around DST
        transitions that block can reach into a neighbouring local date, so the
        dates either side are checked too.
        """
        return [
            (resolve(d, time(0), self.tz), resolve(d, time(0), self.tz, True))
            for d in dates_around(today, before=1, after=1)
            if d in self.dates
        ]


def zone(name: str) -> ZoneInfo:
    try:
        return ZoneInfo(name)
    except (ZoneInfoNotFoundError, ValueError):
        raise OracleError("unknown_zone") from None


def resolve(day: date, at: time, tz: ZoneInfo, next_day: bool = False) -> datetime:
    """Wall-clock time to instant with the "compatible" policy from DESIGN.md.

    With `fold=0`, zoneinfo gives a time in a gap the offset from before the
    gap, which moves it forward by the gap's length, and a repeated time its
    first occurrence. Times past either end of Python's range saturate to that
    end.
    """
    try:
        local = datetime.combine(day + (DAY if next_day else ZERO), at, tzinfo=tz)
        return local.astimezone(UTC)
    except OverflowError:
        return PY_MIN if day.year == 1 else PY_MAX


def dates_around(today: date, before: int, after: int) -> list[date]:
    """`today` and its neighbours, skipping dates Python cannot represent."""
    n = today.toordinal()
    last = date.max.toordinal()
    return [
        date.fromordinal(k) for k in range(n - before, n + after + 1) if 1 <= k <= last
    ]


def walk_tick(d: timedelta) -> timedelta:
    """How finely `add` and `sub` walk to work off ``d`` exactly."""
    return MILLISECOND if d % MINUTE else MINUTE


def step(x: datetime, by: timedelta) -> datetime:
    y = x + by
    if not FIRST <= y <= LAST:
        raise OracleError("out_of_range")
    return y
