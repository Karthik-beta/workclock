# SPDX-FileCopyrightText: 2026 Karthik P
# SPDX-License-Identifier: MIT

from __future__ import annotations

import sys
import sysconfig
from collections.abc import Callable
from concurrent.futures import ThreadPoolExecutor
from datetime import UTC, date, datetime, time, timedelta
from threading import Barrier

from workclock import Break, CombinedSchedule, Holidays, Schedule, WorkDay, compat


def assert_matches_serial(
    serial: Callable[[int], object], concurrent: Callable[[int], object]
) -> None:
    if sys.version_info >= (3, 13) and sysconfig.get_config_var("Py_GIL_DISABLED"):
        assert not sys._is_gil_enabled(), "the free-threaded run must keep the GIL off"

    expected = [serial(day) for day in range(4)]
    workers = 8
    ready = Barrier(workers, timeout=30)

    def check() -> None:
        ready.wait()
        for _ in range(16):
            for day, result in enumerate(expected):
                assert concurrent(day) == result

    with ThreadPoolExecutor(max_workers=workers) as pool:
        futures = [pool.submit(check) for _ in range(workers)]
        for future in futures:
            future.result()


def working_time_results(
    schedule: Schedule | CombinedSchedule, start: datetime, end: datetime
) -> dict[str, object]:
    hour = timedelta(hours=1)
    return {
        "between": schedule.between(start, end),
        "add": schedule.add(start, hour),
        "sub": schedule.sub(start, hour),
        "next_period": schedule.next_period(start),
        "previous_period": schedule.previous_period(start),
        "is_working": schedule.is_working(start),
        "status": schedule.status(start),
        "next_change": schedule.next_change(start),
        "previous_change": schedule.previous_change(start),
        "periods": schedule.periods(start, end),
        "iter_periods": list(schedule.iter_periods(start, end)),
        "between_many": schedule.between_many([start, end], [end, start]),
        "add_many": schedule.add_many([start, end], hour),
        "sub_many": schedule.sub_many([start, end], hour),
        "status_many": schedule.status_many([start, end]),
        "next_change_many": schedule.next_change_many([start, end]),
        "previous_change_many": schedule.previous_change_many([start, end]),
    }


def test_shared_schedules_match_serial() -> None:
    office = Schedule(
        [
            WorkDay(time(9), time(17)),
            Break(time(12), time(13)),
            Holidays([date(2026, 1, 7)]),
        ],
        time_zone="America/New_York",
    )
    late = Schedule([WorkDay(time(12), time(18))], time_zone="America/New_York")
    overlap = office & late

    def run(day: int) -> dict[str, object]:
        start = datetime(2026, 1, 5 + day, 16 + day, tzinfo=UTC)
        end = start + timedelta(days=2)
        first, last = start.date(), end.date()
        dates = [first, last]
        return {
            "office": working_time_results(office, start, end),
            "overlap": working_time_results(overlap, start, end),
            "intersection": (office & late).between(start, end),
            "union": (office | late).between(start, end),
            "difference": (office - late).between(start, end),
            "hours_on": office.hours_on(first),
            "is_business_day": office.is_business_day(first),
            "business_days": office.business_days(first, last),
            "add_business_days": office.add_business_days(first, 1),
            "business_date_of": office.business_date_of(start, cutoff=time(12)),
            "is_business_day_many": office.is_business_day_many(dates),
            "business_days_many": office.business_days_many(dates, [last, first]),
            "add_business_days_many": office.add_business_days_many(dates, [1, -1]),
        }

    assert_matches_serial(run, run)


def make_compat_rules() -> tuple[compat.Rule, ...]:
    workday = compat.WorkDayRule()
    lunch = compat.LunchTimeRule()
    holidays = compat.HolidayRule([date(2026, 1, day) for day in (2, 7, 12)])
    return workday, lunch, holidays, compat.Rules([workday, lunch, holidays])


def compat_results(rules: tuple[compat.Rule, ...], day: int) -> dict[str, object]:
    start = datetime(2026, 1, 5 + day, 10 + day, tzinfo=UTC)
    end = start + timedelta(days=2)
    results: dict[str, object] = {}
    for rule in rules:
        hour = compat.BusinessTimeDelta(rule, hours=1)
        results[type(rule).__name__] = {
            "next": rule.next(start),
            "previous": rule.previous(start),
            "difference": rule.difference(start, end).timedelta,
            "add": start + hour,
            "sub": start - hour,
        }
    return results


def test_shared_compat_rules_match_serial() -> None:
    serial_rules = make_compat_rules()
    shared_rules = make_compat_rules()
    # The serial baseline leaves the shared rules' lazy caches cold.
    assert_matches_serial(
        lambda day: compat_results(serial_rules, day),
        lambda day: compat_results(shared_rules, day),
    )
