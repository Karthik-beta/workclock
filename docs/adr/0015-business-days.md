# 0015. Business days

- Status: Proposed
- Date: 2026-12-04

## Context

The most common request in this space, upstream
[seppemans/businesstimedelta#3](https://github.com/seppemans/businesstimedelta/issues/3)
included, is counting business days: is a date a business day, how many lie
between two dates, and which date comes ten business days after another.
workclock measures working time as a duration, and DESIGN.md has listed
business days as out of scope since 0.1.0.

A schedule already decides which dates are worked, so business days could
follow from it instead of from a separate calendar. What makes a date a
business day is less obvious than it looks:

- With 22:00–06:00 Mon–Fri, working time falls on Saturday morning and not on
  Monday morning. A definition by calendar time makes Saturday a business day.
- With 00:00–00:00 Mon–Fri, one period runs from Monday to Saturday. A
  definition by period starts makes only Monday a business day.
- A holiday removes calendar time only, so with a night shift and a holiday on
  Tuesday, Tuesday's shift keeps its hours after midnight.
- Rules can use different zones, and a date has to be read in one of them.

Options considered for when a date `D` is a business day:

1. **Calendar time:** `W` has working time between 00:00 on `D` and 00:00 on
   the next date, in the schedule's zone.
2. **Period starts:** a period of working time starts on `D`.
3. **Shift dates:** a WorkDay shift or SpecialDay block whose own date is `D`,
   in its own rule's zone, keeps some working time after breaks and holidays.
   This is how special days already assign a shift to a date
   ([ADR 0011](0011-special-days.md)).

## Decision

Proposed for 0.4.0, to be accepted or revised before any code:

- Define business days by shift dates (option 3). It gives Monday to Friday for
  night shifts and for round-the-clock weekdays, and it agrees with how special
  days replace shifts.
- Read dates as calendar dates, as special days do, and take the schedule's
  default zone wherever a date has to be produced from an instant.
- Add `is_business_day(date)`, `business_days(a, b)` (the number of business
  days in `[a, b)`, signed like `between`) and `add_business_days(date, n)`
  in all three bindings, with examples in DESIGN.md first.
- Bound every search as other searches are bounded.

Open questions:

- Whether a date whose shift loses all its hours on that date to a holiday,
  but keeps hours after midnight, is a business day. Option 3 says yes.
- Whether a minimum amount of working time should make a date count, such as
  excluding a 30-minute special day.
- Whether `add_business_days` on a non-business date counts that date.

## Consequences

- DESIGN.md's two questions become three, and the scope note changes.
- The engine has to keep track of which shift each block came from, which it
  does not today after subtracting time off, so this is the largest change to
  the engine since 0.1.0.
- `workclock.compat` does not change; businesstimedelta has no business days.
