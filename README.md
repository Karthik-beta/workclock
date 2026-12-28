<h1>
<picture>
  <source media="(prefers-color-scheme: dark)" srcset="https://raw.githubusercontent.com/Karthik-beta/workclock/main/docs/assets/lockup-dark.svg">
  <img alt="workclock" src="https://raw.githubusercontent.com/Karthik-beta/workclock/main/docs/assets/lockup-light.svg" height="42">
</picture>
</h1>

When is an 8-hour SLA due, and how many working hours passed between two times?
The answer has to skip nights, weekends, breaks and holidays in the right time
zone, and overnight shifts and daylight saving changes make it easy to get wrong.

workclock does that arithmetic for Rust, Python and JavaScript, and from 0.6 for
.NET, Java and Kotlin, Ruby and C, from one engine.

[![CI](https://github.com/Karthik-beta/workclock/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/Karthik-beta/workclock/actions/workflows/ci.yml)
[![Documentation](https://img.shields.io/badge/docs-workclock.karthik.nz-blue)](https://workclock.karthik.nz/)
[![crates.io](https://img.shields.io/crates/v/workclock?label=crates.io)](https://crates.io/crates/workclock)
[![PyPI](https://img.shields.io/pypi/v/workclock?label=PyPI)](https://pypi.org/project/workclock/)
[![npm](https://img.shields.io/npm/v/workclock?label=npm)](https://www.npmjs.com/package/workclock)

## Example

A support desk in London works 09:00–17:00 on weekdays with a lunch hour,
and is closed on 25 and 28 December 2026. A ticket opened at 16:30 on
Christmas Eve with an 8-hour SLA is due at 09:30 on 30 December.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="https://raw.githubusercontent.com/Karthik-beta/workclock/main/docs/assets/week-strip-dark.svg">
  <img alt="Week strip of the scenario: the 8 hours count from 16:30 on Thursday 24, all of Tuesday 29 and Wednesday 30 until 09:30, skipping the holidays on 25 and 28 December and the weekend." src="https://raw.githubusercontent.com/Karthik-beta/workclock/main/docs/assets/week-strip-light.svg">
</picture>

In Python:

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
```

## Install

```sh
cargo add workclock jiff
pip install workclock
uv add workclock
npm i workclock
```

The Rust API takes and returns [jiff](https://docs.rs/jiff) 1.x types, so
Rust code depends on jiff too.

From 0.6, the same engine is also a native library, with packages for
[.NET](https://workclock.karthik.nz/docs/languages/dotnet/) on NuGet,
[Java and Kotlin](https://workclock.karthik.nz/docs/languages/java/) on Maven Central and
[Ruby](https://workclock.karthik.nz/docs/languages/ruby/) on RubyGems, and a
[C and C++](https://workclock.karthik.nz/docs/languages/c/) library on GitHub Releases.

## Overview

Fast, correct business-time arithmetic (working hours, SLAs, shifts) for Rust,
Python and JavaScript — a maintained replacement for
[businesstimedelta](https://github.com/seppemans/businesstimedelta), with a
compatibility layer for existing code.

[Documentation](https://workclock.karthik.nz/docs/) ·
[Playground](https://workclock.karthik.nz/playground/) ·
[Migrating from businesstimedelta](https://github.com/Karthik-beta/workclock/blob/main/MIGRATING.md)

At a glance:

- **Correct where businesstimedelta breaks:** overnight shifts, crashes past
  the last holiday ([#8](https://github.com/seppemans/businesstimedelta/issues/8),
  [#10](https://github.com/seppemans/businesstimedelta/issues/10)), infinite
  loops across time zones ([#9](https://github.com/seppemans/businesstimedelta/issues/9))
  and negative spans ([#12](https://github.com/seppemans/businesstimedelta/issues/12)).
  See [Correct](#correct).
- **42× to 600× faster** than businesstimedelta 1.0.1 from Python, and 280×
  on a million pairs with `between_many`. See [Fast](#fast).
- **One-line migration:** `import workclock.compat as businesstimedelta`
  keeps the old API, and businesstimedelta's own test suite runs against it
  in CI.
- **Same answers in every language** from one Rust core. CI replays the same
  examples for each package.

> **Status:** pre-1.0; the API may still change in a minor release.

## Use cases

- [Support-ticket SLAs](https://workclock.karthik.nz/docs/guides/support-slas/): when is a ticket
  due, and how much of its SLA has elapsed?
- [Payroll and overtime](https://workclock.karthik.nz/docs/guides/payroll-and-overtime/): how many
  hours of a shift fell inside contracted time?
- Staff rosters, including [overnight shifts](https://workclock.karthik.nz/docs/guides/overnight-shifts/).
- [Delivery ETAs](https://workclock.karthik.nz/docs/guides/delivery-etas/) that only count operating hours.
- [Business days](https://workclock.karthik.nz/docs/guides/business-days/): which date
  does an order after the cutoff ship on, and which date is 10 business days away?

## Quickstart

### Rust

```rust
use jiff::civil::{date, time};
use jiff::{SignedDuration, ZonedDateTime};
use workclock::{Break, Holidays, Schedule, Weekdays, WorkDay};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let support = Schedule::builder()
        .time_zone("Europe/London")
        .rule(WorkDay::new(time(9, 0, 0, 0), time(17, 0, 0, 0), Weekdays::MON_TO_FRI))
        .rule(Break::new(time(12, 0, 0, 0), time(13, 0, 0, 0), Weekdays::MON_TO_FRI))
        .rule(Holidays::new([date(2026, 12, 25), date(2026, 12, 28)]))
        .build()?;

    let opened: ZonedDateTime = "2026-12-24T16:30[Europe/London]".parse()?;
    let due = support.add(&opened, SignedDuration::from_hours(8))?;
    assert_eq!(due.to_string(), "2026-12-30T09:30:00Z");

    let now: ZonedDateTime = "2026-12-29T11:00[Europe/London]".parse()?;
    assert_eq!(support.between(&opened, &now), SignedDuration::from_mins(150));
    Ok(())
}
```

API documentation is on [docs.rs](https://docs.rs/workclock).

### Python

The [example at the top](#example) is in Python.

`between_many`, `add_many` and `sub_many` take lists, NumPy arrays or pandas
`Series` and process them in one call. Most code written for businesstimedelta runs
unchanged with `import workclock.compat as businesstimedelta`;
[MIGRATING.md](https://github.com/Karthik-beta/workclock/blob/main/MIGRATING.md#intentional-differences)
lists where it differs.

### JavaScript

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

support.add("2026-12-24T16:30:00Z", 8 * 3_600_000); // Date 2026-12-30T09:30:00.000Z
support.between("2026-12-24T16:30:00Z", new Date("2026-12-29T11:00:00Z")); // 9000000 ms
```

Instants are `Date`s, ISO 8601 strings with an offset, or Temporal instants;
durations are milliseconds or `Temporal.Duration`s. In browsers without a bundler, import the default `init` from
`workclock/web` and `await init()` first.

More complete programs are in
[`crates/workclock/examples`](https://github.com/Karthik-beta/workclock/tree/main/crates/workclock/examples),
[`examples/python`](https://github.com/Karthik-beta/workclock/tree/main/examples/python) and
[`js/examples`](https://github.com/Karthik-beta/workclock/tree/main/js/examples).
The errors each binding raises are listed in
[DESIGN.md](https://github.com/Karthik-beta/workclock/blob/main/DESIGN.md#errors-and-termination).

### Is it open now?

`is_working` (`isWorking` in JavaScript) tells whether an instant is working
time. From 0.5, `status` also says when it closes, or when it next opens.
See [Open now](https://workclock.karthik.nz/docs/guides/open-now/) for an
opening-hours display. To list working time in a range, such as the shifts of a
week, use [periods](https://workclock.karthik.nz/docs/concepts/periods/).

### Special days

A special day gives chosen dates other working hours, such as 09:00–13:00 on
Christmas Eve: `SpecialDay` in Rust and Python, `{ type: "specialday", ... }`
in JavaScript. It replaces the `WorkDay` shifts that start on those dates, and
breaks and holidays still apply. See
[Rules](https://workclock.karthik.nz/docs/concepts/rules/#specialday).

## Migration guides

- [business-duration](https://workclock.karthik.nz/docs/guides/migrating-from-business-duration/)
- [dayjs-business-time](https://workclock.karthik.nz/docs/guides/migrating-from-dayjs-business-time/)
- [moment-business-days](https://workclock.karthik.nz/docs/guides/migrating-from-moment-business-days/)
- [moment-business-time](https://workclock.karthik.nz/docs/guides/migrating-from-moment-business-time/)
- [luxon-business-days](https://workclock.karthik.nz/docs/guides/migrating-from-luxon-business-days/)

## Use with AI coding agents

workclock ships an [agent skill](https://github.com/Karthik-beta/workclock/blob/main/skills/workclock/SKILL.md)
that tells a coding agent when to reach for workclock and which mistakes to
avoid, such as naive datetimes and overnight shifts. Install it into any agent
the [skills CLI](https://github.com/vercel-labs/skills) supports:

```sh
npx skills add Karthik-beta/workclock
```

The documentation is also published as plain text for agents:
[llms.txt](https://workclock.karthik.nz/llms.txt) (an index) and
[llms-full.txt](https://workclock.karthik.nz/llms-full.txt) (every page).

## Why workclock

### Correct

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="https://raw.githubusercontent.com/Karthik-beta/workclock/main/docs/assets/overnight-shift-dark.svg">
  <img alt="A 22:00–06:00 shift measured from Monday 22:00 to Tuesday 06:00: businesstimedelta 1.0.1 counts 0 hours, workclock counts 8." src="https://raw.githubusercontent.com/Karthik-beta/workclock/main/docs/assets/overnight-shift-light.svg">
</picture>

businesstimedelta 1.0.1 has had no release since 2019. workclock fixes:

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
  ambiguous or skipped times resolve the way jiff, RFC 5545 and JavaScript
  Temporal do.

Every rule is specified with examples in
[DESIGN.md](https://github.com/Karthik-beta/workclock/blob/main/DESIGN.md), and
each binding is checked against a brute-force oracle with property-based tests.

### Fast

Medians from Python, in a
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

The same single call takes 1.22 µs from Rust and 2.2 µs from JavaScript, 4.6×
faster than the same loop written with `Temporal`, and 6.84 µs through
`workclock.compat`, which keeps the schedule it builds from
businesstimedelta's mutable rules until their attributes change. Runner CPUs
vary, so the times move from run to run; the speed-ups, measured within one
run, carry over better.
[benchmarks/RESULTS.md](https://github.com/Karthik-beta/workclock/blob/main/benchmarks/RESULTS.md)
has every case with p95s, and
[DESIGN.md](https://github.com/Karthik-beta/workclock/blob/main/DESIGN.md#performance)
explains where the time goes.

## Requirements

The [support policy](https://github.com/Karthik-beta/workclock/blob/main/docs/support-policy.md) covers every language, platform and upgrade rule.

- **Rust:** 1.85 or later.
- **Python:** CPython 3.11 or later. The wheels use the stable ABI, two per
  platform: an abi3 wheel for CPython 3.11 and later, and an abi3t wheel that
  free-threaded CPython 3.15 and later can load, for Linux x86_64 and aarch64
  (manylinux and musllinux), macOS x86_64 and arm64, and Windows x64.
  Free-threaded CPython 3.14 and other platforms build from the sdist, which
  needs a Rust toolchain.
- **JavaScript:** Node.js 22 or later. Browsers load the package through a
  bundler, or without one from `workclock/web`.

### Time zone data

The Python wheels and the npm package bundle the IANA time zone database, so
they need no system tzdata. The npm package always uses its bundled copy,
whose zone rules are as current as the workclock release. The Python wheels
use the system database when there is one, and the bundled copy otherwise.

The Rust crate uses jiff's defaults: the system database
(`/usr/share/zoneinfo`, or the directory in `TZDIR`) on Linux and macOS, and
a bundled copy on Windows. On a Linux image without tzdata, as some slim and
distroless images are, every named zone, even `"UTC"`, is an unknown-zone
error. Install the `tzdata` package, point `TZDIR` at a zoneinfo directory,
or enable jiff's `tzdb-bundle-always` feature to bundle the database.

## Project health

[![Website](https://github.com/Karthik-beta/workclock/actions/workflows/website.yml/badge.svg?branch=main)](https://github.com/Karthik-beta/workclock/actions/workflows/website.yml)
[![OpenSSF Scorecard](https://api.scorecard.dev/projects/github.com/Karthik-beta/workclock/badge)](https://scorecard.dev/viewer/?uri=github.com/Karthik-beta/workclock)
[![OpenSSF Best Practices](https://www.bestpractices.dev/projects/17767/badge)](https://www.bestpractices.dev/projects/17767)
[![OpenSSF Baseline](https://www.bestpractices.dev/projects/17767/baseline)](https://www.bestpractices.dev/projects/17767)
[![SLSA 3](https://slsa.dev/images/gh-badge-level3.svg)](https://github.com/Karthik-beta/workclock/attestations)
[![Contributor Covenant](https://img.shields.io/badge/Contributor%20Covenant-2.1-4baaaa.svg)](https://github.com/Karthik-beta/workclock/blob/main/CODE_OF_CONDUCT.md)
[![Conventional Commits](https://img.shields.io/badge/Conventional%20Commits-1.0.0-%23FE5196?logo=conventionalcommits&logoColor=white)](https://www.conventionalcommits.org/en/v1.0.0/)
[![skills.sh](https://skills.sh/b/Karthik-beta/workclock)](https://skills.sh/Karthik-beta/workclock)
[![Context7](https://img.shields.io/badge/Context7-verified-brightgreen)](https://context7.com/karthik-beta/workclock)
[![DeepWiki](https://img.shields.io/badge/DeepWiki-ask-blue)](https://deepwiki.com/Karthik-beta/workclock)
[![docs.rs](https://img.shields.io/docsrs/workclock?label=docs.rs)](https://docs.rs/workclock)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue)](https://github.com/Karthik-beta/workclock/blob/main/LICENSE)
[![Software Heritage](https://archive.softwareheritage.org/badge/origin/https://github.com/Karthik-beta/workclock/)](https://archive.softwareheritage.org/browse/origin/?origin_url=https://github.com/Karthik-beta/workclock)
[![REUSE status](https://api.reuse.software/badge/github.com/Karthik-beta/workclock)](https://api.reuse.software/info/github.com/Karthik-beta/workclock)

## Contributing

Contributions are welcome in Rust, Python and JavaScript. Start with an issue
labelled
[good first issue](https://github.com/Karthik-beta/workclock/labels/good%20first%20issue),
and read
[CONTRIBUTING.md](https://github.com/Karthik-beta/workclock/blob/main/CONTRIBUTING.md)
for setup and conventions.

## Prior art & credits

workclock ports the test suite and the API of
[businesstimedelta](https://github.com/seppemans/businesstimedelta) by
Sebastiaan Boer, released under the MIT license. Its last release, 1.0.1,
was in September 2019, and issues
[#3](https://github.com/seppemans/businesstimedelta/issues/3),
[#8](https://github.com/seppemans/businesstimedelta/issues/8),
[#9](https://github.com/seppemans/businesstimedelta/issues/9),
[#10](https://github.com/seppemans/businesstimedelta/issues/10) and
[#12](https://github.com/seppemans/businesstimedelta/issues/12) remain open.
The ported API is `workclock.compat`, and the ported tests run against it in
CI. The original copyright notice is kept in
[NOTICE](https://github.com/Karthik-beta/workclock/blob/main/NOTICE).

## License

[MIT](https://github.com/Karthik-beta/workclock/blob/main/LICENSE)
