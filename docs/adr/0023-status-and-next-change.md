# 0023. Status and next change

- Status: Accepted
- Date: 2026-12-11

## Context

"Are we open now, and until when?" is the most common question in business
hours code, and every JavaScript rival answers it in one call. With workclock
it takes `is_working` and then `next_period` or `previous_period`, and the
caller has to get the boundary instants right.

## Decision

Accepted for 0.5.0:

- `status(t)` returns either open with the instant it closes, or closed with
  the instant it opens. Periods are half-open, so at the closing instant the
  status is closed.
- `next_change(t)` returns the first instant after `t` at which the status
  changes, and `previous_change(t)` the last one at or before `t`.
- Back-to-back periods from different rules count as one, so a change is
  never reported where working time continues.
- Each instant is absent when it lies beyond the search bound (a schedule
  that never closes or never opens again), rather than an error.
- Python returns a small frozen dataclass and JavaScript a plain object; both
  have batch forms like the other operations.

## Consequences

- An "open now" widget needs one call and no boundary arithmetic.
- The answers follow from `periods`, so property tests check them against it.
