# Changelog

All notable changes to this project are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.7.0] - 2026-12-30

### Added

- A written [support policy](docs/support-policy.md): minimum versions,
  platforms, deprecation, breaking changes, security fixes and what stays fixed
  from 1.0.

### Changed

- Rust: `Error::UnknownZone` and `Error::InvalidHolidayRule` are
  `#[non_exhaustive]`, so that a later release can add fields. Patterns that name
  the fields need `..`, as in `Error::UnknownZone { name, .. }`, and other crates
  can no longer construct these variants.
- JavaScript: **breaking.** `instanceof WorkclockError` and its subclasses
  check an error's `name` as well as its `kind`, so another library's `Error`
  with `kind: "unknown"` no longer matches. Errors thrown by workclock match
  as before.
- JavaScript: **breaking.** `new Schedule` and `new HolidayRules` throw a
  `TypeError` for a field they do not take, in the options, a rule or a
  holiday. A misspelt `timezone` was ignored before and gave a schedule in
  UTC. Correct the name or remove the field; one that is `undefined` still
  counts as absent.
- JavaScript: **breaking for TypeScript.** `init` and `initSync` of
  `workclock/web` are typed to take only an options object and to return
  nothing, and the `InitOutput` type is gone. Write
  `init({ module_or_path: url })` for `init(url)`, and
  `initSync({ module: bytes })` for `initSync(bytes)`.
- Python: calling `RecurringHoliday(...)` raises `TypeError`. Its arguments were
  private and unchecked; use a class method, such as
  `RecurringHoliday.fixed(12, 25)`.
- Rust: `RecurringHoliday` is no longer `Copy`, so that a later release can give
  a holiday a name. Call `.clone()` where a value is used more than once.
- The NuGet package links to its documentation page and has search tags. The
  Ruby gem has a description and links to its documentation and issue tracker.

### Deprecated

- Python: batch methods still read an array type they do not support, such as a
  pandas `Index`, a `Series` of Python objects or a Polars `Series`, as a
  sequence and return a list, now with a `DeprecationWarning`. From 1.0 they
  raise `TypeError`; pass `list(values)`. This includes every pandas `Series`
  passed to `status_many`, the change methods and the business-day methods.
- Python: strings, naive `datetime`s and `date`s in or beside a NumPy array in
  `between_many`, `add_many`, `sub_many`, `status_many` and the change methods
  are still read as UTC, now with a `DeprecationWarning`. From 1.0 they raise
  an error, as they do in lists; pass `datetime64` values or aware `datetime`s.
- Python: a pandas `Timestamp` or `Timedelta` with digits below a microsecond,
  passed on its own or in a list, still loses them, now with a
  `DeprecationWarning`. From 1.0 it raises `ValueError`; round it first, for
  example with `.floor("us")`.

### Fixed

- JavaScript: the type declarations compile in a project whose `lib` does not
  include `esnext.disposable`, without `skipLibCheck`.
- Python: with a NumPy array, batch methods no longer give an answer for input
  that has none. Numbers in an object array, numeric strings as amounts,
  `timedelta64` values in months, years or without a unit, and `timedelta64`
  passed as `datetime64` or the reverse raise `TypeError`. Masked values, whose
  mask was ignored, and pandas `Timestamp`s and `Timedelta`s with digits below
  a microsecond, which were dropped, raise `ValueError`.
- Python: an aware `datetime` in or beside a NumPy array no longer emits
  NumPy's `UserWarning` about time zones.
- Python: an array value too large for 64-bit microseconds raises
  `OutOfRangeError`. It raised a plain `OverflowError` with NumPy 2.5 and
  wrapped around to a wrong instant or amount with NumPy 2.4.
- Python: the types of `between_many`, `add_many` and `sub_many` allow a single
  `datetime64`, aware `datetime` or `timedelta64` with an array.
- `add` and `sub` are up to four times faster over long spans when a schedule
  has weeks without working time. They read every such week, even when it
  repeated the one before. The answers are the same.

## [0.7.0-rc.2] - 2026-12-29

A release candidate for 0.7.0. Its changes are listed under [0.7.0].

## [0.7.0-rc.1] - 2026-12-28

A release candidate for 0.7.0. Its changes are listed under [0.7.0].

## [0.6.0] - 2026-12-28

