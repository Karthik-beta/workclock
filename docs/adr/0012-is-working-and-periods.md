# 0012. is_working and periods

- Status: Accepted
- Date: 2026-12-04

## Context

workclock answers how much working time lies between two instants and which
instant a given amount of working time reaches. Two more questions come up in
every comparable library and in the use cases the guides describe:

- **Is this instant working time?** A support widget shows "open" or "closed",
  and a pager decides whether to wake someone. Before 0.3.0 the answer took
  `next_period(t)` and a comparison of its start with `t`, which is easy to get
  wrong at a period's end (P6) and fails with the no-working-time error on
  schedules whose next period is far away.
- **Which periods lie in this range?** A roster lists the shifts of a week, a
  calendar draws them, and payroll splits a month into periods. Before 0.3.0
  this took a loop of `next_period` calls, each of which can fail at the search
  bound and caps round-the-clock periods at it.

Both follow from the working-time set `W` that every operation is defined on,
so neither changes the model.

Options considered for `periods(a, b)`:

- **Return periods whole**, including the parts outside `[a, b)`. That needs a
  search past both ends, with the search bound and its error, and makes the
  sum of the periods differ from `between(a, b)`.
- **Clip to `[a, b)`**, so the result is exactly the maximal blocks of
  `W ∩ [a, b)`.
- For `b < a`: reverse the order, fail, or return nothing.

## Decision

Add two operations, specified with examples W1–W8 and R1–R10 in
[DESIGN.md](../../DESIGN.md):

- `is_working(t)` is true if `t` lies in `W`. It never fails for an instant in
  the supported range.
- `periods(a, b)` returns the periods inside `[a, b)` in order, each clipped
  to `[a, b)`. Periods are maximal, as in `next_period`. `b <= a` returns no
  periods. There is no search bound: the range bounds the work, so a range
  without working time returns no periods instead of an error, and no period
  is capped.

The API is `Schedule::is_working(t)` and `Schedule::periods(a, b)` in Rust,
the latter returning a lazy `Periods` iterator of `Range<Timestamp>`;
`Schedule.is_working(dt)` and `Schedule.periods(a, b)` in Python, returning a
bool and a list of `(start, end)` tuples in the `tzinfo` of `a`; and
`isWorking(t)` and `periods(a, b)` in JavaScript, returning a boolean and an
array of `{ start, end }` `Date`s. `workclock.compat` does not change.

## Consequences

- The sum of the periods' lengths equals `between(a, b)` for `a <= b`, and
  `is_working(t)` is true exactly when `next_period(t)` starts at `t`, so
  property tests check both against the existing operations as well as
  against the oracle.
- Python and JavaScript build the whole list, so a range of decades on a
  9–17 schedule allocates thousands of periods. Rust produces them lazily.
- `periods` computes every week of the range, without the reuse of repeating
  weeks that `between` has, because each period has to be produced.
