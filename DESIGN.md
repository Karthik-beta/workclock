# workclock design

This document specifies what workclock computes. Every edge case has an
example with an ID, and every example becomes a test in each binding it
applies to.

Unless stated otherwise, examples use the week of Monday 2026-01-05, times are
UTC, and `9–17 Mon–Fri` means a WorkDay rule from 09:00 to 17:00 on Monday to
Friday.

## Scope

workclock answers two questions:

- How much working time lies between two instants?
- Which instant is reached after adding or subtracting an amount of working
  time?

From 0.3.0 it also answers two questions that follow from the same working
time: whether an instant is working time, and which periods of working time
lie inside a range.

From 0.5.0 it also answers when working time next starts or ends, and when it
last did ([ADR 0023](docs/adr/0023-status-and-next-change.md)), and takes
holidays that come back every year ([Recurring holidays](#recurring-holidays)).
Two schedules can be combined into one, such as the hours that two offices
share ([Combined schedules](#combined-schedules)).
[Schedule format v1](spec/schedule-v1.md) describes both rule schedules and
combinations as versioned JSON.

From 0.4.0 it also counts and adds business days, the dates that have
working time of their own ([Business days](#business-days),
[ADR 0015](docs/adr/0015-business-days.md)), which upstream
[seppemans/businesstimedelta#3](https://github.com/seppemans/businesstimedelta/issues/3)
asks for.

Not in 0.4.0: converting a duration into business days or weeks.

## Model

- An **instant** is an absolute point in time. Inputs from every binding are
  converted to instants before any calculation.
- A **duration** is elapsed real time, not wall-clock time. It can be negative.
- A **block** is a half-open interval of instants, `[start, end)`.
- A **rule** produces blocks. It is either *available* (working time) or
  *time off*. A special day is available, and also replaces the WorkDay
  shifts that start on its dates.
- A **schedule** combines rules. Its working time is the union of all
  available blocks, without the shifts that special days replace, minus the
  union of all time-off blocks.
- A **period** is a maximal block of working time.

Every operation is defined on that working-time set, so the order in which
rules are given never matters.

## Rules

### WorkDay

`start`, `end`, `days` and a time zone (`time_zone` in Rust and Python,
`timeZone` in JavaScript). compat's `WorkDayRule` keeps upstream's names,
`start_time`, `end_time` and `working_days`.

- For each local date whose weekday is in `days`, the rule produces the block
  from `start` on that date to `end`.
- If `end <= start`, the shift is overnight and `end` falls on the next date.
  `start == end` is therefore a 24-hour shift.
- A shift belongs to the weekday it starts on: a Friday 22:00–06:00 shift runs
  into Saturday, and no shift ends on Monday morning unless one starts on
  Sunday.
- A shift already in progress at the query instant counts from that instant.

| ID | Schedule | Query | Result |
|---|---|---|---|
| O1 | 22–06 Mon–Fri | `between(Mon 22:00, Tue 06:00)` | 8h |
| O2 | 22–06 Mon–Fri | `add(Mon 22:00, 4h)` | Tue 02:00 |
| O3 | 22–06 Mon–Fri | `sub(Tue 06:00, 4h)` | Tue 02:00 |
| O4 | 22–06 Mon–Fri | `add(Tue 02:00, 1h)` (Monday's shift in progress) | Tue 03:00 |
| O5 | 22–06 Mon–Fri | `between(Sat 00:00, Sat 06:00)` (Friday's shift) | 6h |
| O6 | 22–06 Mon–Fri | `between(Mon 00:00, Mon 06:00)` (no Sunday shift) | 0h |
| O7 | 00–00 Mon–Sun | `between(Mon 00:00, next Mon 00:00)` | 168h |
| O8 | 00–00 Mon–Fri | `between(Mon 00:00, next Mon 00:00)` | 120h |
| O9 | 09–09 Mon–Fri | `between(Mon 12:00, Tue 12:00)` | 24h |

O1–O3 are the cases businesstimedelta 1.0.1 gets wrong (0h, Wed 02:00 and
`OverflowError`).

### Break

Same shape as WorkDay, including overnight breaks, but time off. A break
outside working time has no effect.

| ID | Schedule | Query | Result |
|---|---|---|---|
| K1 | 9–17 Mon–Fri, break 12–13 Mon–Fri | `between(Mon 09:00, Mon 17:00)` | 7h |
| K2 | same | `between(Mon 12:30, Mon 14:00)` (starts inside the break) | 1h |
| K3 | same | `add(Mon 11:30, 1h)` | Mon 13:30 |
| K4 | same | `add(Mon 12:30, 30m)` | Mon 13:30 |
| K5 | same | `sub(Mon 13:30, 1h)` | Mon 11:30 |
| K6 | 08–17 Mon–Fri, break 12–13 | `between(Mon 2020-02-10 08:00, Mon 09:00)` | 1h ([moment-business-time #42](https://github.com/lennym/moment-business-time/issues/42)) |

### Holidays

A set of local dates in a time zone. Each date removes the block from 00:00 on
that date to 00:00 on the next date, so a holiday on a DST transition day is
shorter or longer than 24 hours by the size of the change (usually one hour).

Holiday dates are converted into a set once, when the schedule is built.
Bindings never call back into Python or JavaScript per date. A python-holidays
object passed to the typed Python `Holidays` therefore contributes only the
years it already holds; create it with `years=...`. One that holds no years
lists no dates, so `Holidays` raises `ValueError` for it.

A holiday removes calendar time, not whole shifts. An overnight shift that
crosses into a holiday loses only the part after midnight; a shift that starts
on a holiday keeps the part after the next midnight.

| ID | Schedule | Query | Result |
|---|---|---|---|
| H1 | 9–17 Mon–Fri, holiday Wed 2026-01-07 | `between(Mon 09:00, Sat 00:00)` | 32h |
| H2 | same | `add(Tue 16:00, 2h)` | Thu 10:00 |
| H3 | same | `between(Wed 12:00, Thu 12:00)` (starts inside the holiday) | 3h |
| H4 | same | `between(Mon 2027-01-04 09:00, 17:00)` (after the last holiday) | 8h |
| HO1 | 22–06 Mon–Fri, holiday Tue 2026-01-06 | `between(Mon 22:00, Tue 06:00)` | 2h |
| HO2 | same | `between(Tue 22:00, Wed 06:00)` | 6h |
| HO3 | same | `add(Mon 22:00, 3h)` | Wed 01:00 |

### Recurring holidays

`HolidayRules` is a set of holidays that come back every year, and
`expand(years)` turns it into `Holidays` for the years a schedule needs
([ADR 0021](docs/adr/0021-recurring-holiday-rules.md)). The schedule only ever
sees dates, so nothing else in this document changes.

A `RecurringHoliday` finds one date in a year, or none:

- `fixed`: a month and day. 29 February exists in leap years only (RH2).
- `nth_weekday`: the 1st to 5th of a weekday in a month. A month with only four
  of them has no 5th (RH4).
- `last_weekday`: the last of a weekday in a month.
- `weekday_before` and `weekday_after`: the closest weekday strictly before or
  after a month and day, never that day itself (RH8, RH9).
- `easter` and `orthodox_easter`: from 100 days before to 100 days after Easter
  Sunday. Western Easter follows the Gregorian rules in every year, also before
  1583; Orthodox Easter follows the Julian rules and is converted to a
  Gregorian date.

`first_year` and `last_year` limit the years in which the holiday is looked
for, and both are included (RH11).

The observed policy of the set says what happens to a holiday that falls on the
weekend, Saturday and Sunday unless other days are given:

- `none`, the default, keeps its date.
- `next` and `previous` move it to the next or previous free day, and `nearest`
  to the closer of the two, or to the later one if they are equally close
  (RH17). A day is free if it is neither on the weekend nor a holiday.
- Holidays on other days keep their dates. Those on the weekend then move in
  date order, so Christmas Day on a Saturday and Boxing Day on a Sunday get a
  day each (RH13–RH15).
- A holiday that moves leaves its own date. Two that fall on one date are one
  holiday (RH22).

`expand` returns the dates that fall in the given years once observed. It also
works out the year before and after each one, so a holiday that is observed, or
falls, across New Year counts in the year of its final date (RH10, RH18–RH20).

A month, day, `n` or offset that no year has, and a weekend of all seven days,
are errors: `InvalidHolidayRule` in Rust, `ValueError` in Python and
`RangeError` in JavaScript. Years outside -9999 to 9999 have no dates in Rust
and are the same errors in JavaScript; in Python, whose dates start in year 1,
years outside 1 to 9999 are.

| ID | Holidays | Observed | Years | Result |
|---|---|---|---|---|
| RH1 | 25 December | none | 2026–2028 | 2026-12-25, 2027-12-25, 2028-12-25 |
| RH2 | 29 February | none | 2024–2028 | 2024-02-29, 2028-02-29 |
| RH3 | 4th Thursday of November | none | 2026 | 2026-11-26 |
| RH4 | 5th Monday of August | none | 2026–2028 | 2026-08-31, 2027-08-30 |
| RH5 | last Monday of May | none | 2026–2027 | 2026-05-25, 2027-05-31 |
| RH6 | Easter -2 and Easter +1 | none | 2026 | 2026-04-03, 2026-04-06 |
| RH7 | Orthodox Easter +1 | none | 2026–2027 | 2026-04-13, 2027-05-03 |
| RH8 | Monday before 25 May | none | 2026–2027 | 2026-05-18, 2027-05-24 |
| RH9 | Saturday after 19 June | none | 2026–2027 | 2026-06-20, 2027-06-26 |
| RH10 | Friday before 1 January | none | 2025 | 2025-12-26 |
| RH11 | 19 June, 2021 to 2022 | none | 2019–2024 | 2021-06-19, 2022-06-19 |
| RH12 | 25 and 26 December | none | 2021 | Sat 2021-12-25, Sun 2021-12-26 |
| RH13 | same | nearest | 2021 | Fri 2021-12-24, Mon 2021-12-27 |
| RH14 | same | next | 2021 | Mon 2021-12-27, Tue 2021-12-28 |
| RH15 | same | previous | 2021 | Thu 2021-12-23, Fri 2021-12-24 |
| RH16 | same | next | 2022 | Mon 2022-12-26, Tue 2022-12-27 |
| RH17 | 24 and 25 December | nearest | 2021 | Fri 2021-12-24, Mon 2021-12-27 |
| RH18 | 1 January | nearest | 2021 | Fri 2021-01-01, Fri 2021-12-31 |
| RH19 | same | nearest | 2022 | none |
| RH20 | 31 December and 1 January | next | 2023 | Mon 2023-01-02, Tue 2023-01-03 |
| RH21 | 25 December | next, weekend Fri–Sat | 2026 | Sun 2026-12-27 |
| RH22 | 1 May and Easter +39 | none | 2008 | 2008-05-01 |
| RH23 | US federal holidays | nearest | 2021–2030 | the dates the [US Office of Personnel Management](https://www.opm.gov/policy-data-oversight/pay-leave/federal-holidays/) lists, without Inauguration Day |
| RH24 | England and Wales bank holidays | next | 2024–2029 | the dates [GOV.UK](https://www.gov.uk/bank-holidays) lists |
| RH25 | 1 of month 13 | none | 2026 | error |
| RH26 | 30 February | none | 2026 | error |
| RH27 | 6th Monday of May | none | 2026 | error |
| RH28 | Easter +101 | none | 2026 | error |
| RH29 | 1 January | none, weekend Mon–Sun | 2026 | error |

### SpecialDay

`start`, `end`, `dates` and a time zone. A special day gives some dates other
working hours, such as a short day before a holiday.

- For each local date in `dates`, the rule produces the block from `start` on
  that date to `end`, exactly as WorkDay does for a matching weekday: if
  `end <= start` the block is overnight, so `start == end` is 24 hours, and
  DST changes resolve the same way.
- A WorkDay shift whose date is a date of any SpecialDay rule is not
  produced. A shift's date is the local date it starts on in its own
  WorkDay's zone, and it is compared with `dates` as a calendar date, whatever
  the special day's zone (S18).
- A shift that starts on the date before and runs into a special date is kept
  (S6).
- Breaks and holidays still apply: on a holiday in the same zone a special
  day adds no time before the next midnight (S11).
- Several SpecialDay rules on one date add up, which is how split hours are
  written (S13). Duplicate dates are ignored, and a rule without dates has no
  effect.

Working time is therefore the WorkDay shifts that do not start on a special
date, plus the SpecialDay blocks, minus the breaks and holidays.

| ID | Schedule | Query | Result |
|---|---|---|---|
| S1 | 9–17 Mon–Fri, special day 8–12 on Wed 2026-01-07 | `between(Wed 00:00, Thu 00:00)` | 4h |
| S2 | same | `add(Tue 16:00, 2h)` | Wed 09:00 |
| S3 | same | `sub(Thu 10:00, 2h)` | Wed 11:00 |
| S4 | 9–17 Mon–Fri, special day 10–14 on Sat 2026-01-10 | `between(Fri 16:00, Mon 2026-01-12 10:00)` | 6h |
| S5 | same | `add(Fri 17:00, 2h)` | Sat 12:00 |
| S6 | 22–06 Mon–Fri, special day 22–02 on Tue 2026-01-06 | `between(Tue 00:00, Tue 06:00)` (Monday's shift) | 6h |
| S7 | same | `between(Tue 22:00, Wed 06:00)` | 4h |
| S8 | same | `add(Tue 05:00, 2h)` | Tue 23:00 |
| S9 | 9–17 Mon–Fri, break 12–13 Mon–Fri, special day 8–14 on Wed 2026-01-07 | `between(Wed 00:00, Thu 00:00)` | 5h |
| S10 | same | `next_period(Wed 12:30)` (inside the break) | Wed 13:00–14:00 |
| S11 | 9–17 Mon–Fri, holiday Wed 2026-01-07, special day 8–12 on Wed 2026-01-07 | `between(Wed 00:00, Thu 00:00)` | 0h |
| S12 | same | `add(Tue 16:00, 2h)` | Thu 10:00 |
| S13 | 9–17 Mon–Fri, special days 8–12 and 14–18 on Wed 2026-01-07 | `between(Wed 00:00, Thu 00:00)` | 8h |
| S14 | same | `next_period(Wed 12:00)` | Wed 14:00–18:00 |
| S15 | same | `previous_period(Wed 14:00)` | Wed 08:00–12:00 |
| S16 | 9–17 Mon–Fri America/New_York, special day 01:00–05:00 on Sun 2026-03-08 and Sun 2026-11-01 | `between(Sun 2026-03-08 00:00 EST, Mon 00:00 EDT)` | 3h |
| S17 | same | `between(Sun 2026-11-01 00:00 EDT, Mon 00:00 EST)` | 5h |
| S18 | 9–17 Mon–Fri Asia/Kolkata, special day 10–12 on Wed 2026-01-07 in America/New_York | `between(Wed 00:00, Thu 00:00)` | 2h |
| S19 | special day 8–12 on Wed 2026-01-07 only | build | no-working-time error |
| S20 | 9–17 Mondays only, break 12–13 Mondays only, special day 12–13 on every Monday from 2026-01-12 to 2027-03-15 (62 dates) | `add(Tue 2026-01-06 00:00, 1h)` | Mon 2027-03-22 10:00 |
| S21 | same | `sub(Mon 2027-03-22 09:00, 1h)` | Mon 2026-01-05 16:00 |

In S6–S8, Monday's shift runs into Tuesday and is kept, and Tuesday's shift is
replaced by the shorter special night. In S16 the special day loses an hour to
the spring change and in S17 gains one at the autumn change, like D1 and D2.
In S18 Kolkata's Wednesday shift starts at 22:30 on Tuesday in New York, but
its own date is Wednesday, so the special day replaces it; only the special
day's 15:00–17:00 UTC remains. In S20 every special Monday falls inside the
break, so no Monday from 2026-01-12 to 2027-03-15 is worked. The gap of 440
days is longer than 366 days but inside the search bound of 366 + 7 × 62 = 800
days ([Errors and termination](#errors-and-termination)).

### Combining rules

Available blocks are merged, so overlapping rules never count time twice.
WorkDay shifts that start on a special date are left out before merging, and
time-off blocks are subtracted after merging, so breaks and holidays apply on
special days too.

| ID | Schedule | Query | Result |
|---|---|---|---|
| U1 | 9–17 Mon–Fri and 13–20 Mon–Fri | `between(Mon 00:00, Tue 00:00)` | 11h |

### Time zones of rules

Each rule has its own time zone. A schedule has a default zone, and rules
without an explicit zone inherit it. Holidays in particular default to the
schedule's zone, not UTC: a UTC holiday under a Los Angeles workday removes
16:00 the day before to 16:00 on the holiday, which is the mismatch behind
upstream
[seppemans/businesstimedelta#9](https://github.com/seppemans/businesstimedelta/issues/9).

| ID | Schedule | Query | Result |
|---|---|---|---|
| Z1 | 9–17 Mon–Fri Asia/Kolkata, holiday 2026-01-26 | `between(2026-01-26T03:30Z, 2026-01-26T11:30Z)` | 0h |
| Z2 | same | `add(Fri 2026-01-23T11:00Z, 1h)` | 2026-01-27T04:00Z (Tue 09:30 IST) |
| Z3 | 9–17 Mon–Fri America/Los_Angeles, holiday 2026-01-26 in the schedule's zone | `between(Mon 09:00 PST, Mon 17:00 PST)` | 0h |
| Z4 | same, holiday explicitly in UTC | same | 1h |
| Z5 | 9–18 Mon–Fri America/Santiago, break 12–13 | `between(2016-01-18 09:00, 18:00)` in America/Los_Angeles | 4h |

## Operations

Let `W` be the schedule's working time and `|W ∩ [a, b)|` the working time
inside `[a, b)`.

### between(a, b)

- `a <= b`: `|W ∩ [a, b)|`.
- `a > b`: `-between(b, a)`. The result is signed, like `b - a` for plain
  timedeltas, which resolves upstream
  [seppemans/businesstimedelta#12](https://github.com/seppemans/businesstimedelta/issues/12).
- `between(a, a)` is zero.

| ID | Schedule | Query | Result |
|---|---|---|---|
| B1 | 9–17 Mon–Fri | `between(Mon 10:00, Mon 12:00)` | 2h |
| B2 | same | `between(Fri 16:00, next Mon 10:00)` | 2h |
| B3 | same | `between(Sat 10:00, Sun 10:00)` | 0h |
| B4 | same | `between(Mon 12:00, Mon 10:00)` | -2h |
| B5 | same | `between(Mon 10:00, Mon 10:00)` | 0h |

### add(t, d) and sub(t, d)

- `d > 0`: `add` returns the earliest instant `x >= t` with
  `|W ∩ [t, x)| = d`. `sub` returns the latest instant `x <= t` with
  `|W ∩ [x, t)| = d`.
- `d = 0`: both return `t` unchanged, even outside working time.
- `d < 0`: `add(t, d) = sub(t, -d)` and `sub(t, d) = add(t, -d)`.

Because `add` returns the *earliest* such instant, a result that exhausts a
period lands on the period's end, not on the start of the next period (A2).
For `sub` the result lands on a period's start.

For every `t` and `d`, `between(t, add(t, d)) = d`. The reverse,
`sub(add(t, d), d) = t`, holds for `d > 0` only when `t` is inside working
time: from outside, `sub` lands on the start of the working time that `add`
consumed (A4 then A9). It always holds for `d = 0`. For `d < 0` it holds only
when working time runs up to `t`, so not at a period's start: on 9–17 Mon–Fri,
`add(Mon 09:00, -1h)` is Fri 16:00, and `sub` of `-1h` from that is Fri 17:00.

| ID | Schedule | Query | Result |
|---|---|---|---|
| A1 | 9–17 Mon–Fri | `add(Mon 10:00, 2h)` | Mon 12:00 |
| A2 | same | `add(Mon 16:00, 1h)` | Mon 17:00 |
| A3 | same | `add(Mon 17:00, 1h)` | Tue 10:00 |
| A4 | same | `add(Sat 10:00, 1h)` | Mon 2026-01-12 10:00 |
| A5 | same | `add(Sat 10:00, 0h)` | Sat 10:00 |
| A6 | same | `add(Mon 10:00, -2h)` | Fri 2026-01-02 16:00 |
| A7 | same | `sub(Tue 09:00, 1h)` | Mon 16:00 |
| A8 | same | `sub(Sat 10:00, 0h)` | Sat 10:00 |
| A9 | same | `sub(Mon 2026-01-12 10:00, 1h)` | Mon 2026-01-12 09:00 |
| A10 | same | `sub(Sat 10:00, 1h)` | Fri 16:00 |
| A11 | 9–17 Mon–Fri, break 12–13 | `add(Mon 12:30, 0h)` (inside the break) | Mon 12:30 |

### next_period(t) and previous_period(t)

Both return a period as `[start, end)`: a `Range<Timestamp>` in Rust, a
`(start, end)` tuple in the `tzinfo` of `t` in Python, and `{ start, end }`
`Date`s from `nextPeriod` and `previousPeriod` in JavaScript.

- `next_period(t)` returns the period that contains `t`, starting at `t`, or
  else the first period that starts after `t`. A period that ends at `t` does
  not contain it (P6).
- `previous_period(t)` returns the period that contains the instant just
  before `t`, ending at `t`, or else the last period that ends before `t`. A
  period that starts at `t` is skipped (P8).
- A period is a maximal stretch of working time, whichever rules produce it:
  an overnight shift is one period across midnight (P9), and shifts that touch
  or overlap form one period (P11, P12). Breaks and holidays split working
  time into separate periods (P13–P18).
- A period is capped at the search bound: `next_period` returns at most the
  bound from the period's start, and `previous_period` at most the bound up to
  its end (P19–P21). Only round-the-clock schedules have periods that long.
- `next_period` fails with the no-working-time error if no period starts
  within the search bound after `t`, and `previous_period` if none ends within
  the bound before `t` (P22, P23).
- If the search reaches the end of the supported range (the start, for
  `previous_period`) before finding working time, the result is the
  out-of-range error (P24). A period that runs into either end of the range
  stops there.

| ID | Schedule | Query | Result |
|---|---|---|---|
| P1 | 9–17 Mon–Fri | `next_period(Mon 10:00)` | Mon 10:00–17:00 |
| P2 | same | `previous_period(Mon 10:00)` | Mon 09:00–10:00 |
| P3 | same | `next_period(Sat 10:00)` | Mon 2026-01-12 09:00–17:00 |
| P4 | same | `previous_period(Sat 10:00)` | Fri 09:00–17:00 |
| P5 | same | `next_period(Mon 09:00)` | Mon 09:00–17:00 |
| P6 | same | `next_period(Mon 17:00)` | Tue 09:00–17:00 |
| P7 | same | `previous_period(Mon 17:00)` | Mon 09:00–17:00 |
| P8 | same | `previous_period(Tue 09:00)` | Mon 09:00–17:00 |
| P9 | 22–06 Mon–Fri | `next_period(Mon 23:00)` | Mon 23:00–Tue 06:00 |
| P10 | same | `previous_period(Tue 02:00)` | Mon 22:00–Tue 02:00 |
| P11 | 00–00 Mon–Fri | `next_period(Sat 10:00)` | Mon 2026-01-12 00:00–Sat 2026-01-17 00:00 |
| P12 | 9–17 Mon–Fri and 13–20 Mon–Fri | `next_period(Mon 10:00)` | Mon 10:00–20:00 |
| P13 | 9–17 Mon–Fri, break 12–13 | `next_period(Mon 12:30)` (inside the break) | Mon 13:00–17:00 |
| P14 | same | `previous_period(Mon 12:30)` | Mon 09:00–12:00 |
| P15 | 9–17 Mon–Fri, holiday Wed 2026-01-07 | `next_period(Tue 17:00)` | Thu 09:00–17:00 |
| P16 | same | `previous_period(Thu 09:00)` | Tue 09:00–17:00 |
| P17 | 22–06 Mon–Fri, holiday Tue 2026-01-06 | `next_period(Mon 22:00)` | Mon 22:00–Tue 00:00 |
| P18 | same | `next_period(Tue 00:00)` | Wed 00:00–06:00 |
| P19 | 00–00 Mon–Sun | `next_period(Mon 10:00)` | Mon 10:00–Wed 2027-01-06 10:00 (366 days) |
| P20 | 00–00 Mon–Sun, holiday Thu 2027-01-14 | `next_period(Mon 00:00)` | Mon 00:00–Wed 2027-01-13 00:00 (373 days) |
| P21 | same | `previous_period(Mon 2028-01-24 00:00)` | Sat 2027-01-16 00:00–Mon 2028-01-24 00:00 (373 days) |
| P22 | 9–10 every day Etc/GMT+3, break 9–10 every day America/Sao_Paulo | `next_period(Fri 2021-01-01 00:00)` | no-working-time error |
| P23 | same | `previous_period(Fri 2021-01-01 00:00)` | no-working-time error |
| P24 | 9–17 Mon–Fri | `next_period(Thu 9999-12-30 18:00)` | out-of-range error |

In P20 and P21 the holiday makes the bound 373 days, and each period would
otherwise run one day past it. P22's schedule builds because the break missed
the shift while Sao Paulo kept summer time; since Brazil dropped it in 2019,
the break covers the whole shift.

### is_working(t)

`is_working(t)` is true if `t` is working time, that is, if `t` lies in `W`.
Because blocks are half-open, a period's start is working time and its end is
not (W2, W3). It returns a boolean and never fails for an instant inside the
supported range: `is_working` in Rust and Python, `isWorking` in JavaScript.

| ID | Schedule | Query | Result |
|---|---|---|---|
| W1 | 9–17 Mon–Fri | `is_working(Mon 10:00)` | true |
| W2 | same | `is_working(Mon 09:00)` | true |
| W3 | same | `is_working(Mon 17:00)` | false |
| W4 | same | `is_working(Sat 10:00)` | false |
| W5 | 9–17 Mon–Fri, break 12–13 | `is_working(Mon 12:30)` (inside the break) | false |
| W6 | 22–06 Mon–Fri | `is_working(Tue 02:00)` (Monday's shift) | true |
| W7 | 9–17 Mon–Fri, holiday Wed 2026-01-07 | `is_working(Wed 10:00)` | false |
| W8 | 9–17 Mon–Fri, special day 10–14 on Sat 2026-01-10 | `is_working(Sat 11:00)` | true |

For every `t`, `is_working(t)` is true exactly when `next_period(t)` starts at
`t`.

### status(t), next_change(t) and previous_change(t)

These answer "is it open now, and until when?". The status at `t` is open if
`is_working(t)` is true and closed otherwise, and a change is an instant at
which the status differs from the status just before it.

- `status(t)` returns open with the instant it closes, or closed with the
  instant it opens. That instant is `next_change(t)`.
- `next_change(t)` returns the first change after `t`, never `t` itself (ST5).
- `previous_change(t)` returns the last change at or before `t`, which is `t`
  itself when a period starts or ends there (ST8, ST9).
- Changes are the starts and ends of periods, so there is none where shifts
  touch or overlap (ST14, ST15).
- A change further from `t` than the search bound is absent, not an error;
  one exactly at the bound is returned (ST20–ST27, ST30–ST33).
- The ends of the supported range are not changes, so a change that would lie
  beyond them is absent too (ST28, ST29).

These operations never fail for an instant inside the supported range, except
that Python raises `OutOfRangeError` for a change that `datetime` cannot hold,
as it does for every result.

In Rust `status` returns a `Status`, `Open { closes_at }` or
`Closed { opens_at }`, and the other two an `Option<Timestamp>`. Python returns
a frozen `Status` with `is_open`, `closes_at` and `opens_at`, and `datetime`s in
the `tzinfo` of `t`. JavaScript returns `{ isOpen: true, closesAt }` or
`{ isOpen: false, opensAt }`, and `Date`s. An absent change is `None`, or `null`
in JavaScript.

| ID | Schedule | Query | Result |
|---|---|---|---|
| ST1 | 9–17 Mon–Fri | `status(Mon 10:00)` | open, closes Mon 17:00 |
| ST2 | same | `status(Mon 09:00)` | open, closes Mon 17:00 |
| ST3 | same | `status(Mon 17:00)` | closed, opens Tue 09:00 |
| ST4 | same | `status(Sat 10:00)` | closed, opens Mon 2026-01-12 09:00 |
| ST5 | same | `next_change(Mon 09:00)` | Mon 17:00 |
| ST6 | same | `next_change(Mon 17:00)` | Tue 09:00 |
| ST7 | same | `previous_change(Mon 10:00)` | Mon 09:00 |
| ST8 | same | `previous_change(Mon 09:00)` | Mon 09:00 |
| ST9 | same | `previous_change(Mon 17:00)` | Mon 17:00 |
| ST10 | same | `previous_change(Sat 10:00)` | Fri 17:00 |
| ST11 | 9–17 Mon–Fri, break 12–13 | `status(Mon 12:30)` | closed, opens Mon 13:00 |
| ST12 | 22–06 Mon–Fri | `status(Tue 02:00)` | open, closes Tue 06:00 |
| ST13 | same | `previous_change(Tue 02:00)` | Mon 22:00 |
| ST14 | 9–13 Mon–Fri and 13–17 Mon–Fri | `status(Mon 10:00)` | open, closes Mon 17:00 |
| ST15 | same | `previous_change(Mon 13:00)` | Mon 09:00 |
| ST16 | 9–17 Mon–Fri, holiday Wed 2026-01-07 | `status(Wed 10:00)` | closed, opens Thu 09:00 |
| ST17 | 22–06 every day America/New_York | `status(Sun 2026-03-08 01:00 EST)` | open, closes Sun 06:00 EDT |
| ST18 | 02:30–04 Sun America/New_York | `next_change(Sun 2026-03-08 01:00 EST)` | Sun 03:30 EDT |
| ST19 | 01:30–03 Sun America/New_York | `previous_change(Sun 2026-11-01 01:45 EST)` | Sun 01:30 EDT |
| ST20 | 00–00 Mon–Sun | `status(Mon 10:00)` | open, never closes |
| ST21 | same | `previous_change(Mon 10:00)` | absent |
| ST22 | 00–00 Mon–Sun, holiday Thu 2027-01-14 | `next_change(Tue 00:00)` | Thu 2027-01-14 00:00 (373 days) |
| ST23 | same | `next_change(Mon 23:59)` | absent |
| ST24 | same | `previous_change(Sun 2028-01-23 00:00)` | Fri 2027-01-15 00:00 (373 days) |
| ST25 | same | `previous_change(Sun 2028-01-23 00:01)` | absent |
| ST26 | 9–10 every day Etc/GMT+3, break 9–10 every day America/Sao_Paulo | `status(Fri 2021-01-01 00:00)` | closed, never opens |
| ST27 | same | `previous_change(Fri 2021-01-01 00:00)` | absent |
| ST28 | 9–17 Mon–Fri | `status(Thu 9999-12-30 18:00)` | closed, never opens |
| ST29 | 00–00 Mon–Sun | `next_change(Thu 9999-12-30 20:00)` | absent |
| ST30 | 00–00 Mon–Sun, holiday Thu 2027-01-14 | `next_change(2026-01-06 00:00:01)` | Thu 2027-01-14 00:00 (373 days minus 1 second) |
| ST31 | same | `next_change(2026-01-05 23:59:59)` | absent (373 days plus 1 second away) |
| ST32 | same | `previous_change(2028-01-22 23:59:59)` | Fri 2027-01-15 00:00 (373 days minus 1 second) |
| ST33 | same | `previous_change(2028-01-23 00:00:01)` | absent (373 days plus 1 second away) |

In ST22–ST25 and ST30–ST33 the holiday makes the bound 373 days. The changes
are midnight at the start and end of the holiday. ST26's schedule is that of
P22.

`status_many`, `next_change_many` and `previous_change_many` (`statusMany`,
`nextChangeMany` and `previousChangeMany`) are the batch forms. For a NumPy
array, `status_many` returns an array of booleans, true where open, and an
array of the next changes, and an absent change is `NaT`. For a `Float64Array`,
`nextChangeMany` and `previousChangeMany` return one with `NaN` for an absent
change, and `statusMany` returns the same objects as for an array of instants.

### periods(a, b)

`periods(a, b)` returns the periods of working time inside `[a, b)`, in order,
each clipped to `[a, b)`: the maximal blocks of `W ∩ [a, b)`.

- A period that contains `a` starts at `a`, and one that contains the instant
  just before `b` ends at `b` (R2).
- Periods are maximal as in `next_period`: an overnight shift is one period
  across midnight (R6), touching shifts form one period, and breaks and
  holidays split periods (R5, R9).
- `b <= a` returns no periods (R4, R10). There is no signed form.
- There is no search bound and no cap on a period's length, because the range
  bounds the work (R8). A range without working time returns no periods
  rather than the no-working-time error (R3).
- The sum of the periods' lengths is `between(a, b)` for `a <= b`.

Rust returns an iterator of `Range<Timestamp>`, so a long range is produced
lazily; Python returns a list of `(start, end)` tuples in the `tzinfo` of `a`,
and JavaScript an array of `{ start, end }` `Date`s. Python's `iter_periods`
and JavaScript's `iterPeriods` yield the same periods as they are read.

| ID | Schedule | Query | Result |
|---|---|---|---|
| R1 | 9–17 Mon–Fri | `periods(Mon 00:00, Wed 00:00)` | Mon 09:00–17:00, Tue 09:00–17:00 |
| R2 | same | `periods(Mon 10:00, Tue 12:00)` | Mon 10:00–17:00, Tue 09:00–12:00 |
| R3 | same | `periods(Sat 00:00, Mon 2026-01-12 00:00)` | none |
| R4 | same | `periods(Mon 12:00, Mon 10:00)` | none |
| R5 | 9–17 Mon–Fri, break 12–13 | `periods(Mon 00:00, Tue 00:00)` | Mon 09:00–12:00, Mon 13:00–17:00 |
| R6 | 22–06 Mon–Fri | `periods(Mon 00:00, Wed 00:00)` | Mon 22:00–Tue 06:00, Tue 22:00–Wed 00:00 |
| R7 | 00–00 Mon–Fri | `periods(Mon 00:00, Mon 2026-01-19 00:00)` | Mon 00:00–Sat 00:00, Mon 2026-01-12 00:00–Sat 2026-01-17 00:00 |
| R8 | 00–00 Mon–Sun | `periods(Mon 00:00, Thu 2026-01-15 00:00)` | Mon 00:00–Thu 2026-01-15 00:00 |
| R9 | 9–17 Mon–Fri, holiday Wed 2026-01-07 | `periods(Mon 00:00, Fri 00:00)` | Mon, Tue and Thu, each 09:00–17:00 |
| R10 | 9–17 Mon–Fri | `periods(Mon 10:00, Mon 10:00)` | none |

R8 runs across the engine's weekly chunks, which split the period internally
and are joined again.

### Business days

A **business day** is a calendar date with a shift of its own that keeps
working time. A date `D` is a business day when at least one of these blocks
has working time left after the schedule's breaks and holidays are removed:

- a WorkDay shift whose date is `D`: the shift that starts on `D`, read as a
  local date in its own rule's zone, when `D`'s weekday is one of the rule's
  days and `D` is not a special date;
- a SpecialDay block on `D`.

This is how special days already give a shift its date
([ADR 0011](docs/adr/0011-special-days.md)), and it is the definition in
[ADR 0015](docs/adr/0015-business-days.md):

- A night shift belongs to the date it starts on, so 22–06 Mon–Fri gives
  Monday to Friday, not Tuesday to Saturday (BD3).
- A round-the-clock weekday schedule, 00–00 Mon–Fri, is one period from
  Monday to Saturday, but its business days are still Monday to Friday (BD4).
- A holiday removes calendar time only. A night shift that loses its hours
  before midnight to a holiday keeps the date as long as hours remain after
  midnight (BD6), and loses it when the next date is a holiday too (BD7).
- Any working time counts: there is no minimum length.
- Dates are calendar dates, compared in each rule's own zone as special days
  are (BD11). Where a date has to be read from an instant, the schedule's
  default zone is used.

Every business-day operation follows from `hours_on`: `D` is a business day
exactly when `hours_on(D)` is not empty.

#### hours_on(date)

`hours_on(D)` returns the working time of the shifts and special-day blocks
whose date is `D`, minus breaks and holidays, as periods in order. Pieces that
overlap or touch are merged.

- The periods can run past midnight into the next date (HN2), and they are
  not clipped to `D`.
- Working time covered by shifts of two dates belongs to both, so the periods
  of neighbouring dates can overlap (HN6), and the sum over a range of dates
  is not `between` over that range.
- It never fails for a date in the supported range, and returns no periods
  for a date without a shift.

Rust returns `Vec<Range<Timestamp>>`, Python a list of `(start, end)` tuples
in the schedule's default zone, and JavaScript an array of `{ start, end }`
`Date`s: `hours_on` in Rust and Python, `hoursOn` in JavaScript.

| ID | Schedule | Query | Result |
|---|---|---|---|
| HN1 | 9–17 Mon–Fri, break 12–13 | `hours_on(Mon 2026-01-05)` | Mon 09:00–12:00, Mon 13:00–17:00 |
| HN2 | 22–06 Mon–Fri | `hours_on(Mon 2026-01-05)` | Mon 22:00–Tue 06:00 |
| HN3 | same | `hours_on(Sat 2026-01-10)` (Friday's shift runs into Saturday) | none |
| HN4 | 22–06 Mon–Fri, holiday Tue 2026-01-06 | `hours_on(Tue 2026-01-06)` | Wed 00:00–06:00 |
| HN5 | 00–00 Mon–Fri | `hours_on(Mon 2026-01-05)` | Mon 00:00–Tue 00:00 |
| HN6 | 9–17 Mon–Fri and 22–10 Mon–Fri | `hours_on(Tue 2026-01-06)` | Tue 09:00–17:00, Tue 22:00–Wed 10:00 |
| HN7 | 9–17 Mon–Fri, special day 10–14 on Sat 2026-01-10 | `hours_on(Sat 2026-01-10)` | Sat 10:00–14:00 |

In HN6 Tuesday 09:00–10:00 is also part of Monday's night shift, so it is in
`hours_on(Mon)` too.

#### is_business_day(date)

`is_business_day(D)` is true when `D` is a business day. It never fails for a
date in the supported range: `is_business_day` in Rust and Python,
`isBusinessDay` in JavaScript.

| ID | Schedule | Query | Result |
|---|---|---|---|
| BD1 | 9–17 Mon–Fri | `is_business_day(Mon 2026-01-05)` | true |
| BD2 | same | `is_business_day(Sat 2026-01-10)` | false |
| BD3 | 22–06 Mon–Fri | `is_business_day(Sat 2026-01-10)` | false |
| BD4 | 00–00 Mon–Fri | `is_business_day(Sat 2026-01-10)` | false |
| BD5 | 9–17 Mon–Fri, holiday Wed 2026-01-07 | `is_business_day(Wed 2026-01-07)` | false |
| BD6 | 22–06 Mon–Fri, holiday Tue 2026-01-06 | `is_business_day(Tue 2026-01-06)` | true |
| BD7 | 22–06 Mon–Fri, holidays Tue 2026-01-06 and Wed 2026-01-07 | `is_business_day(Tue 2026-01-06)` | false |
| BD8 | 9–17 Mon–Fri, break 9–17 on Wednesdays | `is_business_day(Wed 2026-01-07)` | false |
| BD9 | 9–17 Mon–Fri, special day 10–14 on Sat 2026-01-10 | `is_business_day(Sat 2026-01-10)` | true |
| BD10 | 9–17 Mon–Fri, break 12–13, special day 12–13 on Wed 2026-01-07 | `is_business_day(Wed 2026-01-07)` | false |
| BD11 | 9–17 Mon–Fri Asia/Kolkata in a UTC schedule | `is_business_day(Mon 2026-01-05)` | true |

In BD10 the special day replaces Wednesday's shift and falls inside the break,
so Wednesday has no working time of its own. In BD11 Monday's shift starts at
03:30 UTC on Monday, but the date that counts is Monday in Kolkata.

#### business_days(a, b)

`business_days(a, b)` counts business days between two dates:

- `a <= b`: the number of business days in `[a, b)`, so `a` counts and `b`
  does not, as in NumPy's `busday_count` and QuantLib.
- `a > b`: `-business_days(b, a)`. The count is signed like `between`, and
  `business_days(a, b) + business_days(b, c) == business_days(a, c)`.
- There is no search bound, because the range bounds the work.

It returns an integer: `business_days` in Rust and Python, `businessDays` in
JavaScript.

| ID | Schedule | Query | Result |
|---|---|---|---|
| BN1 | 9–17 Mon–Fri | `business_days(Mon 2026-01-05, Mon 2026-01-12)` | 5 |
| BN2 | same | `business_days(Mon 2026-01-12, Mon 2026-01-05)` | -5 |
| BN3 | same | `business_days(Sat 2026-01-10, Mon 2026-01-12)` | 0 |
| BN4 | same | `business_days(Wed 2026-01-07, Wed 2026-01-07)` | 0 |
| BN5 | same | `business_days(Thu 2026-01-08, Sun 2026-01-11)` | 2 |
| BN6 | same | `business_days(Sun 2026-01-11, Thu 2026-01-08)` | -2 |
| BN7 | same | `business_days(2026-01-01, 2026-02-01)` | 22 |
| BN8 | 9–17 Mon–Fri, holiday Wed 2026-01-07 | `business_days(Mon 2026-01-05, Mon 2026-01-12)` | 4 |

#### add_business_days(date, n, roll)

`add_business_days(D, n, roll)` moves by business days:

- `n > 0`: the `n`th business day after `D`. `D` itself is never counted, so
  starting on a weekend gives the same answer as starting on the Friday
  before it (AD3).
- `n < 0`: the `|n|`th business day before `D`.
- `n == 0`: `D` adjusted by `roll`, which defaults to following:
  - **following**: `D` if it is a business day, otherwise the next one;
  - **preceding**: `D` if it is a business day, otherwise the previous one;
  - **modified following**: following, unless that lands in another month
    or finds nothing, then preceding; if preceding finds nothing, the
    following result stands;
  - **modified preceding**: preceding, unless that lands in another month
    or finds nothing, then following; if following finds nothing, the
    preceding result stands.

  `roll` applies only when `n == 0`, as in QuantLib's `advance`.

For a business day `a`, `business_days(a, add_business_days(a, n)) == n`.

Like `add`, it stops with the no-working-time error if it crosses the search
bound without finding a business day, and with the out-of-range error for a
result outside the supported dates (AD9). AD7 and AD8 cross long gaps inside
the bound. Rust takes a `Roll`, Python a
`roll` keyword (`"following"`, `"preceding"`, `"modified_following"`,
`"modified_preceding"`), and JavaScript an optional third argument
(`"following"`, `"preceding"`, `"modifiedFollowing"`, `"modifiedPreceding"`):
`add_business_days` in Rust and Python, `addBusinessDays` in JavaScript.

| ID | Schedule | Query | Result |
|---|---|---|---|
| AD1 | 9–17 Mon–Fri | `add_business_days(Fri 2026-01-09, 1)` | Mon 2026-01-12 |
| AD2 | same | `add_business_days(Mon 2026-01-12, -1)` | Fri 2026-01-09 |
| AD3 | same | `add_business_days(Sat 2026-01-10, 1)` | Mon 2026-01-12 |
| AD4 | same | `add_business_days(Sat 2026-01-10, -1)` | Fri 2026-01-09 |
| AD5 | same | `add_business_days(Mon 2026-01-05, 10)` | Mon 2026-01-19 |
| AD6 | 9–17 Mon–Fri, holiday Wed 2026-01-07 | `add_business_days(Tue 2026-01-06, 1)` | Thu 2026-01-08 |
| AD7 | 9–17 Mondays only, holidays every Monday from 2026-01-12 to 2027-03-15 (62 dates) | `add_business_days(Tue 2026-01-06, 1)` | Mon 2027-03-22 |
| AD8 | 9–17 Mon–Fri, holidays every date from 2026-01-01 to 2035-12-29 | `add_business_days(2026-01-01, 1)` | Mon 2035-12-31 |
| AD9 | 9–17 Mon–Fri | `add_business_days(Fri 9999-12-31, 1)` | out-of-range error |
| RL1 | 9–17 Mon–Fri | `add_business_days(Sat 2026-01-31, 0)` | Mon 2026-02-02 |
| RL2 | same | `add_business_days(Sat 2026-01-31, 0, preceding)` | Fri 2026-01-30 |
| RL3 | same | `add_business_days(Sat 2026-01-31, 0, modified following)` | Fri 2026-01-30 |
| RL4 | same | `add_business_days(Sun 2026-03-01, 0, modified preceding)` | Mon 2026-03-02 |
| RL5 | same | `add_business_days(Sat 2026-01-10, 0, modified following)` | Mon 2026-01-12 |
| RL6 | same | `add_business_days(Wed 2026-01-07, 0, preceding)` | Wed 2026-01-07 |
| RL7 | same | `add_business_days(Sat 2026-01-31, 1, preceding)` | Mon 2026-02-02 |
| RL8 | same | `add_business_days(Sun 2032-02-29, 0, following)` | Mon 2032-03-01 |
| RL9 | same | `add_business_days(Sun 2032-02-29, 0, modified following)` | Fri 2032-02-27 |
| RL10 | same | `add_business_days(Thu 2024-02-29, 0, modified following)` | Thu 2024-02-29 |

#### business_date_of(t, cutoff)

`business_date_of(t, cutoff)` gives the business day that an instant belongs
to, such as the day an order counts towards:

1. Read `t`'s local date and time in the schedule's default zone.
2. With a `cutoff` time, an instant at or after the cutoff counts towards the
   next date (BO2, BO6).
3. Roll that date forward to a business day (BO3, BO4).

Without a cutoff the date is `add_business_days(local date of t, 0)`. Errors
are those of `add_business_days`. `business_date_of` in Rust and Python,
`businessDateOf` in JavaScript, whose cutoff is an `HH:MM` string.

| ID | Schedule | Query | Result |
|---|---|---|---|
| BO1 | 9–17 Mon–Fri America/New_York | `business_date_of(Mon 2026-01-05 10:00 EST)` | Mon 2026-01-05 |
| BO2 | same | `business_date_of(Mon 2026-01-05 16:00 EST, cutoff 15:00)` | Tue 2026-01-06 |
| BO3 | same | `business_date_of(Fri 2026-01-09 16:00 EST, cutoff 15:00)` | Mon 2026-01-12 |
| BO4 | same | `business_date_of(Sat 2026-01-10 10:00 EST)` | Mon 2026-01-12 |
| BO5 | same | `business_date_of(2026-01-06T03:00Z)` (Monday 22:00 in New York) | Mon 2026-01-05 |
| BO6 | same | `business_date_of(Mon 2026-01-05 15:00 EST, cutoff 15:00)` | Tue 2026-01-06 |
| BO7 | 22–06 every day America/New_York | `business_date_of(2026-03-08T06:59:59Z, cutoff 02:30)` (01:59:59 EST) | Sun 2026-03-08 |
| BO8 | same | `business_date_of(2026-03-08T07:00:00Z, cutoff 02:30)` (03:00 EDT) | Mon 2026-03-09 |
| BO9 | same | `business_date_of(2026-11-01T05:45:00Z, cutoff 01:30)` (01:45 EDT) | Mon 2026-11-02 |
| BO10 | same | `business_date_of(2026-11-01T06:15:00Z, cutoff 01:30)` (01:15 EST) | Sun 2026-11-01 |

#### Dates in each binding

Rust takes and returns `jiff::civil::Date`. Python takes and returns
`datetime.date`; a `datetime` is a `TypeError`, since its date depends on a
zone. JavaScript takes `YYYY-MM-DD` strings or `Temporal.PlainDate`, and
returns `YYYY-MM-DD` strings; a `Date` is a `TypeError` for the same reason.
Dates run from `-9999-01-01` to `9999-12-31`, jiff's range.

Python and JavaScript have batch forms that take arrays and return arrays, as
the other batch methods do: `is_business_day_many`, `business_days_many` and
`add_business_days_many` (`isBusinessDayMany`, `businessDaysMany` and
`addBusinessDaysMany`). Python takes lists of `date` or NumPy
`datetime64[D]` arrays and returns lists or NumPy arrays to match; `n` is a
scalar or an array.

## Combined schedules

Two schedules combine into one whose working time is a set operation on theirs
([ADR 0022](docs/adr/0022-combined-schedules.md)). For schedules with working
time `A` and `B`:

- The **intersection** is the time that both work, `A ∩ B`.
- The **union** is the time that at least one works, `A ∪ B`.
- The **difference** is the time of the first outside the second, `A − B`.

Rules:

- `A` and `B` are sets of instants, not clock readings. Each schedule keeps its
  own time zones, and the result is right across DST changes (X1, X2).
- The result has every operation on instants: `between`, `add`, `sub`,
  `next_period`, `previous_period`, `is_working`, `status`, `next_change`,
  `previous_change` and `periods`, with the definitions above and `W` the
  combined set. Periods are maximal in the combined set (X6).
- It has no operation on dates (`hours_on`, `is_business_day`,
  `business_days`, `add_business_days` and `business_date_of`), because no
  single schedule's shifts decide its dates.
- It can be combined again, with a schedule or another combination (X11, X12).
- An empty result is not an error when the schedules are combined. `between`
  is then zero, `periods` is empty, and a search fails as it does for any
  schedule (X13–X17).
- The search bound, which also caps a period's length (X23), is 366 days plus
  seven per holiday date and per distinct special date of every schedule in
  the combination, counted again for each time a schedule appears. The dates
  of each schedule can hide different weeks, so they add up (X20).
- That bound ends every search, also when the schedules overlap rarely, as
  across two DST changes (X18, X19). Time they share only once, on a special
  day, is found within the bound and not beyond it (X21, X22).

Rust has the methods `intersect`, `union` and `minus`, which return a
`CombinedSchedule`. Python has the operators `&`, `|` and `-`, and JavaScript
the methods `intersect`, `union` and `minus`.

Below, "London" and "New York" are 9–17 Mon–Fri in `Europe/London` and
`America/New_York`. Other schedules and all results are in UTC.

| ID | Schedule | Query | Result |
|---|---|---|---|
| X1 | London ∩ New York | `periods(Mon 00:00, Tue 00:00)` | Mon 14:00–17:00 |
| X2 | same | `between(Mon 2026-03-09 00:00, Tue 2026-03-10 00:00)` | 4h (only New York has changed its clocks) |
| X3 | same | `add(Fri 2026-01-09 16:00, 2h)` | Mon 2026-01-12 15:00 |
| X4 | same | `sub(Mon 2026-01-12 14:30, 1h)` | Fri 2026-01-09 16:30 |
| X5 | London ∪ New York | `periods(Mon 00:00, Wed 00:00)` | Mon 09:00–22:00, Tue 09:00–22:00 |
| X6 | 9–17 Mon–Fri ∪ 17–21 Mon–Fri | `next_period(Mon 10:00)` | Mon 10:00–21:00 |
| X7 | same | `next_change(Mon 10:00)` | Mon 21:00 |
| X8 | 00–00 Mon–Sun − 12–14 Wed | `status(Wed 2026-01-07 12:30)` | closed, opens Wed 2026-01-07 14:00 |
| X9 | same | `previous_period(Wed 2026-01-07 13:00)` | Wed 2025-12-31 14:00–Wed 2026-01-07 12:00 |
| X10 | same | `previous_change(Fri 2026-01-09 00:00)` | Wed 2026-01-07 14:00 |
| X11 | (London ∪ New York) − 12–14 Wed | `periods(Wed 2026-01-07 00:00, Thu 2026-01-08 00:00)` | Wed 09:00–12:00, Wed 14:00–22:00 |
| X12 | London − (London ∩ New York) | `periods(Mon 00:00, Tue 00:00)` | Mon 09:00–14:00 |
| X13 | 12–14 Wed − 00–00 Mon–Sun | `between(Mon 00:00, Tue 2027-01-05 00:00)` | 0 |
| X14 | same | `add(Mon 00:00, 1h)` | no-working-time error |
| X15 | same | `add(Mon 00:00, 0)` | Mon 00:00 |
| X16 | same | `status(Wed 2026-01-07 12:30)` | closed, no next change |
| X17 | same | `periods(Mon 00:00, Tue 2027-01-05 00:00)` | none |
| X18 | 13–14 Mon–Fri London ∩ 9–10 Mon–Fri New York | `next_period(Mon 2026-11-02 00:00)` | Mon 2027-03-15 13:00–14:00 |
| X19 | same | `previous_period(Mon 2027-03-01 00:00)` | Fri 2026-10-30 13:00–14:00 |
| X20 | E7's schedule ∩ 9–17 Mondays only, holidays every Monday from 2027-03-22 to 2028-05-22 (62 dates) | `add(Tue 2026-01-06 00:00, 1h)` | Mon 2028-05-29 10:00 |
| X21 | 9–17 Mon–Fri ∩ 9–17 Sat–Sun with special day 9–17 on Mon 2030-01-07 | `next_period(Mon 00:00)` | no-working-time error |
| X22 | same | `next_period(Fri 2029-06-01 00:00)` | Mon 2030-01-07 09:00–17:00 |
| X23 | 00–00 Mon–Sun ∪ 9–17 Mon–Fri | `next_period(Mon 10:00)` | Mon 10:00–Wed 2027-01-06 10:00 (366 days) |
| X24 | same | `next_change(Mon 10:00)` | none |
| X25 | X1's schedule | `between(Fri 2026-01-09 16:59:59.4, Mon 2026-01-12 14:00:00.2)` | 0.8s |
| X26 | same | `add(Fri 2026-01-09 16:59:59.4, 1.2s)` | Mon 2026-01-12 14:00:00.6 |

## Time zones and DST

Rule times are wall-clock times in the rule's zone. Durations are elapsed real
time, so a shift that spans a DST transition is an hour shorter or longer than
its wall-clock length.

When a rule boundary is not a unique local time, it is resolved with the
*compatible* strategy used by jiff's default, RFC 5545 and JavaScript
Temporal:

- **Gap** (spring forward): a time that does not exist moves forward by the
  length of the gap. 02:30 on a day when clocks jump from 02:00 to 03:00
  becomes 03:30.
- **Overlap** (fall back): a time that occurs twice resolves to the earlier
  occurrence.

If resolution leaves a block's start at or after its end, the block is empty
for that day (D8).

All examples use America/New_York unless noted. Clocks jump forward on
Sunday 2026-03-08 and back on Sunday 2026-11-01.

| ID | Schedule | Query | Result |
|---|---|---|---|
| D1 | 22–06 every day | `between(Sat 2026-03-07 22:00 EST, Sun 06:00 EDT)` | 7h |
| D2 | 22–06 every day | `between(Sat 2026-10-31 22:00 EDT, Sun 06:00 EST)` | 9h |
| D3 | 22–06 every day | `add(Sat 2026-03-07 22:00 EST, 7h)` | Sun 2026-03-08 06:00 EDT |
| D4 | 02:30–04:00 Sun | working time on 2026-03-08 | 03:30–04:00 EDT, 0.5h |
| D5 | 01:30–03:00 Sun | working time on 2026-11-01 | 01:30 EDT–03:00 EST, 2.5h |
| D6 | 00–00 every day, Europe/London | `between(Sun 2026-03-29 00:00 GMT, Mon 00:00 BST)` | 23h |
| D7 | 00–00 every day, holiday 2026-03-08 | `between(Sat 2026-03-07 00:00, Tue 2026-03-10 00:00)` | 48h |
| D8 | 02:30–03:00 Sun | working time on 2026-03-08 | none, 0h |
| D9 | 02:00–02:30 Sun | working time on 2026-03-08 | 03:00–03:30 EDT, 0.5h |
| D10 | 03:00–04:30 Sun, Pacific/Chatham | `next_period(2026-09-26T13:00Z)` | Sun 2026-09-27 04:00–04:30 (+13:45), 30min |
| D11 | 03:00–04:00 Sun, Pacific/Chatham | `next_period(2026-04-04T12:00Z)` | Sun 2026-04-05 03:00 (+13:45)–04:00 (+12:45), 2h |
| D12 | 00:05–00:30 Wed, Asia/Kathmandu | `next_period(1985-12-31T18:00Z)` | Wed 1986-01-01 00:20–00:30 (+05:45), 10min |
| D13 | 00–10 every day, Europe/Amsterdam | `add(Sun 2022-10-30 02:00 +02:00, 1h)` | Sun 02:00 +01:00 ([moment-business-time #58](https://github.com/lennym/moment-business-time/issues/58)) |
| D14 | 22–02:30 Sat | `next_period(Sat 2026-03-07 15:00 EST)` | Sat 22:00 EST–Sun 03:30 EDT, 4.5h |
| D15 | 22–01:30 Sat | `next_period(Sat 2026-10-31 16:00 EDT)` | Sat 22:00 EDT–Sun 01:30 EDT, 3.5h |
| D16 | 22–06 Sat, Australia/Sydney | `between(Sat 2026-04-04 20:00 AEDT, Sun 12:00 AEST)` | 9h |
| D17 | 22–06 Sat, Australia/Sydney | `between(Sat 2026-10-03 20:00 AEST, Sun 12:00 AEDT)` | 7h |
| D18 | 22–06 Sat, Australia/Lord_Howe | `between(Sat 2026-04-04 20:00 +11:00, Sun 12:00 +10:30)` | 8.5h |
| D19 | 22–06 Sat, Australia/Lord_Howe | `between(Sat 2026-10-03 20:00 +10:30, Sun 12:00 +11:00)` | 7.5h |

D14 and D15 end an overnight shift inside the gap and the overlap. A
simulator that counts wall-clock minutes gets 4h for both, because it drops
the missing half hour in D14 and counts the repeated half hour twice in D15;
the compatible strategy moves D14's end to 03:30 and keeps D15's end at the
first 01:30. D16 to D19 cover a Southern Hemisphere zone, where clocks go back
in April, and Lord Howe Island, whose DST shift is 30 minutes.

In Chatham, clocks advance from 02:45 to 03:45 in September and return
from 03:45 to 02:45 in April. Kathmandu's 15-minute gap came from a change
in standard time at midnight on 1986-01-01.

## Inputs and precision

| Binding | Instants | Durations | Precision |
|---|---|---|---|
| Rust | `jiff::Timestamp` or `jiff::ZonedDateTime` | `jiff::SignedDuration` | nanoseconds |
| Python | timezone-aware `datetime` | `timedelta` | microseconds |
| JavaScript | `Date`, ISO 8601 string with an offset, `Temporal.Instant` or `Temporal.ZonedDateTime` | number of milliseconds or `Temporal.Duration` | milliseconds |
| C ABI | RFC 3339 string | `seconds` and `nanoseconds` integers | nanoseconds |
| .NET | `DateTimeOffset`, or `DateTime` of kind Utc or Local | `TimeSpan` | 100 nanoseconds |
| Java | `Instant` | `Duration` | nanoseconds |
| Ruby | `Time` | `Integer` or `Rational` seconds, results `Rational` | nanoseconds |

Time zones are IANA names. Python accepts `zoneinfo.ZoneInfo` (via `.key`),
pytz zones (via `.zone`) and `datetime.timezone.utc`, and converts them to
names.

Results combine input instants, input durations and rule boundaries, and a
rule boundary is a wall-clock time shifted by a whole-second UTC offset. Results
are therefore exact at each binding's precision; nothing is rounded.

| ID | Schedule | Query | Result |
|---|---|---|---|
| F1 | 9–17 Mon–Fri | `between(Mon 09:00:00, Mon 09:00:01.5)` | 1.5s |
| F2 | same | `between(Mon 09:00:01.5, Mon 09:00:00)` | -1.5s |
| F3 | 9–17 Mon–Fri, break 12:00:00–12:00:02 Mon–Fri | `between(Mon 11:59:59.4, Mon 12:00:02.2)` | 0.8s |
| F4 | same | `between(Mon 12:00:02.2, Mon 11:59:59.4)` | -0.8s |
| F5 | same | `add(Mon 11:59:59.4, 1.2s)` | Mon 12:00:02.6 |
| F6 | same | `add(Mon 12:00:02.6, -1.2s)` | Mon 11:59:59.4 |
| F7 | same | `sub(Mon 12:00:02.2, 0.8s)` | Mon 11:59:59.4 |

Inputs finer than a binding's precision are rejected rather than truncated:

- Python: NumPy `datetime64` and `timedelta64` values with digits below a
  microsecond raise `ValueError`. So do pandas `Timestamp`s and `Timedelta`s in
  or beside an array or a `Series`; anywhere else they lose those digits with a
  `DeprecationWarning` in 0.7 and raise from 1.0
  ([ADR 0030](docs/adr/0030-python-api-for-1-0.md)).
- JavaScript: rule times and ISO 8601 strings with digits below a millisecond
  raise `RangeError`, and so do instants in a `Float64Array` that are not
  whole milliseconds. Durations must be whole milliseconds within
  ±`Number.MAX_SAFE_INTEGER`, or they raise `RangeError`. Temporal instants
  and durations with digits below a millisecond raise `RangeError` too, and so
  does a `Temporal.Duration` with years, months, weeks or days, because
  working time is elapsed time ([ADR 0014](docs/adr/0014-temporal-inputs-in-javascript.md)).
  Results are always `Date`s and numbers, whatever type the inputs have
  ([ADR 0029](docs/adr/0029-javascript-api-for-1-0.md)).
- Ruby: a `Time` or `Rational` with digits below a nanosecond raises
  `ArgumentError`, and so does a `Float` duration.

The .NET types are coarser than the engine. A result with digits below 100 ns,
which needs a rule time that has them, throws `OutOfRangeException`.

**Naive datetimes.** The typed Python API raises `ValueError` for a datetime
without `tzinfo`, the JavaScript API rejects an ISO string without an offset,
and .NET throws `ArgumentException` for a `DateTime` of unspecified kind. The compatibility layer treats naive datetimes as UTC, as
businesstimedelta does. NumPy `datetime64` values carry no zone, so the Python
batch methods read them as UTC and return `datetime64` results in UTC.
When the first argument of a batch method is a NumPy array, the two arguments
broadcast together under NumPy's rules; lists must have the same length.

**Arrays in Python.** The type of the first argument decides the type of the
result: a NumPy array gives NumPy arrays, a zone-aware pandas `Series` gives a
`Series` in the three methods below, and a sequence gives a list. Any other
array type, such as a pandas `Index` or a Polars `Series`, is read as a
sequence with a `DeprecationWarning` in 0.7 and raises `TypeError` from 1.0.
Beside or inside an array, an instant is a `datetime64` value or an aware
`datetime`, and an amount is a `timedelta` or a `timedelta64` in weeks or a
smaller unit, because months, years and bare numbers have no fixed length.
Strings, naive `datetime`s and `date`s there are read as UTC with a
`DeprecationWarning` in 0.7 and raise from 1.0. `NaT` and masked values raise
`ValueError`.

**pandas.** `between_many`, `add_many` and `sub_many` also take a `Series` with a
zone-aware dtype, converted to UTC and passed down the NumPy path. The result
is a `Series` with the same index: `timedelta64[us]`, or datetimes in the zone
of the input. The second argument is a `Series` with an equal index or a single
value; different indexes raise `ValueError` rather than being aligned. A missing value gives a
missing result, because open tickets are normal in a column, while NumPy arrays
keep rejecting `NaT`. A naive `Series` and digits below a microsecond raise
`ValueError`. pandas is not a dependency.

| ID | Binding | Input | Result |
|---|---|---|---|
| N1 | Python typed | `schedule.between(datetime(2026, 1, 5, 10), aware)` | `ValueError` |
| N2 | JavaScript | `schedule.between("2026-01-05T10:00", "2026-01-05T12:00Z")` | `RangeError` |
| N3 | Python compat | `rule.difference(datetime(2026, 1, 5, 10), datetime(2026, 1, 5, 12))`, 9–17 UTC | 2h |

## Errors and termination

Every search is bounded, and failures are errors, never hangs
([seppemans/businesstimedelta#9](https://github.com/seppemans/businesstimedelta/issues/9)).
Library code does not panic.

- **No working time.** Building a schedule fails if it has no available rule,
  or if its available time minus its breaks is empty over a 14-day reference
  window (Monday 2001-01-01 onward, UTC). Holidays and special days are
  excluded from this check because there are finitely many of them: the check
  counts every WorkDay shift, including those a special day replaces, and no
  special-day block. A schedule whose only available rules are special days
  therefore fails to build (S19).
- **Search bound.** `add`, `sub`, `next_period`, `previous_period`,
  `add_business_days` and `business_date_of` stop
  with the same error if they cross 366 days, plus seven days per holiday
  date and per distinct special date, without finding working time. Without
  holidays and special days, a schedule whose rules share one zone repeats
  every week, except that a DST change can skip a week's working time (D8),
  which happens at most twice a year. A holiday removes one day of calendar
  time, which can hide one week's working time (E7, E8). A special date
  replaces the shifts of one date and adds blocks that end within two dates,
  so like a holiday it can hide at most one week's working time (S20, S21).
  Each date can therefore lengthen a gap by at most a week. After a
  successful build the bound can trip only for schedules whose rules use
  different zones whose DST changes keep them apart for longer than a year,
  or, in theory, for decades of holidays that all fall on the only working
  day.
- **Long walks.** The calendar repeats every 400 years, which is 20,871 whole
  weeks. Offsets repeat with it before 1800 and from 2100 on, because the time
  zone database lists no single changes there. `add`, `sub` and `between`
  evaluate one cycle outside those years, and outside the span of the holidays
  and special dates, and skip the rest, so the result is the same as walking
  every week. The first week of jiff's range is always evaluated: a shift that
  would start on the day before the first date does not exist, so that week can
  hold different working time from the same week of later cycles.
- **Work limit of the C ABI.** A request through the C ABI that needs more than
  a fixed amount of work returns `limit_exceeded` instead of an answer
  ([ADR 0027](docs/adr/0027-work-budget-per-call.md)). The Rust, Python and
  JavaScript APIs have no such limit.
- **Past the last holiday.** Holidays are a finite set; searching beyond the
  last date simply finds no more time off
  ([seppemans/businesstimedelta#8](https://github.com/seppemans/businesstimedelta/issues/8),
  [#10](https://github.com/seppemans/businesstimedelta/issues/10)).
- **Out of range.** A result outside jiff's timestamp range
  (`-009999-01-02T01:59:59Z` to `9999-12-30T22:00:00.999999999Z`) is an
  error, as is a business-day result outside jiff's date range
  (`-009999-01-01` to `9999-12-31`). Python's `datetime` cannot represent
  years before 1. E11 starts at midnight UTC on 0001-01-01.
- **Unknown zone.** An unknown IANA name is an error when the schedule is
  built.

| ID | Schedule | Query | Result |
|---|---|---|---|
| E1 | no rules | build | no-working-time error |
| E2 | 9–17 with no working days | build | no-working-time error |
| E3 | 9–17 Mon–Fri, break 9–17 Mon–Fri | build | no-working-time error |
| E4 | 9–17 Mon–Fri, holidays every date from 2026-01-01 to 2035-12-29 | `add(2026-01-01 00:00, 1h)` | Mon 2035-12-31 10:00 |
| E5 | 9–17 Mon–Fri | `add(Thu 9999-12-30 16:00, 2h)` | out-of-range error |
| E6 | zone `Mars/Olympus_Mons` | build | unknown-zone error |
| E7 | 9–17 Mondays only, holidays every Monday from 2026-01-12 to 2027-03-15 (62 dates) | `add(Tue 2026-01-06 00:00, 1h)` | Mon 2027-03-22 10:00 |
| E8 | same | `sub(Mon 2027-03-22 09:00, 1h)` | Mon 2026-01-05 16:00 |
| E9 | 00–00 Mon–Sun | `add(9999-12-30 21:59, 1min)` | 9999-12-30 22:00:00 (last whole second) |
| E10 | same | `add(9999-12-30 21:59, 2min)` | out-of-range error |
| E11 | same | `between(0001-01-01 00:00, 0001-01-01 00:01)` | 1min |

### Error types

| Error | Rust (`workclock::Error`) | Python (`workclock`) | JavaScript (`workclock`) |
|---|---|---|---|
| no working time | `Error::NoWorkingTime` | `NoWorkingTimeError(WorkclockError, ValueError)` | `NoWorkingTimeError`, `kind` `"no_working_time"` |
| out of range | `Error::OutOfRange` | `OutOfRangeError(WorkclockError, OverflowError)` | `OutOfRangeError`, `kind` `"out_of_range"` |
| unknown zone | `Error::UnknownZone { name }` | `UnknownZoneError(WorkclockError, ValueError)` | `UnknownZoneError`, `kind` `"unknown_zone"` |

- Rust's `Error` and its variants with fields are `#[non_exhaustive]`. A kind
  added later reaches Python as a plain `WorkclockError`, and JavaScript as a
  `WorkclockError` with `kind` `"unknown"`.
- JavaScript's error classes extend `WorkclockError`. The values thrown are
  `Error` objects whose `name` is the class name; `instanceof` checks their
  `name` and `kind`, so it works across the node, bundler and web builds.
- Malformed input is not a `WorkclockError`. Python raises `TypeError` for a
  wrong type and `ValueError` for a bad value, such as a naive datetime;
  JavaScript raises `TypeError` and `RangeError` in the same way, and
  `TypeError` for an option or rule field it does not know; `add` and
  `sub` take only numbers, so a string or `BigInt` duration is a `TypeError`
  rather than being converted.
- The Python and JavaScript no-working-time errors say which cause they have:
  building names the empty working hours, and a failed search names the bound
  and the instant it started from. Rust's `Error::NoWorkingTime` has one
  message for both.
- In batch methods, the message of an error caused by one item starts with
  `item {i}: `, where `i` is the item's zero-based index.

## Compatibility layer

`workclock.compat` mirrors businesstimedelta 1.0.1: `WorkDayRule`,
`LunchTimeRule`, `HolidayRule`, `Rules` and `BusinessTimeDelta`, with the same
arguments, defaults, operators and `hours`/`seconds` properties. It runs on the
same engine as the typed API. Migrating is one line:

```python
import workclock.compat as businesstimedelta
```

Where 1.0.1 is correct, compat returns exactly what it returns. Upstream
behaviours that callers may rely on are kept even where the typed API differs:

- `difference` is always non-negative (C1).
- Adding or subtracting zero snaps to the next or previous working instant
  (C2, C3).
- `start_time == end_time` is an empty rule, as upstream's own test expects
  (C4).
- `hours` is whole hours, and `seconds` is the remainder below one hour (C5).
- `difference` drops microseconds (C6).
- Naive datetimes are UTC, and every rule's `tz` defaults to UTC rather than
  inheriting a schedule zone.

Upstream defects are fixed:

- Overnight shifts are counted correctly (C7).
- Holidays past the end of a list, or in another zone, no longer raise or
  loop forever.
- A time-off block that starts inside a period always shortens it.
- A schedule without working time raises instead of hanging (C4).

`HolidayRule` accepts a list of dates or a python-holidays object. The dates
are copied once, at construction. python-holidays objects fill in years on
demand, so compat first fills in every year from 1970 to 2100, plus any years
the object already holds; dates outside that window are not holidays (C8, C9).

DST overlaps resolve to the earlier occurrence, while upstream's pytz
`localize()` picks the later one. Results therefore differ for rule
boundaries inside a repeated hour.

Every difference is listed in `MIGRATING.md`.

| ID | Rules | Call | compat | 1.0.1 |
|---|---|---|---|---|
| C1 | 9–17 Mon–Fri UTC | `difference(Mon 12:00, Mon 10:00)` | 2h | same |
| C2 | same | `Sat 10:00 + BusinessTimeDelta(rule, hours=0)` | Mon 2026-01-12 09:00 | same |
| C3 | same | `Sat 10:00 - BusinessTimeDelta(rule, hours=0)` | Fri 17:00 | same |
| C4 | 09:00–09:00 Mon–Fri | `difference(Mon 12:00, Tue 12:00)`; then `+ BusinessTimeDelta(rule, hours=1)` | 0h; raises | 0h; hangs |
| C5 | 9–17 Mon–Fri UTC | `BusinessTimeDelta(rule, timedelta=timedelta(hours=2, seconds=1))` | `hours == 2`, `seconds == 1` | same |
| C6 | same | `difference(Mon 10:00, Mon 10:00:00.999999)` | 0h, 0s | same |
| C7 | 22–06 Mon–Fri UTC | O1, O2, O3 | 8h; Tue 02:00; Tue 02:00 | 0h; Wed 02:00; `OverflowError` |
| C8 | 9–17 Mon–Fri UTC, `HolidayRule(holidays.US())` | `difference(Fri 2026-07-03 09:00, 17:00)` (Independence Day, observed) | 0h | 0h |
| C9 | same | `difference(Mon 2101-07-04 09:00, 17:00)` (outside the window) | 8h | `TypeError` |

### Moment Business Days

The `workclock/moment-business-days` subpath in [ADR 0019](docs/adr/0019-drop-in-compatibility-modules.md)
uses the business-day engine with a calendar built from each Moment's locale.
Moment owns the return value's wall time and offset. The adapter keeps the
original's signed/absolute difference option, zero-add copy and mutation of
next/previous operations. A forced date overrides a regular holiday.
ISO week groups use the same business days as the month listing. The
[migration guide](https://workclock.karthik.nz/docs/guides/migrating-from-moment-business-days/)
covers the API, the engine's bounded search and differences from the pinned
upstream suite.

### business-duration compatibility (Python)

`workclock.compat.business_duration.businessDuration` uses the positional
order and defaults of business-duration 0.68. It computes duration with
`Schedule.between` for scalars and `Schedule.between_many` for matching
pandas Series, with one schedule per start time zone. Naive datetime and date
values use UTC. End dates include the whole date, while datetime endpoints
form a half-open range. Missing and reversed ranges return NaN. Overnight
windows and civil-date holidays follow the engine rules above.

The [migration guide](website/content/docs/guides/migrating-from-business-duration.mdx)
lists known differences. The Python compatibility tests compare the published
release's README examples and edge cases with workclock.

## Performance

[benchmarks/](benchmarks/) measures three cases from every language: one short
`between`, one `between` across a year with bank holidays, and `between` for
1,000,000 pairs of up to a week each. Medians from
[benchmarks/RESULTS.md](benchmarks/RESULTS.md), which comes from a
[GitHub Actions run](https://github.com/Karthik-beta/workclock/actions/runs/52085968766)
on a GitHub-hosted Ubuntu runner:

| Case | Rust | JavaScript | Python | compat | Python stdlib | JavaScript stdlib | businesstimedelta 1.0.1 |
|---|---|---|---|---|---|---|---|
| single | 1.22 µs | 2.2 µs | 3.94 µs | 6.84 µs | 3.91 µs | 10 µs | 166 µs |
| year | 85 µs | 111 µs | 86.8 µs | 89.8 µs | 715 µs | 1.94 ms | 52.3 ms |
| batch, 1M pairs | 1.98 s | 2.66 s | 2.14 s | 7.98 s | 10.4 s | 38.3 s | 9.9 min |

The stdlib columns are a loop written by hand for this one schedule, with
`datetime` and `zoneinfo` or with `Temporal`
([benchmarks/README.md](benchmarks/README.md#standard-library-baselines)).
The batch row uses the fastest form each binding offers: `betweenMany` on
`Float64Array`s and `between_many` on NumPy arrays. compat, businesstimedelta
and the stdlib loops loop over the pairs. In the year case the engine's
work dominates, so Rust and Python are level, and JavaScript, running the
engine as WebAssembly, takes about 30% longer. Runner CPUs vary between
runs: three runs on 2026-10-26 differed by about 20% in time, but the
speed-ups over businesstimedelta stayed within about 6%.

**Algorithm.** The engine computes working time a week at a time: it builds
the week's intervals from every rule and subtracts breaks and holidays. A
week with no DST transition, holiday or special day near it is the same as
the week before, so a long span adds the previous week's total instead of
rebuilding it. The cost of a span therefore depends on how many of its weeks
hold holidays, special days or DST changes, not on its length. businesstimedelta walks the span
one period at a time in Python. A search for a period or a change starts with
the day next to its instant and widens to a week only when it has to.

**Against the standard library.** The hand-written loop builds two intervals
for every local date, so its cost grows with the number of days in a span. For
one short span that is about as much work as crossing into the engine: from
Python the loop takes 3.91 µs and workclock 3.94 µs, and compat, with its
extra checks, is slower than the loop. Over a year workclock is 8.2× faster
in Python and 17× in JavaScript. `Temporal`, new in Node.js 26, costs more
per date than Python's `datetime`, so the JavaScript loop is the slower of the
two in every case.

**Crossing the boundary.** The engine needs about 1.2 µs for the single case.
A call from JavaScript costs about 1 µs more. A call from the typed Python
API costs about 2.7 µs more, spent converting aware datetimes to epoch
microseconds and the result back to a `timedelta`, and in the call itself.
compat adds about 2.9 µs on top. It keeps the engine schedule it built from its
rule objects, but because businesstimedelta's rules are mutable, every call
compares the attributes the schedule was built from with their current
values, and builds it again only when they differ.

**Batches.** A batch call converts its inputs once and then runs the engine
on every pair with the GIL released. With NumPy arrays the conversion is
vectorized, and 1M pairs take about as long as from Rust. From lists of
datetimes the per-item conversion stays in Python (3.47 s), and a loop of
`between` calls pays the whole crossing every time (4.61 s). In JavaScript the
crossing is cheap: a loop is only about 20% slower than `betweenMany` on
`Float64Array`s.

## Decisions

| Decision | Choice | Why |
|---|---|---|
| Sign of `between(a, b)` for `b < a` | negative | Antisymmetric like timedelta subtraction; fixes upstream issue 12 in the typed API. |
| `add(t, 0)` outside working time | returns `t` | Follows from the definition of `add`; snapping would make `add(t, 0) != t`. Compat keeps snapping. |
| `start_time == end_time` | 24-hour shift | Consistent with `end <= start` meaning overnight; expresses round-the-clock coverage. |
| Holiday vs overnight shift | removes calendar time only | A holiday is defined as 00:00–24:00; keeps rules independent and composable. |
| DST disambiguation | compatible | Same as jiff, RFC 5545 and Temporal, so the three bindings agree with their ecosystems. |
| Holiday zone default | schedule's zone | Avoids the UTC/local mismatch behind upstream issue 9. |
| python-holidays objects | typed `Holidays`: only the years the object holds, and `ValueError` if it holds none; compat `HolidayRule`: every year from 1970 to 2100 first | Keeps "convert once at construction"; no per-date or per-year FFI. Rejecting an object with no years stops it from silently removing nothing. Compat fills in years because upstream code passes objects that fill them in on demand. |
| Special day vs breaks and holidays | breaks and holidays still apply | Time off always wins, as for every other available rule, so a special day never depends on rules for its neighbouring dates. Working on a holiday is already written by leaving the date out of `Holidays` (ADR 0011). |
| Special day vs WorkDay shifts | replaces the shifts that start on its dates | A shift belongs to the date it starts on, so the night shift that runs into a special date is kept. Replacing the whole calendar day would cut it in half (ADR 0011). |
| Duration-to-business-days (upstream issue 3) | not in 0.4.0; business days themselves are | A formatting feature, not a correctness fix. ADR 0015 defines a business day first. |
| What makes a date a business day | a shift or special-day block whose own date it is keeps working time after breaks and holidays | Gives Monday to Friday for night shifts and round-the-clock weekdays, and matches how special days date a shift (ADR 0015). |
| `business_days(a, b)` range | `[a, b)`, negative when `b < a` | NumPy's and QuantLib's convention; counts add up over consecutive ranges, which closed ranges do not (ADR 0015). |
| `add_business_days(d, 0)` on a non-business date | rolls forward by default; `roll` chooses | Total like QuantLib's `adjust`, and `roll` covers the other conventions (ADR 0015). |
| Business-day dates in JavaScript | `YYYY-MM-DD` strings in and out, `Temporal.PlainDate` in | A `Date` names an instant, not a calendar date; a result never takes the type of an input, so Temporal output can be added in 1.x (ADR 0015, ADR 0029). |
| `periods(a, b)` for `b <= a` | no periods | A list of periods has no sign, and `W ∩ [a, b)` is empty (ADR 0012). |
| Search bound in `periods` | none | The range bounds the work, and a range without working time is an answer, not an error (ADR 0012). |
