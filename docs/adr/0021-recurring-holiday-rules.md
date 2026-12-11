# 0021. Recurring holiday rules

- Status: Accepted
- Date: 2026-12-11

## Context

`Holidays` takes dates and inclusive ranges of dates. Users who want
"25 December every year" or "the fourth Thursday of November" generate the
dates themselves, usually with the `holidays` (Python) or `date-holidays`
(JavaScript) packages, and a schedule document cannot say "every year".
Schedule format version 1 ([ADR 0020](0020-schedule-format-and-c-abi.md))
needs a way to write recurring holidays before it is frozen.

Other libraries show the rule kinds real calendars need and the traps:
an observed day can move into another year; "Saturday to Friday" assumes a
Saturday–Sunday weekend; and when Christmas falls on Saturday and Boxing Day
on Sunday, both cannot move to Monday.

## Decision

Accepted for 0.5.0:

- `HolidayRules` generates `Holidays` for a range of years the caller
  chooses: `expand(years) -> Holidays`. The engine still sees plain dates, so
  every search keeps its bound and nothing crosses the binding boundary per
  query.
- Rule kinds: a fixed month and day; the nth or last weekday of a month; an
  offset from Western or Orthodox Easter; a weekday before or after a month
  and day; and an optional first and last year for each rule.
- An observed policy for the whole set: none (the default), nearest, next or
  previous, with the weekend given explicitly (Saturday and Sunday by
  default). Collisions are resolved over the whole set, in date order, and
  expansion looks one year either side so an observed day can cross New Year.
- Half days stay special days ([ADR 0011](0011-special-days.md)); rules
  produce dates only.
- No country data is bundled, as before.

## Consequences

- Schedule documents can describe a company calendar once, for every year.
- Easter dates are checked against an independent table for 1900–2200, and
  each rule kind gets DESIGN.md examples shared by all bindings.
- Observed-day conventions that differ by country beyond these four policies
  (python-holidays' per-weekday maps) are left for a later version; the
  policy enum is `#[non_exhaustive]`.
