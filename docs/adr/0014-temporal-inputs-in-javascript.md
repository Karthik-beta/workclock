# 0014. Temporal inputs in JavaScript

- Status: Accepted
- Date: 2026-12-04

## Context

The JavaScript API takes instants as `Date`s or ISO 8601 strings with an
offset and durations as numbers of milliseconds, and returns `Date`s
([ADR 0009](0009-npm-package-layout.md)). `Temporal` is enabled by default in
Node.js 26 and ships in Chrome 144, and polyfills cover older runtimes. Code
written with `Temporal` has to convert every value with
`new Date(instant.epochMilliseconds)` before calling workclock.

Options considered:

- **Return Temporal types.** Every result changes type, which breaks existing
  callers, and Node.js 22 and 24, which workclock supports, have no
  `Temporal`.
- **Accept Temporal types as inputs, and keep returning `Date`s.**
- **Add a `Temporal` entry point** with its own types. A second API surface to
  document and test, for what conversions at the edges already give.

## Decision

Accept `Temporal.Instant` and `Temporal.ZonedDateTime` wherever an instant is
taken, in single and batch methods, and `Temporal.Duration` wherever a
duration is taken. Results stay `Date`s and numbers.

- Values are recognised by their `Symbol.toStringTag`, so native `Temporal`
  and polyfills both work, and nothing reads `globalThis.Temporal`.
- An instant is read from `epochNanoseconds`. A value with digits below a
  millisecond is a `RangeError`, as for ISO strings.
- A duration may use hours, minutes, seconds, milliseconds, microseconds and
  nanoseconds, adding up to whole milliseconds. Years, months, weeks and days
  are a `RangeError`: working time is elapsed time, and a calendar day of
  working time has no fixed length.

## Consequences

- `Temporal` users pass their values straight in, and other callers see no
  change.
- The TypeScript types describe Temporal values structurally, so they compile
  without a `Temporal` lib or polyfill types.
- Returning Temporal types stays open for a later, breaking release.