### Added

- C and C++: each GitHub release attaches the header, shared and static
  libraries and a pkg-config file for Linux (x86_64 and arm64), macOS (arm64)
  and Windows (x86_64) as `workclock-c-<version>-<target>.tar.gz`. Each archive
  has the license notices of the Rust code linked into the library, and the
  release adds a CycloneDX SBOM for it. The release's provenance attestation
  covers both.
- Website: a [working hours and SLA due date calculator](https://workclock.karthik.nz/calculator/)
  with shareable links.
- .NET: a first .NET 10 binding of the C ABI, under `dotnet/`. It is
  published to NuGet as `Workclock`.
- Java: a first binding of the C ABI for JDK 25, under `java/`. From
  0.6.0 it is on Maven Central as `io.github.karthik-beta:workclock`; candidates
  are not.
- Java: the jar names its module, `io.github.karthikbeta.workclock`.
- Python: `between_many`, `add_many` and `sub_many` take a pandas `Series` of
  zone-aware datetimes and return a `Series` with the same index. A missing
  value gives a missing result. pandas is not a new dependency.
- Ruby: a first binding of the C ABI for Ruby 3.3 and later, under `ruby/`.
  It is published to RubyGems as `workclock`.

### Changed

- C ABI: durations keep fractions of a second. `between` adds a `nanoseconds`
  member to its result when there is a fraction, and `add` and `sub` accept an
  optional `nanoseconds`. Fractions were cut off before, so `between` lost up to
  a second per call. Requests without `nanoseconds` work as before; see
  "Durations" in `spec/contract-v1.md`.
- Python: a zone-aware pandas `Series` passed to `between_many`, `add_many` or
  `sub_many` now returns a `Series`, not a list, and digits below a
  microsecond raise `ValueError` instead of being dropped. The second argument
  must be a `Series` with an equal index or a single value.
- `status`, `next_change`, `previous_change`, `next_period` and
  `previous_period` are faster when the answer is within a day of the instant:
  they evaluate that day first instead of a whole week. The answers are the
  same.
- The C ABI limits the work of each request. One that needs more returns
  `limit_exceeded`; see the contract in `spec/contract-v1.md`. The Rust, Python
  and JavaScript packages are unchanged.

### Fixed

- Expanding recurring holidays with an `observed` policy no longer slows down
  sharply when many of them fall on the weekend close together. The dates are
  the same.
- `between` could be wrong when a range starts within a day of the earliest
  supported instant, in the year -9999, and spans at least two 400-year
  cycles. An overnight shift that would start on the day before does not exist,
  and that difference was counted once for every cycle. `sub` on a combined
  schedule could miss the right instant there for the same reason.
- Python: every method that takes a datetime failed with an `AttributeError` on
  [pendulum](https://pendulum.eustace.io) datetimes, and so did a pendulum
  duration as an amount. Both now work.

## [0.6.0-rc.1] - 2026-12-27

A release candidate for 0.6.0. Its changes are listed under [0.6.0].

## [0.5.0] - 2026-12-27

### Added

- `Schedule.iter_periods` in Python and `Schedule.iterPeriods` in JavaScript
  yield the periods of a range as they are read, so memory stays bounded
  however long the range. `periods` still returns a list or array.
- Each GitHub release attaches a CycloneDX SBOM for the Rust crate, the Python
  package and the npm package, covered by the release's provenance attestation.
- `status(t)` tells whether it is open at an instant and until when: open with
  the time it closes, or closed with the time it opens. `next_change(t)` and
  `previous_change(t)` return when that next changes and when it last did
  (`nextChange` and `previousChange` in JavaScript). Shifts that touch count as
  one, and a change beyond the search bound is absent rather than an error.
  Python and JavaScript have batch forms: `status_many`, `next_change_many` and
  `previous_change_many`, or `statusMany`, `nextChangeMany` and
  `previousChangeMany`.
- `HolidayRules` describes holidays that come back every year, and
  `expand(years)` turns them into `Holidays`. A `RecurringHoliday` is a month and
  day, the nth or last weekday of a month, the weekday before or after a date,
  or a number of days from Western or Orthodox Easter, with an optional first
  and last year. Holidays on a weekend can be observed on the nearest, next or
  previous free day, never two on one day.
- Rust: `Holidays::dates` returns the dates of the rule, in order, and
  `Error::InvalidHolidayRule` reports a recurring holiday that no year can have.
- Schedules can be combined: the working time that two share, that of either, or
  that of one outside the other. Rust and JavaScript have `intersect`, `union`
  and `minus`, and Python has `&`, `|` and `-`. They are combined as instants,
  so each keeps its own time zones. The result is a `CombinedSchedule`, which has
  every operation on instants, none on dates, and can be combined again.
- A source-build preview of the versioned C ABI and JSON contract for reusable
  schedule handles. The workspace builds static and shared libraries and can
  generate the `workclock.h` header.
- JavaScript users can replace `dayjs-business-time` with the `workclock/dayjs`
  plugin. It keeps the Day.js API and runs business-time arithmetic in the
  workclock engine.
- Python users can switch their `businessDuration` import to
  `workclock.compat.business_duration`. Pass two pandas Series with the same
  index to calculate business durations in a batch.
- Download the shared conformance cases as JSON Lines and replay them to compare
  results byte for byte across Rust, Python and JavaScript.
- Added an Open now guide and JavaScript migration guides for
  moment-business-time and luxon-business-days.
- JavaScript adds `workclock/moment-business-days`, a Moment extension that
  applies locale working weekdays, holidays and forced business dates using
  workclock's business-day engine. Moment is an optional peer dependency.
- Add schedule format v1, a JSON Schema and a bounded Rust parser for rule and combined schedules.

### Changed

- JavaScript: holiday and special-day dates must be `YYYY-MM-DD`. A date-time
  such as `"2026-12-25T23:00-05:00"` or a compact date such as `"20261225"`
  was accepted before, keeping only its date; it now throws a `RangeError`
  like every other malformed date.

### Fixed

- `add`, `sub` and `between` are several times faster over thousands of years.
  A schedule with a few working minutes a week could take seconds to reach a
  result millennia away; whole 400-year calendar cycles are now skipped.

### Known issues

- `between` can be wrong when a range starts within a day of the earliest
  supported instant, in the year -9999, and spans at least two 400-year
  cycles, on a schedule with an overnight shift. `sub` on a combined schedule
  can miss the right instant there. Later ranges are not affected.

## [0.5.0-rc.2] - 2026-12-23

A release candidate for 0.5.0. Its changes are listed under [0.5.0].

## [0.5.0-rc.1] - 2026-12-19

A release candidate for 0.5.0. Its changes are listed under [0.5.0].

## [0.4.1] - 2026-12-09

### Changed

- Python wheels are reproducible: building the same source twice gives the
  same bytes, which CI checks on Linux, macOS and Windows. Wheels no longer
  include the CycloneDX SBOM that maturin generated, whose serial number and
  timestamp changed on every build; `Cargo.lock` in the sdist lists the same
  crates.

## [0.4.0] - 2026-12-08

### Added

- Business days, decided by the schedule's own shifts: a date is a business
  day when a shift or special-day block dated on it keeps working time after
  breaks and holidays, so a night shift counts for the date it starts on.
  `hours_on(date)`, `is_business_day(date)`, `business_days(a, b)` (counting
  `[a, b)`, negative when `b < a`), `add_business_days(date, n, roll)` with
  the following, preceding, modified following and modified preceding rolls,
  and `business_date_of(t, cutoff)` for the date an instant counts towards:
  `Schedule::hours_on` and the others with `Roll` in Rust, the same names in
  Python and `hoursOn`, `isBusinessDay`, `businessDays`, `addBusinessDays` and
  `businessDateOf` in JavaScript.
- Batch forms `is_business_day_many`, `business_days_many` and
  `add_business_days_many` in Python, which also take NumPy `datetime64[D]`
  arrays, and `isBusinessDayMany`, `businessDaysMany` and
  `addBusinessDaysMany` in JavaScript. The `Roll` type is exported from
  Python and TypeScript.
- A `workclock` skill in `skills/workclock/SKILL.md`: when to use workclock,
  install, the input rules that are easy to get wrong, and examples in Rust,
  Python and JavaScript.

### Changed

- Rust: the API takes and returns jiff 1.x types instead of jiff 0.2 ones,
  so instants are `jiff::ZonedDateTime` instead of `jiff::Zoned`. This is a
  breaking change for Rust code only; Python and JavaScript are unchanged.
- The packages are marked Beta on PyPI, and their keywords on PyPI, npm and
  crates.io now include business days and holidays.

## [0.3.0] - 2026-12-04

### Added

- `is_working(t)` tells whether an instant is working time: `Schedule::is_working`
  in Rust, `Schedule.is_working` in Python and `isWorking` in JavaScript. A
  period's start is working time and its end is not, and it never fails for an
  instant in the supported range.
- `periods(a, b)` lists the periods of working time in a range, in order and
  clipped to it: a lazy `Periods` iterator in Rust, a list of `(start, end)`
  tuples in Python and an array of `{ start, end }` in JavaScript. It never
  searches past the range, so a range without working time returns no periods
  rather than an error, and periods are not capped at the search bound.
- JavaScript: `Temporal.Instant` and `Temporal.ZonedDateTime` are accepted
  wherever an instant is, and `Temporal.Duration` wherever milliseconds are,
  in single and batch methods. Native `Temporal` and polyfills both work.
  Results are still `Date`s and numbers. A `Temporal.Duration` with years,
  months, weeks or days throws `RangeError`.
- Python: an `abi3t` wheel per platform, which free-threaded CPython 3.15 and
  later loads, next to the `abi3` wheel for CPython 3.11 and later. CI runs the
  test suite on free-threaded Python 3.15.
- Documentation: guides to pausing an SLA clock and to filling `Holidays` from
  python-holidays and date-holidays, and a section on pandas and polars
  columns in the batch guide.
- ADR 0015 proposes how business days will be defined, for 0.4.0.

### Changed

- JavaScript: the `TypeError` messages for an instant or a duration of the
  wrong type now mention the Temporal types.

## [0.2.0] - 2026-11-15

### Added

- Special days: `SpecialDay` in Rust and Python and `{ type: "specialday" }` in
  JavaScript give chosen dates other working hours. They replace the `WorkDay`
  shifts that start on those dates, breaks and holidays still apply, and each
  distinct special date adds seven days to the search bound.

### Removed

- Python: support for Python 3.9 and 3.10, which no longer get security fixes.
  workclock now requires Python 3.11 or later, and its wheels target the 3.11
  stable ABI (`cp311-abi3`). pip and uv keep installing 0.1.x on older
  versions.

### Fixed

- Python compat: a subclass of `WorkDayRule`, `LunchTimeRule` or
  `HolidayRule` that overrides `next()`, `previous()` or `difference()` raises
  `TypeError`, as other `Rule` subclasses that compute their own blocks do. It
  used to run as its parent class and ignore the override.
- An overnight shift that starts on the first date the engine can represent
  is no longer missing from the working time on the next date.

## [0.1.4] - 2026-10-30

### Changed

- The crates.io, docs.rs, PyPI and npm pages show status badges, and the PyPI
  and npm pages link to the documentation site. The crates.io page points to
  ule-hours for paused SLA clocks and holiday presets.
- npm: the README explains why to use workclock and notes that the package is
  pre-1.0.

## [0.1.3] - 2026-10-30

### Changed

- JavaScript: CI also tests the npm package on Node.js 26, and builds the
  website and publishes the package with it.
- Benchmarks also compare each binding with a loop written by hand with its
  language's standard library (`datetime` and `zoneinfo`, or `Temporal`) and
  checked against workclock. The numbers in the READMEs, DESIGN.md and the
  documentation site come from a new GitHub Actions run.
- The documentation site moved to https://workclock.karthik.nz, served from
  the domain root. The crates.io, PyPI and npm pages link to it.
- The PyPI and npm pages name the author in full, Karthik Parameshwara, and
  link to https://karthik.nz.

## [0.1.2] - 2026-10-26

### Changed

- Python: PyPI shows a Python-only README, `python/README.md`, which links
  to businesstimedelta on PyPI.
- Benchmark numbers in the READMEs, DESIGN.md and the documentation site come
  from a public GitHub Actions run instead of a laptop, with each binding's
  speed-up over businesstimedelta 1.0.1 measured in the same run.

## [0.1.1] - 2026-10-25

### Fixed

- Python compat: `HolidayRule.difference` no longer raises `OverflowError`
  for datetimes whose local date is the first or last date `datetime.date`
  can hold.

## [0.1.0] - 2026-10-25

### Added

- Rust core: `Schedule` built from `WorkDay`, `Break` and `Holidays` rules,
  with `between`, `add`, `sub`, `next_period` and `previous_period`. Supports
  overnight and 24-hour shifts, per-rule IANA time zones and DST, as specified
  in `DESIGN.md`.
- Rust core: `Weekdays`, the set of days a rule applies to, and `Rule`, which
  every rule type converts into.
- Rust core: minimum supported Rust version 1.85.
- Python: typed `Schedule` API with `WorkDay`, `Break` and `Holidays` rules,
  `between`, `add`, `sub`, `next_period` and `previous_period` on
  timezone-aware datetimes. Accepts zone names, `zoneinfo.ZoneInfo`, pytz
  zones and `datetime.timezone.utc`. Errors subclass `WorkclockError` and the
  matching built-in exception.
- Python: `between_many`, `add_many` and `sub_many` process a batch in one
  call, from lists or NumPy `datetime64`/`timedelta64` arrays, which
  broadcast together under NumPy's rules.
- Python: `Schedule` pickles and deep-copies, so it can be passed to
  `multiprocessing` workers, and `workclock.Rule` names the type of its
  rules.
- Python: type hints with a `py.typed` marker, and a stub for the compiled
  extension.
- Python: `workclock.compat`, the businesstimedelta 1.0.1 API on the
  workclock engine, which fixes overnight shifts and upstream issues 8, 9 and
  10. Most code runs unchanged; `MIGRATING.md` lists the differences.
- Searches are bounded: a schedule without working time, or a result outside
  the supported range, is an error instead of a hang or a panic.
- npm package: `Schedule` with `between`, `add`, `sub`, `nextPeriod` and
  `previousPeriod`, taking `Date`s or ISO 8601 strings and milliseconds, and
  error classes for `instanceof` checks.
- npm package: `betweenMany`, `addMany` and `subMany` for arrays and
  `Float64Array`s of epoch milliseconds.
- npm package: runs on Node.js 22 and later, and in browsers through a
  bundler or, without one, from the `workclock/web` entry point.
- Python wheels use the stable ABI (abi3), so one wheel per platform covers
  CPython 3.9 and later.
- The Python wheels and the npm package bundle the IANA time zone database.
- Examples in Rust, Python and JavaScript: when a support ticket is due and
  how much of its SLA has been used.

[Unreleased]: https://github.com/Karthik-beta/workclock/compare/v0.7.0...HEAD
[0.7.0]: https://github.com/Karthik-beta/workclock/releases/tag/v0.7.0
[0.7.0-rc.2]: https://github.com/Karthik-beta/workclock/releases/tag/v0.7.0-rc.2
[0.7.0-rc.1]: https://github.com/Karthik-beta/workclock/releases/tag/v0.7.0-rc.1
[0.6.0]: https://github.com/Karthik-beta/workclock/releases/tag/v0.6.0
[0.6.0-rc.1]: https://github.com/Karthik-beta/workclock/releases/tag/v0.6.0-rc.1
[0.5.0]: https://github.com/Karthik-beta/workclock/releases/tag/v0.5.0
[0.5.0-rc.2]: https://github.com/Karthik-beta/workclock/releases/tag/v0.5.0-rc.2
[0.5.0-rc.1]: https://github.com/Karthik-beta/workclock/releases/tag/v0.5.0-rc.1
[0.4.1]: https://github.com/Karthik-beta/workclock/releases/tag/v0.4.1
[0.4.0]: https://github.com/Karthik-beta/workclock/releases/tag/v0.4.0
[0.3.0]: https://github.com/Karthik-beta/workclock/releases/tag/v0.3.0
[0.2.0]: https://github.com/Karthik-beta/workclock/releases/tag/v0.2.0
[0.1.4]: https://github.com/Karthik-beta/workclock/releases/tag/v0.1.4
[0.1.3]: https://github.com/Karthik-beta/workclock/releases/tag/v0.1.3
[0.1.2]: https://github.com/Karthik-beta/workclock/releases/tag/v0.1.2
[0.1.1]: https://github.com/Karthik-beta/workclock/releases/tag/v0.1.1
[0.1.0]: https://github.com/Karthik-beta/workclock/releases/tag/v0.1.0
