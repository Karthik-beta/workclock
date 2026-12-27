# 0025. Machine-checked proofs of the engine

- Status: Accepted
- Date: 2026-12-27

Status (2026-12-27): corrected to match the proofs as written. Verus, not Kani,
proves the cycle count, now `cycles_to_skip`. jiff's arithmetic, `times`
included, is trusted and sampled, not checked with Kani. A combined schedule's
`repeats` is trusted, not proved. [VERIFICATION.md](../../VERIFICATION.md) says
which proofs have passed.

## Context

The engine is fast because it skips work. `between`, `forward` and `backward`
in `search.rs` reuse a week that repeats the one before it, and skip whole
400-year cycles. Each skip must give the answer that evaluating every week
would give, including the errors.

Today that rests on tests: a minute-by-minute oracle, property tests, a test
that compares skipped with unskipped walks, fuzzing and mutation testing. They
check many inputs, not all of them. No proof tool is used yet.

Checking the assumptions for this record found one that is false. Working time
does not repeat every 400 years from the first supported instant, because a
shift that starts on the day before the first date does not exist:

| Schedule | `between(Timestamp::MIN, MIN + 3 cycles)` |
| --- | --- |
| 22:00–21:30 every day, America/New_York | 52 min 6 s less than the sum of the three cycles |
| 22:00–21:30 every day, UTC | equal |

The first cycle is short by the missing shift, and skipping multiplies it.
`sub` on a combined schedule can miss the right instant there for the same
reason. Both need a range that reaches the year -9999. They are fixed in their
own pull request, before the proofs.

## Decision

Use two tools. Both are pinned by version and by the SHA-256 of the release
file, and run only in GitHub Actions. Neither is a dependency of a published
package.

