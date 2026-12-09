<!--
SPDX-FileCopyrightText: 2026 Karthik P
SPDX-License-Identifier: MIT
-->

# Equivalent mutants

Mutants of `crates/workclock/src` that cargo-mutants reports as missed but
that cannot change an answer ([ADR 0017](adr/0017-mutation-testing-gate.md)).
Each entry names the function and the change, without line numbers, which
move. A missed mutant not listed here needs a test. A timed-out mutant counts
as caught: the change made a search run past its bound.

## Fast paths that only skip repeated work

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

## Margins that other code already covers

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

## Unreachable conditions

- `resolve`: replace `<` with `<=` in `date.year() < 0`. The year only picks
  the end of the range when conversion fails, which happens only at the ends
  of jiff's range, never in year 0.
- `Schedule::advance`: replace `<` with `<=` in `n < 0`. `advance` is only
  called with `n != 0`.
- `Schedule::builder`: replace with `Default::default()`, which is what it
  returns.
