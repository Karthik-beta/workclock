# 0015. Business days

- Status: Accepted
- Date: 2026-12-08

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

Accepted for 0.4.0, with the API extended to the roll conventions, cut-off
dates and the hours of one date:

- Business days are defined by shift dates (option 3). A WorkDay shift's date
  is the date it starts on in its own rule's zone; a SpecialDay block's date
  is the special date. `D` is a business day when one of those blocks keeps
  working time after breaks and holidays are removed.
- Dates are calendar dates, as for special days, and the schedule's default
  zone is used wherever a date is read from an instant.
- `hours_on(date)` returns that working time, so a date is a business day
  exactly when `hours_on` is not empty.
- `is_business_day(date)`, `business_days(a, b)` and
  `add_business_days(date, n, roll)` in all three bindings, with batch forms
  in Python and JavaScript, and `business_date_of(t, cutoff)` for the date an
  instant counts towards.
- `business_days(a, b)` counts `[a, b)` and is negative when `b < a`, as in
  NumPy and QuantLib, so counts over consecutive ranges add up.
- `add_business_days(d, n)` never counts `d` when `n != 0`. With `n == 0` it
  rolls `d` by `roll`: following (the default), preceding, modified following
  or modified preceding, the ISDA names that NumPy and QuantLib use.
- JavaScript takes `YYYY-MM-DD` strings or `Temporal.PlainDate` and returns
  `YYYY-MM-DD` strings. Python takes and returns `datetime.date`. Neither
  accepts an instant type where a date is meant.
- `add_business_days` and `business_date_of` use the same search bound as
  `add`; `business_days` and `hours_on` need none.

The open questions are answered as follows:

- A date whose shift loses its hours before midnight to a holiday but keeps
  hours after midnight is a business day.
- No minimum amount of working time: any working time counts, as in
  business-time-primitives, the one other library that dates shifts.
- `add_business_days` on a non-business date with `n != 0` does not count
  that date, so starting on Saturday gives the same answer as starting on the
  Friday before.

DESIGN.md's [Business days](../../DESIGN.md#business-days) section has an
example for each rule.

## Consequences

- DESIGN.md's two questions become three, and the scope note changes.
- The engine produces each date's shifts and removes time off from them
  separately from the merged working time, so blocks do not have to carry
  their dates through `union`.
- `workclock.compat` does not change; businesstimedelta has no business days.
