---
name: workclock
description: Business-time arithmetic in Rust, Python or JavaScript with the workclock library. Use when code must count working hours between two timestamps, add working time to a timestamp (SLA due dates, delivery ETAs, payroll hours), show whether a business is open and when its status changes, or list working periods, taking breaks, holidays, overnight shifts and time zones into account. Also use when migrating from business-duration, businesstimedelta, dayjs-business-time, moment-business-days, moment-business-time or luxon-business-days.
---

# workclock

workclock measures and adds working time over a schedule of working hours,
breaks, holidays and special days, in IANA time zones, with the same answers
in Rust, Python and JavaScript. Use it instead of a hand-written loop over
days: those loops usually get overnight shifts, DST and holiday edges wrong.

## Install

```sh
pip install workclock        # or: uv add workclock
npm i workclock
cargo add workclock jiff     # the Rust API takes and returns jiff 1.x types
```

Requires CPython 3.11+, Node.js 22+ or Rust 1.85+. On Windows, Python's
`zoneinfo.ZoneInfo("Europe/London")` also needs `pip install tzdata`.

From 0.6 there are also packages for .NET, Java, Ruby and C, which take the
schedule as a JSON document: https://workclock.karthik.nz/docs/languages/dotnet.md
(or `java.md`, `ruby.md`, `c.md`).

## Rules that are easy to get wrong

- Every instant must be timezone-aware: Python `datetime` with `tzinfo`,
  JavaScript `Date`, ISO 8601 string with an offset or Temporal instant, Rust
  `jiff::ZonedDateTime` or `jiff::Timestamp`. Naive datetimes raise an error.
- Time zones are IANA names such as `Europe/London`, never fixed offsets.
- JavaScript durations are milliseconds (or `Temporal.Duration`).
- `WorkDay` defaults to Monday to Friday. A shift whose end is before its start,
  such as 22:00–06:00, is an overnight shift that belongs to the day it starts.
- `between(a, b)` is signed: negative when `b` is before `a`.
- From 0.5, `HolidayRules` makes `Holidays` from yearly rules (a fixed date, the
  nth or last weekday of a month, days from Easter), with weekend holidays
  observed on the nearest, next or previous free day.
- From 0.5, two schedules combine into a `CombinedSchedule`: the hours both
  share, either's, or one's outside the other's. Python uses `&`, `|` and `-`;
  Rust and JavaScript `intersect`, `union` and `minus`. It has no date methods.
- A `SpecialDay` replaces the `WorkDay` hours on its dates; breaks and holidays
  still apply.

## Python

```python
from datetime import date, datetime, time
from zoneinfo import ZoneInfo

from workclock import Break, Holidays, Schedule, WorkDay

london = ZoneInfo("Europe/London")
support = Schedule(
    [
        WorkDay(time(9), time(17)),
        Break(time(12), time(13)),
        Holidays([date(2026, 12, 25), date(2026, 12, 28)]),
    ],
    time_zone=london,
)

opened = datetime(2026, 12, 24, 16, 30, tzinfo=london)
support.add(opened, hours=8)  # datetime, 2026-12-30 09:30 London
support.between(opened, datetime(2026, 12, 29, 11, tzinfo=london))  # timedelta 2:30:00
support.is_working(opened)  # True
support.periods(opened, datetime(2026, 12, 31, tzinfo=london))  # [(start, end), ...]
```

For many rows (pandas or NumPy), use `between_many`, `add_many` and
`sub_many`: one call for the whole array instead of a Python loop.

Existing businesstimedelta code usually runs unchanged with
`import workclock.compat as businesstimedelta`.
For [business-duration](https://workclock.karthik.nz/docs/guides/migrating-from-business-duration/),
use `from workclock.compat.business_duration import businessDuration`.

## JavaScript and TypeScript

```js
import { Schedule } from "workclock";

const support = new Schedule({
  timeZone: "Europe/London",
  rules: [
    { type: "workday", start: "09:00", end: "17:00" },
    { type: "break", start: "12:00", end: "13:00" },
    { type: "holidays", dates: ["2026-12-25", "2026-12-28"] },
  ],
});

support.add("2026-12-24T16:30:00Z", 8 * 3_600_000);  // Date 2026-12-30T09:30:00.000Z
support.between("2026-12-24T16:30:00Z", new Date("2026-12-29T11:00:00Z"));  // 9000000
support.isWorking(new Date());
```

From 0.5, `status(t)` says whether it is open and until when, in one call
(`is_open`, `closes_at`, `opens_at` in Python; `isOpen`, `closesAt`, `opensAt`
in JavaScript). See the [Open now guide](https://workclock.karthik.nz/docs/guides/open-now/).

Other methods: `sub`, `periods`, `nextPeriod`, `previousPeriod`, `betweenMany`,
`addMany`, `subMany`. In a browser without a bundler, import the default
`init` from `workclock/web` and `await init()` first.

For migration examples, see
[dayjs-business-time](https://workclock.karthik.nz/docs/guides/migrating-from-dayjs-business-time/),
[moment-business-days](https://workclock.karthik.nz/docs/guides/migrating-from-moment-business-days/),
[moment-business-time](https://workclock.karthik.nz/docs/guides/migrating-from-moment-business-time/),
and [luxon-business-days](https://workclock.karthik.nz/docs/guides/migrating-from-luxon-business-days/).

## Rust

```rust
use jiff::civil::{date, time};
use jiff::{SignedDuration, ZonedDateTime};
use workclock::{Break, Holidays, Schedule, Weekdays, WorkDay};

let support = Schedule::builder()
    .time_zone("Europe/London")
    .rule(WorkDay::new(time(9, 0, 0, 0), time(17, 0, 0, 0), Weekdays::MON_TO_FRI))
    .rule(Break::new(time(12, 0, 0, 0), time(13, 0, 0, 0), Weekdays::MON_TO_FRI))
    .rule(Holidays::new([date(2026, 12, 25), date(2026, 12, 28)]))
    .build()?;

let opened: ZonedDateTime = "2026-12-24T16:30[Europe/London]".parse()?;
let due = support.add(&opened, SignedDuration::from_hours(8))?;
```

API reference: https://docs.rs/workclock

## Holidays

workclock ships no country holiday data. Pass dates from the `holidays`
package (Python) or `date-holidays` (JavaScript) into `Holidays`; see
https://workclock.karthik.nz/docs/guides/holiday-calendars/.

## Errors

A schedule with no working time raises `NoWorkingTimeError`, and a result
outside the supported range raises `OutOfRangeError` (both subclass
`WorkclockError`). Every search is bounded, so no call hangs. See
https://workclock.karthik.nz/docs/concepts/errors/.
