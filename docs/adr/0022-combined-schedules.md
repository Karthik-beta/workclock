# 0022. Combined schedules

- Status: Proposed
- Date: 2026-12-11

## Context

Common questions need two schedules at once: when are both the support desk
and the customer open; what is covered by any of three regional teams; what
is working time minus maintenance windows. Only biz offers this, as an
intersection that compares clock readings, keeps the first schedule's zone and
fails when the result is empty. Schedule format version 1
([ADR 0020](0020-schedule-format-and-c-abi.md)) should be able to express a
combined schedule before it is frozen.

## Decision

Proposed for 0.5.0:

- Combine schedules by instants, not by rules: intersection, union and
  difference of their working periods. That is correct across zones and DST
  and needs no rule algebra.
- The result has the time-based operations of a schedule (`between`, `add`,
  `sub`, `is_working`, `periods`, `next_period`, `previous_period`, `status`).
  Day-based operations (`hours_on`, business days) are not offered on a
  combined schedule, because no single schedule's shifts decide its dates.
- An empty result is a valid schedule with no working time: `between` returns
  zero and `add` reports no working time, as for any schedule.
- The search bound of a combined schedule is derived from its operands', so
  two schedules that overlap rarely still end every search.
- Rust: `intersect`, `union`, `minus`; Python: the `&`, `|` and `-`
  operators; JavaScript: `intersect`, `union`, `minus`. Combined schedules
  can be combined again.

## Consequences

- The engine's searches become generic over a source of periods, which is
  the largest internal change in 0.5.0; benchmarks guard the existing
  operations against slowing down.
- Property tests compare every combined operation with a brute-force answer
  built from the operands' `periods`.
