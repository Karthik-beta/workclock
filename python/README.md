# workclock

[![CI](https://github.com/Karthik-beta/workclock/actions/workflows/ci.yml/badge.svg)](https://github.com/Karthik-beta/workclock/actions/workflows/ci.yml)
[![PyPI](https://img.shields.io/pypi/v/workclock.svg)](https://pypi.org/project/workclock/)
[![Python versions](https://img.shields.io/pypi/pyversions/workclock.svg)](https://pypi.org/project/workclock/)
[![Typed](https://img.shields.io/badge/typing-typed-blue.svg)](https://workclock.karthik.nz/docs/reference/python/)
[![License: MIT](https://img.shields.io/pypi/l/workclock.svg)](https://github.com/Karthik-beta/workclock/blob/main/LICENSE)

Fast, correct business-time arithmetic (working hours, SLAs, shifts) for
Python, with a Rust core — a maintained replacement for
[businesstimedelta](https://pypi.org/project/businesstimedelta/), with a
compatibility layer for existing code.

[Documentation](https://workclock.karthik.nz/docs/) ·
[Python reference](https://workclock.karthik.nz/docs/reference/python/) ·
[Playground](https://workclock.karthik.nz/playground/) ·
[Migrating from businesstimedelta](https://workclock.karthik.nz/docs/guides/migrating-from-businesstimedelta/)

> **Status:** pre-1.0; the API may still change in a minor release.

## Install

```sh
pip install workclock
uv add workclock
```

Requires CPython 3.11 or later. The wheels use the stable ABI, two per
platform: an abi3 wheel for CPython 3.11 and later, and an abi3t wheel that
free-threaded CPython 3.15 and later can load, for Linux x86_64 and aarch64
(manylinux and musllinux), macOS x86_64 and arm64, and Windows x64.
Free-threaded CPython 3.14 and other platforms build from the sdist, which
needs a Rust toolchain.

The wheels bundle the IANA time zone database. They use the system database
when there is one, and the bundled copy otherwise, so they need no `tzdata`
package.

## Quickstart

A support desk in London works 09:00–17:00 on weekdays with a lunch hour,
and is closed on 25 and 28 December 2026. A ticket opened at 16:30 on
Christmas Eve with an 8-hour SLA is due at 09:30 on 30 December.

```python
from datetime import date, datetime, time
from zoneinfo import ZoneInfo

from workclock import Break, Holidays, Schedule, WorkDay

london = ZoneInfo("Europe/London")
support = Schedule(
    [
        WorkDay(time(9), time(17)),  # Monday to Friday by default
        Break(time(12), time(13)),
        Holidays([date(2026, 12, 25), date(2026, 12, 28)]),
    ],
    time_zone=london,
)

opened = datetime(2026, 12, 24, 16, 30, tzinfo=london)
support.add(opened, hours=8)  # 2026-12-30 09:30, London time
support.between(opened, datetime(2026, 12, 29, 11, tzinfo=london))  # 2:30:00
support.next_period(opened)  # (16:30, 17:00) on 24 December
support.is_working(opened)  # True
support.status(opened).closes_at  # 2026-12-24 17:00, London time
support.periods(opened, datetime(2026, 12, 30, tzinfo=london))
# [(16:30, 17:00) on 24 December, (09:00, 12:00) and (13:00, 17:00) on 29 December]
```

Datetimes must be timezone-aware, and results keep the `tzinfo` you pass in.
Zones can be IANA names, `zoneinfo.ZoneInfo`, pytz zones or
`datetime.timezone.utc`. Errors subclass `workclock.WorkclockError` and the
matching built-in exception.

`HolidayRules` makes `Holidays` from holidays that come back every year, such as
Good Friday or the last Monday of May.

`a & b`, `a | b` and `a - b` combine two schedules: the hours both share, the
hours of either, or the hours of `a` outside `b`. Each keeps its own time zone.

### Special days

A `SpecialDay` gives chosen dates other working hours, and replaces the
`WorkDay` shifts that start on those dates. Breaks and holidays still apply.

```python
from datetime import date, datetime, time, timezone

from workclock import Schedule, SpecialDay, WorkDay

office = Schedule(
    [
        WorkDay(time(9), time(17)),
        SpecialDay(time(9), time(13), [date(2026, 12, 24)]),  # Christmas Eve
    ]
)
office.between(
    datetime(2026, 12, 24, tzinfo=timezone.utc),
    datetime(2026, 12, 25, tzinfo=timezone.utc),
)  # 4:00:00
```

### Business days

A business day is a date with a shift of its own that keeps working time
after breaks and holidays, so a night shift counts for the date it starts
on. Dates are `datetime.date` objects.

```python
from datetime import date, datetime, time, timezone

from workclock import Holidays, Schedule, WorkDay

office = Schedule([WorkDay(time(9), time(17)), Holidays([date(2026, 12, 25)])])
office.is_business_day(date(2026, 12, 25))  # False
office.business_days(date(2026, 12, 21), date(2026, 12, 28))  # 4
office.add_business_days(date(2026, 12, 24), 1)  # 2026-12-28
office.add_business_days(date(2026, 1, 31), 0, roll="modified_following")  # 2026-01-30
office.business_date_of(
    datetime(2026, 12, 24, 18, tzinfo=timezone.utc), cutoff=time(17)
)  # 2026-12-28
office.hours_on(date(2026, 12, 24))  # [(09:00, 17:00) on 24 December, UTC]
```

### Batches, NumPy and pandas

`between_many`, `add_many` and `sub_many` take lists of datetimes, or NumPy
`datetime64` and `timedelta64` arrays, and process them in one call.
`status_many`, `next_change_many` and `previous_change_many` take the same
instants. `is_business_day_many`, `business_days_many` and
`add_business_days_many` do the same for lists of dates or `datetime64[D]` arrays.

`between_many`, `add_many` and `sub_many` also take a pandas `Series` of
zone-aware datetimes and return a `Series` with the same index, with a missing
result for a missing value. pandas is not a dependency; see
[pandas columns](https://workclock.karthik.nz/docs/guides/batch-operations/#pandas-columns).
Other array types, such as a pandas `Index`, raise `TypeError`; pass `list(values)`.

With lists:

```python
from datetime import datetime, time, timedelta, timezone

from workclock import Schedule, WorkDay

office = Schedule([WorkDay(time(9), time(17))])
tickets = [datetime(2026, 1, 5, 16, tzinfo=timezone.utc)] * 3
office.add_many(tickets, timedelta(hours=2))  # Tuesday 10:00, three times
```

## Coming from businesstimedelta

Most code written for
[businesstimedelta](https://pypi.org/project/businesstimedelta/) runs
unchanged on workclock's engine:

```python
import datetime

import workclock.compat as businesstimedelta

rule = businesstimedelta.WorkDayRule(datetime.time(9), datetime.time(17))
friday = datetime.datetime(2026, 1, 9, 16)
friday + businesstimedelta.BusinessTimeDelta(rule, hours=2)  # Monday 10:00 UTC
```

[MIGRATING.md](https://github.com/Karthik-beta/workclock/blob/main/MIGRATING.md#intentional-differences)
lists where it differs.

## Coming from business-duration

Use `from workclock.compat.business_duration import businessDuration` to keep
the same arguments. Pass two pandas Series with the same index to calculate a
whole column in a batch. The
[migration guide](https://workclock.karthik.nz/docs/guides/migrating-from-business-duration/)
shows an example and lists the differences from business-duration 0.68.

## Why workclock

### Correct

[businesstimedelta](https://pypi.org/project/businesstimedelta/) 1.0.1 has
had no release since 2019. workclock fixes:

- **Overnight shifts.** A 22:00–06:00 shift counts 0 hours between Monday
  22:00 and Tuesday 06:00, and adding 4 hours at Monday 22:00 lands on
  Wednesday. workclock gives 8 hours and Tuesday 02:00.
- **Crashes past the last holiday**
  ([#8](https://github.com/seppemans/businesstimedelta/issues/8),
  [#10](https://github.com/seppemans/businesstimedelta/issues/10)):
  `TypeError` once a query passes the last date in a holiday list.
- **Infinite loops** ([#9](https://github.com/seppemans/businesstimedelta/issues/9))
  when holidays and working hours use different time zones. Every workclock
  search is bounded.
- **Signed differences** ([#12](https://github.com/seppemans/businesstimedelta/issues/12)):
  `Schedule.between(a, b)` is negative when `b` is before `a`.
- **DST.** Working hours are wall-clock times in each rule's IANA zone, and
  ambiguous or skipped times resolve the way RFC 5545 and JavaScript Temporal
  do.

Every rule is specified with examples in
[DESIGN.md](https://github.com/Karthik-beta/workclock/blob/main/DESIGN.md),
and the package is checked against a brute-force oracle with property-based
tests.

### Fast

Medians from a
[GitHub Actions run](https://github.com/Karthik-beta/workclock/actions/runs/52085968766)
on a GitHub-hosted Ubuntu runner (Intel Xeon 8370C, 4 cores), against
businesstimedelta 1.0.1 and against a loop written by hand for this one
schedule with `datetime` and `zoneinfo`:

| Case | businesstimedelta 1.0.1 | Standard library | workclock | vs businesstimedelta | vs standard library |
|---|---|---|---|---|---|
| One call, a 5½-hour span | 166 µs | 3.91 µs | 3.94 µs | 42× | 0.99× |
| One call, a year with bank holidays | 52.3 ms | 715 µs | 86.8 µs | 600× | 8.2× |
| 1,000,000 pairs | 9.9 min | 10.4 s | 2.14 s (`between_many` on NumPy arrays) | 280× | 4.9× |

For one short span the hand-written loop keeps up: most of workclock's call
goes on converting datetimes into and out of Rust. workclock pulls ahead as
spans get longer or calls are batched. The loop also handles only this one
schedule, without overnight shifts or per-rule time zones.

The same single call takes 6.84 µs through `workclock.compat`. Runner CPUs
vary, so the times move from run to run; the speed-ups, measured within one
run, carry over better.
[benchmarks/RESULTS.md](https://github.com/Karthik-beta/workclock/blob/main/benchmarks/RESULTS.md)
has every case with p95s.

## Use with AI coding agents

An [agent skill](https://github.com/Karthik-beta/workclock/blob/main/skills/workclock/SKILL.md)
tells coding agents when to use workclock and which mistakes to avoid. Install
it with `npx skills add Karthik-beta/workclock`. The documentation is also
published as plain text for agents at
[llms.txt](https://workclock.karthik.nz/llms.txt) and
[llms-full.txt](https://workclock.karthik.nz/llms-full.txt).

## Also for Rust and JavaScript

The same engine ships as the [`workclock`](https://crates.io/crates/workclock)
crate and the [`workclock`](https://www.npmjs.com/package/workclock) npm
package, with the same results in every language. It also has packages for
[.NET](https://workclock.karthik.nz/docs/languages/dotnet/) on NuGet,
[Java and Kotlin](https://workclock.karthik.nz/docs/languages/java/) on Maven Central,
[Ruby](https://workclock.karthik.nz/docs/languages/ruby/) on RubyGems, and a
[C library](https://workclock.karthik.nz/docs/languages/c/).

## Prior art & credits

workclock ports the test suite and the API of
[businesstimedelta](https://pypi.org/project/businesstimedelta/) by
Sebastiaan Boer, released under the MIT license. The ported API is
`workclock.compat`, and the ported tests run against it in CI. The original
copyright notice is kept in
[NOTICE](https://github.com/Karthik-beta/workclock/blob/main/NOTICE).

## License

[MIT](https://github.com/Karthik-beta/workclock/blob/main/LICENSE)