| Tool | Version | Checks |
| --- | --- | --- |
| [Kani](https://github.com/model-checking/kani) | 0.69.0 | The compiled Rust, on real `jiff::Timestamp` values, for every input up to a stated size |
| [Verus](https://github.com/verus-lang/verus) | 0.2026.12.20.7c69201 | Annotated Rust, for inputs of any size, on top of stated assumptions |

### What Kani proves (required for 0.6)

- `Block::clipped`: the result is the intersection of the two ranges, and is
  `None` exactly when that is empty.
- `union` and `subtract`: the output is sorted, disjoint and non-empty, and an
  instant is in it exactly when it is in `on` and not in `off`. This holds for
  lists up to a length that VERIFICATION.md states.
- Comparisons of timestamps agree with each other and give one order.
- The same properties at `Timestamp::MIN` and `Timestamp::MAX`.

Cycle skips divide 128-bit numbers by an unknown one, which is hard for the
solvers behind Kani, so Verus proves them. Lists cost memory too: on a standard
GitHub runner, the first `subtract` proofs with two blocks to remove ran out of
it. If the full range does not finish, the bound is stated and Verus proves the
rest. The property is not weakened.

### What Verus proves (in 0.6 only if complete)

1. `union` and `subtract` are correct for lists of any length.
2. **Skipping changes nothing.** `between`, `forward` and `backward` return
   what the same walk returns with both skips removed, for every input,
   including `NoWorkingTime`, `OutOfRange` and the search limit.
3. **The walk matches the definition.** `between` is the total length of the
   working time in the range. `forward` gives the earliest instant with `d` of
   working time after `t`, or `NoWorkingTime` if an idle stretch longer than
   the limit comes first. `backward` mirrors it.

`cycles_to_skip` (once `Cycle::skip`) is part of theorem 2: skipped cycles always
leave some of the work to find. It holds for any count that `times` returns that
is not too high, so a saturated count is safe. That `times` never returns more
than fits is trusted, as part of jiff's arithmetic. Verus speaks only of calls
that return, so a panic on overflow is not ruled out.

Theorem 2 alone shows only that two versions of the code agree. Theorem 3
connects them to the definition of working time.

### How production runs the proved code

- The search logic moves from the `Search` trait to a new file,
  `crates/workclock/src/kernel.rs`, that is generic over the instant type and
  does not name jiff. `Schedule` and `CombinedSchedule` supply the working time of a chunk.
- An unpublished crate, `verification/`, includes that same file by path and
  adds Verus's library. It stays outside the workspace, like `fuzz/`, so the
  published crate, its lock file and Rust 1.85 are unaffected.
- Annotations are `#[cfg_attr(verus_only, …)]` attributes and a macro that
  expands to nothing in a normal build. CI rejects any other use of
  `verus_only` or `kani` in `kernel.rs`, because code that differs between the
  two builds would make the proof say nothing about production. The one
  exception is deriving `Debug` and `PartialEq`, which the kernel does not use
  and Verus would try to verify.
- `union` loses `dedup_by` and `subtract` loses `peekable`, in favour of plain
  loops, as Verus has no specification for `dedup_by`.

A spike on `subtract` settled the layout: production and Verus compile the same
file, with no new dependency and no newer Rust version, and `subtract` is
proved for lists of any length.

The spike also converted every timestamp to a 128-bit integer on each call.
That cost 3% to 8% more instructions for `between` and 13% to 23% more for
combined schedules, over the 3% gate. The refactor goes ahead only with a layout
that converts nothing on each call and stays within the gate. The generic
kernel above is that layout: production runs it on `jiff::Timestamp` directly.

### What is assumed

| Assumption | Treatment |
| --- | --- |
| A chunk's working time is the part of one fixed set inside the chunk, so it splits consistently at chunk edges | `union`, `subtract` and `clipped` are each proved. Trusted for how the engine puts them together and for finding the dates a chunk can touch, which uses time zones. |
| A true `repeats` means the two weeks match | Trusted, for one schedule and for combined ones. The code that combines them is outside the kernel, so Verus does not read it. |
| Working time repeats every 400 years outside `irregular` | Trusted, once the first instant is fixed as above. |
| The search limit is at least a week | Trusted: it is never below 366 days. Theorem 2 needs it, because a skipped week does not check the gap that leads into it. |
| The standard library's sort sorts | Trusted, with the specification of `sort_unstable_by_key` that ships with Verus. It asks for `Ord` on timestamps to be a total order that agrees with `<`, which is trusted too. |
| jiff compares timestamps in one consistent order | Checked with Kani for every timestamp, as far as it finishes, and by a property test against `as_nanosecond()`. |
| jiff's arithmetic matches integer arithmetic | Trusted. |

Every trusted row gets its own property test against the real `Schedule`, with
many zones, both ends of the range and the edges of `irregular`.

### What is not covered

- `business_days` and `add_business_days` have a week skip of their own, over
  dates. Tests and mutation testing still cover it. It can follow once
  theorem 2 is done.
- `next_period`, `previous_period`, `periods` and `is_working` skip nothing.
  Theorem 1 applies to the lists they read, and nothing else is proved.
- Time zone data, jiff's time zone code, the Rust compiler, the proof tools,
  the bindings and the wording of DESIGN.md.

### Keeping it honest

- `VERIFICATION.md` lists each claim with its exact property, tool, bounds,
  assumptions, source link and CI job, and what is not proved.
- Verus runs with `--no-cheating`, which rejects `assume`, `admit` and
  `external_body` outside code marked as trusted. The trusted items live in
  one file, and CI fails if that file and VERIFICATION.md list different ones.
- For each main proof, a small patch breaks the code beneath it. A scheduled
  job applies each patch and passes only if the proof fails.
- Fast proofs run on pull requests that touch the code, and slow ones weekly.
  Actions and permissions follow [ADR 0002](0002-pin-github-actions-by-commit-sha.md)
  and `posture-check.py`.
- The wording is "these properties are proved", never "workclock is formally
  verified".

### Limits on the change

- No change to results, except the fix above, or to the public API or the
  minimum Rust version.
- The `single` and `year` instruction counts stay within the existing 3% gate.
  If the refactor costs more, it stops and the figures go to the maintainer.
- If part B is not complete when the 0.6 packages are ready, 0.6 ships without
  it. A partly proved theorem is not described as proved.

## Consequences

- Kani's list-length bound and every trusted assumption are public, so a
  reader can see how far each claim reaches.
- Changing `kernel.rs` may mean repairing a proof, which takes someone who can
  read Verus. That is the main lasting cost.
- Verus releases weekly without a stability promise, and Kani tracks a beta
  compiler. Pins move only when there is a reason, by hand, because Dependabot
  does not update them.
- The refactor moves code that the mutation gate names, so
  `docs/mutants-equivalent.md` changes with it. Kani harnesses and annotations
  are excluded from mutation testing and coverage.
- The refactor lands after 0.5.0 is tagged and apart from the language
  packages, which do not touch the engine.
