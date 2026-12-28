# workclock

[![CI](https://github.com/Karthik-beta/workclock/actions/workflows/ci.yml/badge.svg)](https://github.com/Karthik-beta/workclock/actions/workflows/ci.yml)
[![npm](https://img.shields.io/npm/v/workclock.svg)](https://www.npmjs.com/package/workclock)
[![Node.js](https://img.shields.io/node/v/workclock.svg)](https://nodejs.org/)
[![TypeScript types included](https://img.shields.io/badge/types-included-blue.svg)](https://workclock.karthik.nz/docs/reference/javascript/)
[![License: MIT](https://img.shields.io/npm/l/workclock.svg)](https://github.com/Karthik-beta/workclock/blob/main/LICENSE)

Business-time arithmetic for JavaScript and TypeScript: working hours, breaks,
holidays and IANA time zones, compiled from Rust to WebAssembly.

[Documentation](https://workclock.karthik.nz/docs/) ·
[JavaScript reference](https://workclock.karthik.nz/docs/reference/javascript/) ·
[Playground](https://workclock.karthik.nz/playground/)

> **Status:** pre-1.0; the API may still change in a minor release.

## Install

```sh
npm install workclock
```

It runs on Node.js 22 or later, in bundlers and in browsers, and ships its
TypeScript types.

If you use `dayjs-business-time`, workclock 0.5 provides the Day.js plugin
at `workclock/dayjs`. See the
[Day.js migration guide](https://workclock.karthik.nz/docs/guides/migrating-from-dayjs-business-time/).

For Moment applications, install the optional `moment` peer and use
`import moment from "workclock/moment-business-days"`. The
[migration guide](https://workclock.karthik.nz/docs/guides/migrating-from-moment-business-days/)
lists the supported methods and behaviour changes.

date-fns and Luxon need no adapter. Pass a date-fns `Date` or `TZDate` as it is,
and a Luxon `DateTime` as `dt.toJSDate()`; see the
[date-fns and Luxon guide](https://workclock.karthik.nz/docs/guides/date-fns-and-luxon/).

## Quickstart

A London support desk works 09:00–17:00 with a lunch break, and is closed on
Christmas Day and the substitute Boxing Day holiday. A ticket opened at 16:30
on Christmas Eve with an 8-hour SLA:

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
support.nextPeriod("2026-12-29T11:00:00Z").end; // Date 2026-12-29T12:00:00.000Z
support.isWorking("2026-12-29T12:30:00Z"); // false, the lunch break
support.status("2026-12-29T12:30:00Z"); // { isOpen: false, opensAt: Date 2026-12-29T13:00:00.000Z }
support.periods("2026-12-29T00:00:00Z", "2026-12-30T00:00:00Z").length; // 2
support.addBusinessDays("2026-12-24", 1); // "2026-12-29"
support.businessDateOf("2026-12-24T16:00:00Z", "15:00"); // "2026-12-29"
```

`sub` counts back, `previousPeriod` finds the period of working time at or
before an instant, and `periods` lists the periods in a range. `isWorking`
tells whether an instant is working time, and `status` also says when that next
changes; `nextChange` and `previousChange` return just the next or last change.

Rules are `"workday"`, `"break"`, `"holidays"` or `"specialday"`; times are
`HH:MM[:SS[.fff]]`, `days` defaults to Monday to Friday, and each rule can set
its own `timeZone`. A field that a rule does not take throws `TypeError`.
`HolidayRules` makes a `"holidays"` rule from holidays that
come back every year. A `"specialday"` replaces the workday hours that start on
its `dates`; breaks and holidays still apply.

`a.intersect(b)`, `a.union(b)` and `a.minus(b)` combine two schedules: the hours
both share, the hours of either, or the hours of `a` outside `b`. Each keeps its
own time zone.

A schedule's WebAssembly memory is freed when it is garbage collected. To free
it sooner, call `free()` or declare it with `using`.

## Instants and durations

- Instants are `Date`s or ISO 8601 strings with a UTC offset, such as
  `"2026-01-05T09:00:00Z"` or `"2026-01-05T10:00:00+01:00"`. A string without
  an offset is rejected. `Temporal.Instant` and `Temporal.ZonedDateTime`
  values work too, native or from a polyfill.
- Durations are whole numbers of milliseconds, negative to go back in time,
  or `Temporal.Duration`s of hours and smaller units. Any other type throws
  `TypeError`; it is not converted.
- Results are `Date`s and numbers, exact to the millisecond, whatever type the
  inputs have. Where `Temporal` is built in, `date.toTemporalInstant()`
  converts one.
- The supported range is -009999-01-02T01:59:59Z to 9999-12-30T22:00:00Z.

`betweenMany`, `addMany` and `subMany` take arrays of instants, or a
`Float64Array` of epoch milliseconds for the fastest path, and process them in
one call. `statusMany`, `nextChangeMany` and `previousChangeMany` take the same
instants.

## Business days

A business day is a date with working time of its own: a shift that starts on
it, or a special day on it, that is not wholly lost to breaks and holidays. A
night shift belongs to the date it starts on.

- `isBusinessDay(date)` tells whether a date is one, and `hoursOn(date)` lists
  the periods of its shifts.
- `businessDays(a, b)` counts them from `a` up to but not including `b`.
- `addBusinessDays(date, n, roll?)` moves by `n` business days. With `n` 0 it
  rolls `date` to a business day: `"following"` (the default),
  `"preceding"`, `"modifiedFollowing"` or `"modifiedPreceding"`.
- `businessDateOf(t, cutoff?)` gives the business day an instant counts
  towards in the schedule's `timeZone`; at or after an `"HH:MM"` cutoff it
  counts towards the next date.
- Dates are `"YYYY-MM-DD"` strings or `Temporal.PlainDate`s, and come back as
  `"YYYY-MM-DD"` strings; years before 0000 are written `-YYYYYY`, such as
  `"-000001-12-31"`. A `Date` is an instant, so it throws `TypeError`.
- `isBusinessDayMany`, `businessDaysMany` and `addBusinessDaysMany` take
  arrays of dates; `n` is one number or one per date.

## Errors

Schedule errors are instances of `WorkclockError`, with a `kind`:

| Class | `kind` | Thrown when |
|---|---|---|
| `NoWorkingTimeError` | `"no_working_time"` | The rules have no working time, or a search finds none within 366 days, plus seven days per holiday date and per special date. |
| `OutOfRangeError` | `"out_of_range"` | An instant or a result is outside the supported range. |
| `UnknownZoneError` | `"unknown_zone"` | A time zone is not in the IANA database. |

`WorkclockError` itself has the kind `"unknown"`. Malformed input, such as a
rule without `start` or a string without an offset, throws a built-in
`TypeError` or `RangeError` instead.

## Why workclock

- **Overnight shifts.** A 22:00–06:00 shift belongs to the day it starts, so
  Monday 22:00 to Tuesday 06:00 is 8 hours of working time.
- **DST.** Working hours are wall-clock times in each rule's IANA zone, and
  ambiguous or skipped times resolve the way JavaScript Temporal does.
- **Bounded.** Every search is bounded: a schedule with no working time
  throws `NoWorkingTimeError` instead of hanging.
- **Fast.** One call over a 5½-hour span takes 2.2 µs, 4.6× faster than the
  same loop written with `Temporal`, in a
  [GitHub Actions run](https://github.com/Karthik-beta/workclock/actions/runs/52085968766).
  [Benchmarks](https://workclock.karthik.nz/docs/benchmarks/) has every case.
- **One engine.** The same Rust core ships as the
  [`workclock`](https://crates.io/crates/workclock) crate and the
  [`workclock`](https://pypi.org/project/workclock/) Python package, with the
  same results in every language. It is also on
  [NuGet](https://workclock.karthik.nz/docs/languages/dotnet/),
  [Maven Central](https://workclock.karthik.nz/docs/languages/java/) and
  [RubyGems](https://workclock.karthik.nz/docs/languages/ruby/), and as a
  [C library](https://workclock.karthik.nz/docs/languages/c/).

Every rule is specified with examples in
[DESIGN.md](https://github.com/Karthik-beta/workclock/blob/main/DESIGN.md), and the package is checked against a
brute-force oracle with property-based tests.

## Browsers without a bundler

Import from `workclock/web`, and call its default export once before using
anything else: `await init()` fetches `workclock_bg.wasm` from the package's
`pkg/web/` directory, so serve the package folder with your page. A browser
cannot resolve `workclock/web` on its own, so map it to the package's `web.js`
with an import map, as the
[install guide](https://workclock.karthik.nz/docs/install/#browsers-without-a-bundler)
shows. With a bundler, or in Node.js, import from `workclock` as above.

## Use with AI coding agents

An [agent skill](https://github.com/Karthik-beta/workclock/blob/main/skills/workclock/SKILL.md)
tells coding agents when to use workclock and which mistakes to avoid. Install
it with `npx skills add Karthik-beta/workclock`. The documentation is also
published as plain text for agents at
[llms.txt](https://workclock.karthik.nz/llms.txt) and
[llms-full.txt](https://workclock.karthik.nz/llms-full.txt).

## Links

- [Documentation](https://workclock.karthik.nz/docs/)
- [Repository](https://github.com/Karthik-beta/workclock)
- [Specification and examples](https://github.com/Karthik-beta/workclock/blob/main/DESIGN.md)
- [JavaScript examples](https://github.com/Karthik-beta/workclock/tree/main/js/examples)
- [Changelog](https://github.com/Karthik-beta/workclock/blob/main/CHANGELOG.md)

MIT licensed.
