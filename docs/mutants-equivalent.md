<!--
SPDX-FileCopyrightText: 2026 Karthik P
SPDX-License-Identifier: MIT
-->

# Equivalent mutants

Mutants of `crates/workclock/src` that cargo-mutants reports as missed, and
of `python/workclock` that mutmut reports as survived, that cannot change an
answer ([ADR 0017](adr/0017-mutation-testing-gate.md)).
Each entry names the function and the change, without line numbers, which
move. A missed mutant not listed here needs a test. A timed-out mutant counts
as caught: the change made a search run past its bound.

Every release runs cargo-mutants and fails if a missed mutant is not in the
[gate list](#gate-list) at the end of this file. When a change adds an
equivalent mutant, add its reason in a section and its name to the list.

## Rust: fast paths that only skip repeated work

`between`, `business_days`, `forward`, `backward` and `advance` skip a week
whose working time repeats the week before. A mutant that turns the skip off,
or makes a skipped week never count as a previous one, recomputes the week
and gives the same answer more slowly.

- `Schedule::repeats`, `Schedule::dates_repeat` and
  `Schedule::no_special_date_near`: replace with `false`.
- `HolidayDates::none_near` and `Shifts::steady`: replace with `false`.
- `Shifts::steady`: replace `>` with `>=` or `==`. Either only calls more
  windows unsteady.
- `Schedule::between`: replace the match guard `whole && self.repeats(lo)`
  with `false`; replace `==` with `!=` in `whole`, after which only the last,
  partial chunk could be a previous week.
- `Schedule::business_days`: replace the match guard
  `week_end.is_some() && self.dates_repeat(start)` with `false`.
- `Schedule::forward` and `Schedule::backward`: replace `==` with `!=` in
  `whole`, as in `between`; replace `+=` with `-=` in `time += length`, which
  makes every week's time negative so none is kept to skip.
- `Schedule::advance`: replace `+=` with `*=` in `count += 1`, which keeps
  the count at zero, and `>` with `<` in `count > 0`; either way no week is
  kept to skip.

## Rust: the same number modulo 30

- `western_easter`: replace `+` with `-` in `+ 15`, which is followed by
  `rem_euclid(30)`, and 15 and -15 differ by 30.

## Rust: margins that other code already covers

- `REACH`: replace `*` with `+` or `/` (28 hours or none). `repeats` widens
  its window by `REACH`, but `local_dates` already adds two dates before the
  window and one after when looking for holidays and special dates, and the
  blocks of a chunk are clipped to it, so an offset change outside the two
  chunks cannot change their working time.
- `Schedule::next_period` and `Schedule::previous_period`: the guard that
  returns a period when it ends inside the chunk or reaches the search bound
  (replace with `false`, `<` with `>` or `>` with `<`, `||` with `&&`). Without
  it the walk goes on to the next chunk, which either continues the period or
  starts after it, and the result is the same period, capped the same way.
- `Schedule::next_period` and `Schedule::previous_period`: replace `>` with
  `>=` (and `==` in `previous_period`) in the check at a chunk's edge. A chunk
  edge is a whole number of weeks from `t`, and the search bound,
  366 + 7n days, never is.
- `Schedule::previous_period`: replace the guard at a chunk's edge,
  `t.duration_since(lo) > self.search_limit`, with `false`. The walk then
  goes back to the next earlier block, where the same test on the block
  returns `NoWorkingTime`. It would differ only for a schedule with no
  working time anywhere before `t`, which then reaches the start of the range
  and returns `OutOfRange`. Not reachable with real time-zone data: a weekly
  rule's shifts recur back to year -9999, and even the schedule whose break
  covers its work after 2019 has minutes of work a day before 1914, when Sao
  Paulo kept local mean time.

## Rust: unreachable conditions

- `resolve`: replace `<` with `<=` in `date.year() < 0`. The year only picks
  the end of the range when conversion fails, which happens only at the ends
  of jiff's range, never in year 0.
- `Schedule::advance`: replace `<` with `<=` in `n < 0`. `advance` is only
  called with `n != 0`.
- `Schedule::builder`: replace with `Default::default()`, which is what it
  returns.

## Python: wider searches and dropped digits

- `compat.HolidayRule.next`, `previous` and `difference`: replace the start
  or end of the slice of holidays with `None`, or the one date of slack with
  two. The loop then checks more holidays, and checks each one's bounds.
- `compat.HolidayRule.difference`: start `total` at 1, or count each holiday
  as at least 1 (`max(1, ...)`). Both add less than a microsecond per
  holiday, and the result keeps hours and whole seconds, as businesstimedelta
  does.
- `compat.HolidayRule._add` and `_sub`: replace `_UTC` with `None` in
  `astimezone`. Subtracting two aware datetimes compares instants, so the
  length is the same. Adding or subtracting `left` in the host's zone would
  differ only across a summer-time change of the host's zone; CI runs in UTC.
- `_schedule._offset`: `seconds == 0` replaced with `False` or
  `seconds == 1`. `timezone(timedelta(0))` returns the `UTC` singleton.
- `_schedule._micros`: replace the first `<=` with `<`. The first supported
  instant is in year -9999, before any Python `datetime`.
- `_schedule._each`: `strict=True` replaced with `False`, `None` or nothing.
  The only call with two columns pairs results with the zones of the inputs
  they came from, so both have one length.

## Python: NumPy defaults

- `_arrays.from_list` and `_arrays.from_micros`: `dtype=np.int64` replaced
  with `None` or left out, and `Schedule.is_business_day_many` and
  `business_days_many` passing `None` for `"bool"` and `"int64"`. NumPy 2
  reads a list of Python integers as `int64` and of booleans as `bool`.
- `_arrays.from_list`: the test for `"datetime64[D]"` inverted or changed.
  Both branches turn a list of integers into `datetime64[D]` or another
  dtype the same way; the first only avoids a copy.
- `_arrays.to_micros` and `to_counts`: `"XX"` added around the dtype kinds
  `"biufc"`, `"mM"` and `"iu"`. A kind is one character, and no kind is `X`.

## Python: caches and lookups

- `compat._require_supported`: `supported = None` or `_SUPPORTED.get(None)`.
  The check is worked out again instead of read from the cache.
- `compat._holiday_dates`: `and` replaced with `or`, which also sends a plain
  dict through the loop whose `get` only reads; and `date(year, 2, 1)` or
  `date(year, 1, 2)` for `date(year, 1, 1)`, since any date of a year makes
  python-holidays fill that year.

## Gate list

The missed cargo-mutants names, as `.github/scripts/mutants-gate.py` reads
them: without line and column, one line per mutant, so a change made twice
in one function is listed twice.

```text
crates/workclock/src/engine.rs: replace < with <= in resolve
crates/workclock/src/holiday.rs: replace HolidayDates::none_near -> bool with false
crates/workclock/src/recurring.rs: replace + with - in western_easter
crates/workclock/src/schedule.rs: replace * with +
crates/workclock/src/schedule.rs: replace * with /
crates/workclock/src/schedule.rs: replace Schedule::builder -> ScheduleBuilder with Default::default()
crates/workclock/src/schedule.rs: replace == with != in Schedule::between
crates/workclock/src/schedule.rs: replace match guard whole && self.repeats(lo) with false in Schedule::between
crates/workclock/src/schedule.rs: replace match guard period.end < hi || period.end.duration_since(period.start) >= self.search_limit with false in Schedule::next_period
crates/workclock/src/schedule.rs: replace || with && in Schedule::next_period
crates/workclock/src/schedule.rs: replace < with > in Schedule::next_period
crates/workclock/src/schedule.rs: replace > with >= in Schedule::next_period
crates/workclock/src/schedule.rs: replace match guard period.start > lo || period.end.duration_since(period.start) >= self.search_limit with false in Schedule::previous_period
crates/workclock/src/schedule.rs: replace match guard t.duration_since(lo) > self.search_limit with false in Schedule::previous_period
crates/workclock/src/schedule.rs: replace || with && in Schedule::previous_period
crates/workclock/src/schedule.rs: replace > with < in Schedule::previous_period
crates/workclock/src/schedule.rs: replace > with == in Schedule::previous_period
crates/workclock/src/schedule.rs: replace > with >= in Schedule::previous_period
crates/workclock/src/schedule.rs: replace match guard week_end.is_some() && self.dates_repeat(start) with false in Schedule::business_days
crates/workclock/src/schedule.rs: replace == with != in Schedule::forward
crates/workclock/src/schedule.rs: replace += with -= in Schedule::forward
crates/workclock/src/schedule.rs: replace == with != in Schedule::backward
crates/workclock/src/schedule.rs: replace += with -= in Schedule::backward
crates/workclock/src/schedule.rs: replace Schedule::repeats -> bool with false
crates/workclock/src/schedule.rs: replace Schedule::no_special_date_near -> bool with false
crates/workclock/src/schedule.rs: replace < with <= in Schedule::advance
crates/workclock/src/schedule.rs: replace += with *= in Schedule::advance
crates/workclock/src/schedule.rs: replace > with < in Schedule::advance
crates/workclock/src/schedule.rs: replace Schedule::dates_repeat -> bool with false
crates/workclock/src/workday.rs: replace Shifts::steady -> bool with false
crates/workclock/src/workday.rs: replace > with == in Shifts::steady
crates/workclock/src/workday.rs: replace > with >= in Shifts::steady
```
