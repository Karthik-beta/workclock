# SPDX-FileCopyrightText: 2026 Karthik P
# SPDX-License-Identifier: MIT

"""Fuzzes the Python binding: arbitrary arguments to every public entry point.

Each argument is either a plausible value over the whole supported range or
junk of the wrong type. Whatever comes in, a call returns or raises one of
the documented exceptions; anything else, such as a `SystemError` or a crash
in the extension, fails the test.
"""

from __future__ import annotations

from collections.abc import Callable
from datetime import datetime, time, timedelta, timezone, tzinfo
from itertools import islice
from typing import Any
from zoneinfo import ZoneInfo

import numpy as np
from hypothesis import event, given
from hypothesis import strategies as st
from workclock import Break, Holidays, Schedule, SpecialDay, WorkclockError, WorkDay

DOCUMENTED = (TypeError, ValueError, WorkclockError)

junk = st.one_of(
    st.none(),
    st.booleans(),
    st.integers(),
    st.floats(),
    st.text(max_size=12),
    st.binary(max_size=8),
    st.lists(st.integers(), max_size=3),
    st.dictionaries(st.text(max_size=3), st.integers(), max_size=2),
)
offsets = st.integers(-1439, 1439).map(lambda m: timezone(timedelta(minutes=m)))
tzinfos: st.SearchStrategy[tzinfo | None] = st.one_of(
    st.none(),
    offsets,
    st.sampled_from([ZoneInfo(z) for z in ("Europe/London", "Pacific/Apia")]),
)
zones = st.one_of(
    st.none(),
    offsets,
    st.text(max_size=24),
    st.sampled_from(
        ["UTC", "america/new_york", "Etc/GMT+14", "Australia/Lord_Howe", "../etc"]
    ),
)
# Mostly 1900 to 2200, where calls are quick, and now and then any year.
datetimes = st.one_of(
    st.builds(
        lambda d, tz: d.replace(tzinfo=tz),
        st.datetimes(datetime(1900, 1, 1), datetime(2200, 1, 1)),
        tzinfos,
    ),
    st.datetimes(timezones=tzinfos),
)
dates = st.dates()
times = st.times(timezones=st.one_of(st.none(), offsets))
ints = st.integers(-(2**70), 2**70)
datetime64s = st.lists(st.integers(-(2**63), 2**63 - 1), max_size=3).map(
    lambda xs: np.array(xs, dtype=np.int64).view("datetime64[us]")
)


def maybe(strategy: st.SearchStrategy[Any]) -> st.SearchStrategy[Any]:
    """Mostly ``strategy``, and now and then junk."""
    return st.one_of(strategy, strategy, strategy, junk)


def sequences(strategy: st.SearchStrategy[Any]) -> st.SearchStrategy[Any]:
    return st.one_of(st.lists(maybe(strategy), max_size=3), datetime64s, junk)


def attempt(f: Callable[..., object], *args: object, **kwargs: object) -> object:
    try:
        return f(*args, **kwargs)
    except DOCUMENTED:
        return None


weekdays = maybe(st.lists(st.integers(-2, 9), max_size=8))
date_lists = maybe(st.lists(maybe(dates), max_size=4))
# Each rule is built in the test, since building one may raise.
rules = st.one_of(
    st.tuples(st.sampled_from([WorkDay, Break]), maybe(times), maybe(times))
    .flatmap(lambda t: st.tuples(st.just(t), weekdays, maybe(zones)))
    .map(lambda t: lambda: t[0][0](t[0][1], t[0][2], t[1], time_zone=t[2])),
    st.tuples(date_lists, maybe(zones)).map(
        lambda t: lambda: Holidays(t[0], time_zone=t[1])
    ),
    st.tuples(maybe(times), maybe(times), date_lists, maybe(zones)).map(
        lambda t: lambda: SpecialDay(t[0], t[1], t[2], time_zone=t[3])
    ),
)


def calls(schedule: Schedule) -> st.SearchStrategy[Callable[[], Any]]:
    dt, d = maybe(datetimes), maybe(dates)
    return st.one_of(
        st.tuples(dt, dt).map(lambda a: lambda: schedule.between(*a)),
        st.tuples(dt, maybe(st.timedeltas()), maybe(st.floats())).map(
            lambda a: lambda: schedule.add(a[0], a[1])
        ),
        st.tuples(dt, maybe(st.floats()), maybe(st.floats())).map(
            lambda a: lambda: schedule.sub(a[0], hours=a[1], minutes=a[2])
        ),
        dt.map(lambda a: lambda: schedule.next_period(a)),
        dt.map(lambda a: lambda: schedule.previous_period(a)),
        dt.map(lambda a: lambda: schedule.is_working(a)),
        dt.map(lambda a: lambda: schedule.status(a)),
        dt.map(lambda a: lambda: schedule.next_change(a)),
        dt.map(lambda a: lambda: schedule.previous_change(a)),
        st.tuples(dt, dt).map(lambda a: lambda: schedule.periods(*a)),
        st.tuples(dt, dt).map(
            lambda a: lambda: list(islice(schedule.iter_periods(*a), 50))
        ),
        d.map(lambda a: lambda: schedule.hours_on(a)),
        d.map(lambda a: lambda: schedule.is_business_day(a)),
        st.tuples(d, d).map(lambda a: lambda: schedule.business_days(*a)),
        st.tuples(d, maybe(ints), maybe(st.sampled_from(["following", "x"]))).map(
            lambda a: lambda: schedule.add_business_days(a[0], a[1], roll=a[2])
        ),
        st.tuples(dt, maybe(st.one_of(st.none(), times))).map(
            lambda a: lambda: schedule.business_date_of(a[0], cutoff=a[1])
        ),
        st.tuples(sequences(datetimes), sequences(datetimes)).map(
            lambda a: lambda: schedule.between_many(*a)
        ),
        st.tuples(sequences(datetimes), sequences(st.timedeltas())).map(
            lambda a: lambda: schedule.add_many(*a)
        ),
        st.tuples(sequences(datetimes), sequences(st.timedeltas())).map(
            lambda a: lambda: schedule.sub_many(*a)
        ),
        sequences(datetimes).map(lambda a: lambda: schedule.status_many(a)),
        sequences(datetimes).map(lambda a: lambda: schedule.next_change_many(a)),
        sequences(datetimes).map(lambda a: lambda: schedule.previous_change_many(a)),
        sequences(dates).map(lambda a: lambda: schedule.is_business_day_many(a)),
        st.tuples(sequences(dates), sequences(dates)).map(
            lambda a: lambda: schedule.business_days_many(*a)
        ),
        st.tuples(sequences(dates), st.one_of(maybe(ints), sequences(ints))).map(
            lambda a: lambda: schedule.add_business_days_many(*a)
        ),
    )


real_zones = st.sampled_from([None, "UTC", "Europe/London", "Pacific/Apia"])


@given(st.lists(rules, max_size=5), st.one_of(real_zones, maybe(zones)), st.data())
def test_any_input_raises_only_documented_errors(
    makers: list[Callable[[], object]], zone: object, data: st.DataObject
) -> None:
    # An ordinary workday, so that most schedules build and the calls run.
    built: list[object] = [WorkDay(time(9), time(17))]
    built += [rule for rule in map(attempt, makers) if rule is not None]
    schedule = attempt(Schedule, built, time_zone=zone)
    event(f"schedule built: {isinstance(schedule, Schedule)}")
    if not isinstance(schedule, Schedule):
        return
    for call in data.draw(st.lists(calls(schedule), min_size=1, max_size=8)):
        attempt(call)
