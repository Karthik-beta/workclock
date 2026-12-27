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

- The `Search::repeats` implementations for `Schedule` and `CombinedSchedule`,
  `Schedule::dates_repeat` and `Schedule::no_special_date_near`: replace with
  `false`.
- `HolidayDates::none_near` and `Shifts::steady`: replace with `false`.
- `Shifts::steady`: replace `>` with `>=` or `==`. Either only calls more
  windows unsteady.
- `between` in `kernel.rs`: replace the match guard
  `week && source.repeats(lo)` with `false`.
- The `kernel::Chunks` implementation in `search.rs`: replace `repeats` or
  `is_week` with `false`; replace `==` with `!=` in `is_week`, after which only
  the last, partial chunk could be a previous week.
- `Schedule::business_days`: replace the match guard
  `week_end.is_some() && self.dates_repeat(start)` with `false`.
- `Search::forward` and `Search::backward`: replace `==` with `!=` in `whole`.
  Only the last, partial chunk can then be marked whole. Neither schedule can
  repeat that chunk because the repetition check extends past the timestamp
  range. Replacing `+=` with `-=` in `time += length` makes each nonempty week's
  time negative, so the search keeps no week to skip.
- `Search::cyclic_after`: replace `<` with `<=`, and `Search::cyclic_before`:
  replace `>` with `>=`. At the one instant where the dates start or stop
  repeating, no cycle is skipped.
- `Search::forward` and `Search::backward`, where a walk enters a cycle: replace
  `<` with `<=` in `left < d`, or `>` with `>=` in `cyclic > CYCLE`. The first
  enters before any work is found, with no gap, so `Cycle::skip` only skips
  when the cycle ends in work. The second finds no whole cycle left to skip.
- `Schedule::advance`: replace `+=` with `*=` in `count += 1`, which keeps
  the count at zero, and `>` with `<` in `count > 0`; either way no week is
  kept to skip.

## Rust: the same number modulo 30

- `western_easter`: replace `+` with `-` in `+ 15`, which is followed by
  `rem_euclid(30)`, and 15 and -15 differ by 30.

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
- `_schedule._WorkingTime.status_many`, `business_duration._between_series` and
  `business_duration._schedule`: the same change to a `zip`. Its inputs always
  have one length: one result for each input, one column for each field of a
  row, or two Series with the same index.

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

## Python: the business-duration adapter

- `business_duration.businessDuration`: `and` replaced with `or` in the test
  for two missing times. With one time missing the unit is already unset, so
  the result is NaN either way.
- `business_duration._between_series`, for an unset unit: the list of NaNs
  replaced with `None` or left out. pandas fills a float Series with NaN.
- `business_duration._interval`: the `getattr` default `0` replaced with
  `None`. Both are false.
- `business_duration._schedule`: `last + 1` replaced with `last + 2`, which
  fills one more year of holidays, after every range.

## Python: error wording

The tests check each error's type and message, not its exact ends.

- `CombinedSchedule.__init__`, `business_duration.businessDuration` and
  `business_duration._interval`: `"XX"` added around a message.
- `business_duration._between_series`: `"XX"` added around the message for
  different indexes, or `Series` written in lower case in it.

## Gate list

The missed cargo-mutants names, as `.github/scripts/mutants-gate.py` reads
them: without line and column, one line per mutant, so a change made twice
in one function is listed twice.

```text
crates/workclock/src/combined.rs: replace <impl Search for CombinedSchedule>::repeats -> bool with false
crates/workclock/src/engine.rs: replace < with <= in resolve
crates/workclock/src/holiday.rs: replace HolidayDates::none_near -> bool with false
crates/workclock/src/recurring.rs: replace + with - in western_easter
crates/workclock/src/schedule.rs: replace Schedule::builder -> ScheduleBuilder with Default::default()
crates/workclock/src/schedule.rs: replace match guard week_end.is_some() && self.dates_repeat(start) with false in Schedule::business_days
crates/workclock/src/schedule.rs: replace <impl Search for Schedule>::repeats -> bool with false
crates/workclock/src/schedule.rs: replace Schedule::no_special_date_near -> bool with false
crates/workclock/src/schedule.rs: replace < with <= in Schedule::advance
crates/workclock/src/schedule.rs: replace += with *= in Schedule::advance
crates/workclock/src/schedule.rs: replace > with < in Schedule::advance
crates/workclock/src/schedule.rs: replace Schedule::dates_repeat -> bool with false
crates/workclock/src/kernel.rs: replace match guard week && source.repeats(lo) with false in between
crates/workclock/src/search.rs: replace <impl kernel::Chunks for S>::is_week -> bool with false
crates/workclock/src/search.rs: replace == with != in <impl kernel::Chunks for S>::is_week
crates/workclock/src/search.rs: replace <impl kernel::Chunks for S>::repeats -> bool with false
crates/workclock/src/search.rs: replace == with != in Search::forward
crates/workclock/src/search.rs: replace += with -= in Search::forward
crates/workclock/src/search.rs: replace < with <= in Search::forward
crates/workclock/src/search.rs: replace > with >= in Search::forward
crates/workclock/src/search.rs: replace == with != in Search::backward
crates/workclock/src/search.rs: replace += with -= in Search::backward
crates/workclock/src/search.rs: replace < with <= in Search::backward
crates/workclock/src/search.rs: replace > with >= in Search::backward
crates/workclock/src/search.rs: replace < with <= in Search::cyclic_after
crates/workclock/src/search.rs: replace < with <= in Search::cyclic_after
crates/workclock/src/search.rs: replace > with >= in Search::cyclic_before
crates/workclock/src/workday.rs: replace Shifts::steady -> bool with false
crates/workclock/src/workday.rs: replace > with == in Shifts::steady
crates/workclock/src/workday.rs: replace > with >= in Shifts::steady
```
