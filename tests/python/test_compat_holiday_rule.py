# SPDX-FileCopyrightText: 2026 Karthik P
# SPDX-License-Identifier: MIT

"""compat.HolidayRule on its own, against whole local days counted directly.

businesstimedelta 1.0.1 cannot be the reference here: subtracting across
more than one holiday lands on the wrong one.
"""

from __future__ import annotations

import datetime
from collections.abc import Callable
from typing import Any
from zoneinfo import ZoneInfo

import pytest
from hypothesis import example, given
from hypothesis import strategies as st
from workclock import NoWorkingTimeError, compat

UTC = datetime.UTC
FIRST = datetime.date(2026, 1, 1)
# New York changes to summer time on 2026-03-08, a 23-hour day.
ZONES = ["UTC", "Asia/Kolkata", "America/New_York"]

Span = tuple[datetime.datetime, datetime.datetime]


def days(dates: list[datetime.date], zone: str) -> list[Span]:
    """Each holiday as the instants of its local midnights, in order."""
    tz = ZoneInfo(zone)

    def midnight(d: datetime.date) -> datetime.datetime:
        return datetime.datetime(d.year, d.month, d.day, tzinfo=tz).astimezone(UTC)

    return [(midnight(d), midnight(d + datetime.timedelta(1))) for d in dates]


def ref_next(spans: list[Span], t: datetime.datetime) -> Span:
    for start, end in spans:
        if end > t:
            return max(start, t), end
    raise NoWorkingTimeError


def ref_previous(spans: list[Span], t: datetime.datetime) -> Span:
    for start, end in reversed(spans):
        if start < t:
            return start, min(end, t)
    raise NoWorkingTimeError


def ref_add(
    spans: list[Span], t: datetime.datetime, d: datetime.timedelta
) -> datetime.datetime:
    if not d:
        return ref_next(spans, t)[0]
    for start, end in spans:
        start = max(start, t)
        if end <= start:
            continue
        if end - start >= d:
            return start + d
        d -= end - start
    raise NoWorkingTimeError


def ref_sub(
    spans: list[Span], t: datetime.datetime, d: datetime.timedelta
) -> datetime.datetime:
    if not d:
        return ref_previous(spans, t)[1]
    for start, end in reversed(spans):
        end = min(end, t)
        if end <= start:
            continue
        if end - start >= d:
            return end - d
        d -= end - start
    raise NoWorkingTimeError


def outcome(f: Callable[..., Any], *args: object) -> object:
    """The result of ``f`` with the zone of each datetime, or the error type."""
    try:
        result = f(*args)
    except NoWorkingTimeError:
        return NoWorkingTimeError
    values = result if isinstance(result, tuple) else (result,)
    return [(value, value.tzinfo) for value in values]


def local(spans: object, zone: datetime.tzinfo) -> object:
    """``outcome`` of a reference result, in ``zone`` as compat returns it."""
    if not isinstance(spans, list):
        return spans
    return [(value, zone) for value, _ in spans]


holiday_dates = st.lists(
    st.integers(0, 90).map(lambda n: FIRST + datetime.timedelta(n)),
    min_size=1,
    max_size=6,
    unique=True,
)
instants = st.integers(-10 * 24 * 60, 100 * 24 * 60).map(
    lambda m: datetime.datetime(2026, 1, 1, tzinfo=UTC) + datetime.timedelta(minutes=m)
)
amounts = st.integers(0, 150 * 60).map(lambda m: datetime.timedelta(minutes=m))


TOKYO = ZoneInfo("Asia/Tokyo")


@given(holiday_dates, st.sampled_from(ZONES), instants, instants, amounts)
# At a holiday's start, `previous` returns the one before it.
@example(
    [FIRST, FIRST + datetime.timedelta(3)],
    "UTC",
    *[datetime.datetime(2026, 1, 4, tzinfo=UTC)] * 2,
    datetime.timedelta(hours=24),
)
# Exactly one holiday's length from its start ends there, not at the next.
@example(
    [FIRST, FIRST + datetime.timedelta(3)],
    "UTC",
    *[datetime.datetime(2026, 1, 1, tzinfo=UTC)] * 2,
    datetime.timedelta(hours=24),
)
# Subtracting crosses two holidays; the difference is not whole days.
@example(
    [FIRST, FIRST + datetime.timedelta(3)],
    "UTC",
    datetime.datetime(2026, 1, 10, tzinfo=UTC),
    datetime.datetime(2026, 1, 1, 6, tzinfo=UTC),
    datetime.timedelta(hours=30),
)
def test_holiday_rule_alone_counts_whole_local_days(
    dates: list[datetime.date],
    zone: str,
    t: datetime.datetime,
    u: datetime.datetime,
    d: datetime.timedelta,
) -> None:
    rule = compat.HolidayRule(dates, tz=ZoneInfo(zone))
    spans = days(sorted(dates), zone)
    t, u = t.astimezone(TOKYO), u.astimezone(TOKYO)
    for name in ("next", "previous"):
        expected = outcome(globals()[f"ref_{name}"], spans, t)
        assert outcome(getattr(rule, name), t) == local(expected, TOKYO)
    total = sum(
        (
            max(min(e, max(t, u)) - max(s, min(t, u)), datetime.timedelta())
            for s, e in spans
        ),
        datetime.timedelta(),
    )
    difference = rule.difference(t, u)
    assert difference.timedelta == total
    assert difference.rule is rule
    delta = compat.BusinessTimeDelta(rule, timedelta=d)
    assert outcome(lambda: t + delta) == local(outcome(ref_add, spans, t, d), TOKYO)
    assert outcome(lambda: t - delta) == local(outcome(ref_sub, spans, t, d), TOKYO)


def test_holiday_rule_alone_raises_past_its_last_holiday() -> None:
    rule = compat.HolidayRule([FIRST], tz=ZoneInfo("UTC"))
    hour = compat.BusinessTimeDelta(rule, hours=1)
    end = datetime.datetime(2026, 1, 2, tzinfo=UTC)
    with pytest.raises(NoWorkingTimeError):
        end + hour
    with pytest.raises(NoWorkingTimeError):
        datetime.datetime(2026, 1, 1, tzinfo=UTC) - hour
