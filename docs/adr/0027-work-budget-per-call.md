# 0027. A work budget per C ABI call

- Status: Accepted
- Date: 2026-12-27

## Context

[ADR 0020](0020-schedule-format-and-c-abi.md) limits the size of schedule
documents and requests, and `periods` returns at most 8,192 periods. None of
these limits the work of a call. Finding 1 of the
[JSON and C ABI review](../security-review-2026-12-ffi.md#findings) left open
whether the ABI needs a budget, or whether documented bounds are enough.

Every call is finite, because walks stay inside jiff's range and searches stop
at their bound. The work grows with the dates walked times the rules in the
schedule. Week reuse and the 400-year skip shorten many walks, but they depend
on the schedule. A host can cap ranges, but it cannot tell from an `add`
request how far the walk will go.

## Decision

Each `workclock_call` has a budget of 2^22 (4,194,304) units. A call that asks
for more returns the existing code `limit_exceeded`.

- **The unit** is about one workday or break rule read on one local date.
  Reading a range of time costs its whole days plus four, times those rules.
  Reading the shifts of one date costs one unit for each workday and five for
  each break. Each holiday group and special day adds one per read, and
  comparing a week with the one before costs one per rule. The cost is charged
  before the work and depends on the schedule, the request and the time zone
  data, never on a clock.
- **Where it is counted.** The walks are unchanged. `Metered` in
  `crates/workclock/src/metered.rs` is a third source of working time next to
  `Schedule` and `CombinedSchedule`. It charges the budget, then reads the
  schedule. Once the budget is spent it reports no working time, at a constant
  cost per read, so the walk runs out. The business-day functions, which read
  dates, take the budget as an optional argument.
- **A spent budget stays spent**, and the request dispatcher checks it before
  it looks at the result. The answer of a walk that stopped early is never
  returned.
- **Nothing is shared.** The budget is created for one call and lives on its
  stack. Schedules hold no counter, so they need no lock, and a limited call
  cannot affect another call on the handle or another thread.
- **Not counted:** `hours_on` and `is_business_day`, which read one date;
  building a schedule and `expand_holidays`, whose work the document limits
  bound at 8,192 candidate dates.
- **The Rust, Python and JavaScript APIs have no budget.** `workclock-ffi`
  reaches it through `workclock::__private`, which is hidden from the
  documentation and is not public API.

The value admits 128 rules, the most a document can have, read on every date of
89 years, and more years where weeks repeat. The largest case of the shared
fixture needs about 31,000 units. It does not admit every valid request: a
search up to its bound with 128 rules and 8,192 dates needs about 11.6 million
and is refused. The value errs on the low side because it can rise after 1.0
without breaking a caller, but not fall.

Rejected:

- **Documenting the bound alone.** Every host would have to work out its own
  limits.
- **A timeout or cancellation.** The answer would depend on the machine.
- **Checking the range times the rules before the call.** It cannot see how far
  `add` walks, and it would refuse long `between` calls that the 400-year skip
  makes cheap.
- **Fewer rules or dates per document.** It would reject schedules that work
  today, and the range would still multiply what is left.
- **A thread-local or shared counter.** State outside the call could leak into
  another one.

## Consequences

- A request that ran for a long time before 0.6 can now fail.
- A binding on the C ABI can return `limit_exceeded` where Rust, Python and
  JavaScript return an answer. No conformance case comes near the budget.
- An engine change that reads more or fewer dates can move the point at which a
  request is refused, so such a change is checked against the budget.
- Python and JavaScript hosts that accept untrusted schedules still need their
  own limits.
