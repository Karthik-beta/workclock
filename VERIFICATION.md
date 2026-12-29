<!--
SPDX-FileCopyrightText: 2026 Karthik P
SPDX-License-Identifier: MIT
-->

# Verification

These properties are proved about workclock's engine. This file says what each
one states, why it holds, what it assumes, and what is not proved.
[ADR 0025](docs/adr/0025-machine-checked-proofs.md) records the plan.

## Status

| Claim | Tool | Status |
|---|---|---|
| [1. Block arithmetic](#1-block-arithmetic) | Verus, Kani | Passed |
| [2. `union` and `subtract`](#2-union-and-subtract) | Verus, Kani | Passed |
| [3. `between`](#3-between) | Verus | Passed |
| [4. `add`](#4-add) | Verus | Passed |
| [5. `sub`](#5-sub) | Verus | Passed |
| [6. Week reuse](#6-week-reuse) | Verus | Passed |
| [7. The 400-year skip](#7-the-400-year-skip) | Verus | Passed |
| [8. Kani proofs](#8-kani-proofs) | Kani | Passed |

"Passed" means the proof passed in CI. For Verus that is
[run 52111358628](https://github.com/Karthik-beta/workclock/actions/runs/52111358628):
115 items verified, no errors, and all 14 deliberate breaks rejected. The
Verus proofs run again on every change to the kernel or the proofs, and weekly.

## How to read this

Two tools are used. Both run only in CI, at pinned versions.

- [Verus](https://github.com/verus-lang/verus) reads annotations in the Rust
  source: what a function *requires* of its caller and *ensures* about its
  result. It proves the second from the first, for inputs of any size. It does
  not run the code. A call that never returns, or panics, is outside what is
  ensured.
- [Kani](https://github.com/model-checking/kani) takes a small test-like
  function, a *harness*, and checks its assertions for every possible input up
  to a stated size.

Terms used below:

- An *instant* is treated as a whole number, one for each nanosecond.
- A *block* is a half-open range of instants, `[start, end)`. A list of blocks
  *covers* an instant if a block in it contains the instant. A list is *merged*
  if every block is non-empty, the blocks are in order, and no two overlap or
  touch.
- `W` is a set of working instants. The *working time* in `[a, b)` is the number
  of instants of `W` in that range, and zero if `b` is not after `a`.
- A *source* is what a walk reads working time from: in production, a
  `Schedule` or a `CombinedSchedule`. A source *supplies* `W` if everything it
  answers agrees with that one set (`supplies`, under
  [Trusted items](#trusted-items)).
- The *kernel* is [`kernel.rs`](crates/workclock/src/kernel.rs). Production and
  Verus compile this same file. The meanings of the annotations are in
  [`spec.rs`](verification/src/spec.rs).

Every Verus claim also rests on the Verus verifier, its solver, and the
specifications of the standard library that ship with it (`vstd`). Its CI job is
`proofs` in [Verus proofs](.github/workflows/verus.yml), run with
`--no-cheating`. The job then applies each patch in
[`verification/controls/verus`](verification/controls/verus), which breaks the
code on purpose, and fails unless Verus rejects every one.

## 1. Block arithmetic

**Statement (`total_length`, Verus).** Take a merged list of blocks. For any set
`W` and range `[lo, hi)`: if the list covers exactly the instants of `W` in that
range, then the returned length equals the working time of `W` in `[lo, hi)`.

**Statement (`Block::clipped`, Kani).** For any four instants `start`, `end`,
`lo` and `hi`, a returned block is non-empty, and an instant is in the returned
block exactly when it is in both `[start, end)` and `[lo, hi)`. When nothing is
returned, no instant is in both.

**Why it holds.** Merged blocks share no instant, so adding their lengths counts
each working instant once. The part two ranges share starts at the later start
and ends at the earlier end; if that start is not before that end, they share
nothing.

- **Assumptions:** for `total_length`, [`measured`](#trusted-items), and a
  merged input, which the caller must provide
- **Source:** `total_length` in the kernel, `Block::clipped` in
  [`engine.rs`](crates/workclock/src/engine.rs)
- **CI job:** `proofs` in Verus proofs; `proofs (clipped_is_the_intersection)`
  in Kani proofs

## 2. `union` and `subtract`

**Statement (`subtract`, Verus).** For merged lists `on` and `off` of any
length, `subtract(on, off)` is merged, and covers an instant exactly when `on`
covers it and `off` does not.

**Statement (`union`, Verus).** For a list of any length, in any order, whose
blocks are all non-empty (each ends after it starts), `union` leaves a merged
list that covers an instant exactly when a block of the input did. Kani checks
the same for up to **three** blocks, on real timestamps and with the standard
library's own sort.

**Why it holds.** `subtract` walks the `on` blocks in order with a cursor at the
first instant not yet decided. A block of `off` either ends by the cursor and is
skipped, starts at or after the end of the `on` block and stops the search, or
cuts it: the stretch before the cut is kept and the cursor jumps past it. Both
lists are merged, so a block that has been passed never matters again.

`union` sorts by start and keeps a merged list at the front. The next block
starts no earlier than any block before it. If it starts by the end of the last
merged block, the two have no gap between them, and one block that ends at the
later end covers both. Otherwise it starts after every merged block has ended
and joins the list as it is.

An empty or reversed block would break the first statement, as `union` can keep
it. The engine makes none: rules build blocks with `Block::clipped` (claim 1),
and combined schedules pass on what `union` and `subtract` return. That is read
from the code, not proved.

- **Assumptions:** for `subtract`, [`ordered`](#trusted-items) and merged
  inputs. For `union`, `ordered`, [`sortable`](#trusted-items), non-empty
  blocks, and the specification of `sort_unstable_by_key` that ships with Verus:
  the sorted list holds the same blocks, with keys in order.
- **Source:** `union` and `subtract` in the kernel
- **CI job:** `proofs` in Verus proofs; `proofs (union_...)` and
  `proofs (subtract_one_block_from_one)` in Kani proofs

## 3. `between`

**Statement.** For instants `a` not after `b`, and any set `W` that the source
supplies, the result of `kernel::between(source, a, b)` is the working time of
`W` in `[a, b)`.

**Why it holds.** The function moves from `a` to `b` a chunk at a time, a chunk
being at most what the source reads at once. At every step the total is the
working time from `a` to the point reached. A step adds either the lengths of
the chunk's blocks (claim 1), the same figure as the week before (claim 6), or
many 400-year cycles at once (claim 7). Each step moves forward and stays inside
the range, so the walk ends at `b`.

- **Assumptions:** [`measured`](#trusted-items), [`chunked`](#trusted-items),
  `a` not after `b`, and a source that supplies `W`
- **Source:** `between` in the kernel
- **CI job:** `proofs` in Verus proofs

## 4. `add`

**Statement.** Let `t` be an instant no later than `last`, the last supported
instant, `d` a duration of zero or more, `limit` the search limit, and `W` any
set the source supplies. Call a stretch `[s, e)` *too long* if it starts at or
after `t`, ends no later than `last`, holds no instant of `W`, is longer than
`limit`, and the working time in `[t, s)` is less than `d`.

For `d` of zero, `kernel::forward` returns `t`. For `d` above zero it returns:

- an instant `x`, only if there is no too long stretch, `x` is not before `t` or
  after `last`, the working time in `[t, x)` is exactly `d`, and every earlier
  instant from `t` on gives less than `d`;
- `NoWorkingTime`, only if there is a too long stretch;
- `OutOfRange`, only if there is no too long stretch and the working time in
  `[t, last)` is less than `d`.

No two of these can be true at once, and only one `x` can qualify, so the
result is the only correct one.

**Why it holds.** The walk keeps three facts: the working time still to find;
where the last work found ends; and that no stretch passed so far was too long.
Each block either holds the rest of the work, which gives the answer, or is
subtracted from what is left. Before moving past a gap the walk compares it with
the limit. Reaching `last` with work left means `OutOfRange`.

- **Assumptions:** [`measured`](#trusted-items), [`chunked`](#trusted-items),
  [`bounded`](#trusted-items), `t` not after `last`, `d` not negative, and a
  source that supplies `W`
- **Source:** `forward` in the kernel
- **CI job:** `proofs` in Verus proofs

## 5. `sub`

**Statement.** This is claim 4 running back in time. Let `t` be an instant no
earlier than `first`, the first supported instant, and `d`, `limit` and `W` as
in claim 4. Call a stretch `[s, e)` *too long* if it starts no earlier than
`first`, ends no later than `t`, holds no instant of `W`, is longer than
`limit`, and the working time in `[e, t)` is less than `d`.

For `d` of zero, `kernel::backward` returns `t`. For `d` above zero it returns:

- an instant `x`, only if there is no too long stretch, `x` is not after `t` or
  before `first`, the working time in `[x, t)` is exactly `d`, and every later
  instant up to `t` gives less than `d`;
- `NoWorkingTime`, only if there is a too long stretch;
- `OutOfRange`, only if there is no too long stretch and the working time in
  `[first, t)` is less than `d`.

**Why it holds.** The same three facts as claim 4, kept while walking back. The
proof turns time around, so that a walk back over `W` is a walk forward over its
mirror image, and the same reasoning about walks serves both.

- **Assumptions:** [`measured`](#trusted-items), [`chunked`](#trusted-items),
  [`bounded`](#trusted-items), `t` not before `first`, `d` not negative, and a
  source that supplies `W`
- **Source:** `backward` in the kernel
- **CI job:** `proofs` in Verus proofs

## 6. Week reuse

**Statement.** When a walk takes the working time of the week it has just
counted, instead of reading the next week, that figure is the working time of
the next week, and claims 3, 4 and 5 still hold. A walk does this only when the
source says the chunk is a whole week and that the two weeks repeat. `add` and
`sub` also require that the week just counted held work, and that more is left
to find than one week gives, so a reused week never holds the answer. When the
week just walked had no work, `add` and `sub` take a week that repeats it as
empty.

**Why it holds.** A true "repeats" means both weeks have working time at the
same places. So they hold equally much, the last work in the second is one week
after the last work in the first, and any gap in the second is either inside the
first too or is shorter than a week. `add` and `sub` do not compare that gap
with the search limit, which is why the limit must be at least a week. They do
compare the gap that an empty week leaves.

- **Assumptions:** those of claims 3 to 5
- **Source:** `between`, `forward` and `backward` in the kernel; `lemma_week`,
  `lemma_reuse`, `lemma_reuse_back`, `lemma_empty` and `lemma_empty_back` in
  `spec.rs`
- **CI job:** `proofs` in Verus proofs

## 7. The 400-year skip

**Statement (`between`).** If `skip` returns a time and an instant `next`, then
`next` is after where it started and not after the end of the range, and the
time is the working time from the start to `next`.

**Statement (`add` and `sub`).** Suppose a walk has moved exactly one cycle past
a point it recorded, and working time repeats for more than one cycle from that
point in the walk's direction. If `skip_ahead` or `skip_back` returns a new
position, it has moved on in that direction and is still inside the supported
range, with work left to find. And if the three facts of claim 4 or 5 held at
the recorded point and before the skip, they hold at the new position. So
skipping changes no result.

**Why it holds.** The Gregorian calendar repeats every 400 years. Where the
source says working time does too, each cycle holds as much as the one counted.
`between` counts one and multiplies. `add` and `sub` skip only if the cycle just
walked held work, and ended with no longer a wait since the last work than it
began with, so no skipped cycle can hide a gap past the limit. They skip few
enough cycles that the answer is still ahead.

The claim is that a skip is right when it happens. It is not proved that one
happens whenever it could.

- **Assumptions:** those of claims 3 to 5
- **Source:** `skip`, `cycles_to_skip`, `skip_ahead` and `skip_back` in the
  kernel
- **CI job:** `proofs` in Verus proofs

## 8. Kani proofs

Each harness in [`proofs.rs`](crates/workclock/src/proofs.rs) is one job of the
same name in [Kani proofs](.github/workflows/kani.yml). Instants range over
every value `jiff::Timestamp` can hold.

| Harness | Proves | Bound | Broken on purpose |
|---|---|---|---|
| `timestamps_are_ordered` | `<`, `<=`, `==`, `>`, `>=`, `partial_cmp` and `cmp` agree, any two instants compare, `a < b` is `b > a`, and `a <= b <= c` gives `a <= c` | three instants | No |
| `clipped_is_the_intersection` | claim 1, `clipped` | all inputs | Yes |
| `union_of_up_to_one_block` | claim 2, `union` | 0 or 1 block | No |
| `union_of_two_blocks` | claim 2, `union` | 2 blocks | Yes |
| `union_of_three_blocks` | claim 2, `union` | 3 blocks | No |
| `subtract_one_block_from_one` | claim 2, `subtract` | 1 block from 1 | Yes |

"Broken on purpose" means a patch in
[`verification/controls`](verification/controls) damages the code and the job
fails unless the proof then fails.

**Why they hold.** Kani turns the harness and the compiled code into one logical
formula and searches for any input that breaks an assertion. None exists within
the bound. Block harnesses check one arbitrary instant, so the result holds at
every instant.

`timestamps_are_ordered` shows that comparisons are consistent. It does not show
that they match the nanosecond count, so it does not replace `ordered`.

- **Assumptions:** Kani, its solver and the compiler it uses

## Trusted items

Verus takes these as given. They are marked `TRUSTED` in
[`spec.rs`](verification/src/spec.rs), and CI fails if this table and those marks
differ. The tests named sample each assumption on random inputs; they do not
prove it.

| Item | Assumption | Property tests |
|---|---|---|
| `ordered` | Comparing two `jiff::Timestamp`s compares the whole numbers that stand for them. | `timestamps_compare_as_their_nanoseconds` in `engine.rs` |
| `sortable` | `cmp` on `jiff::Timestamp` is a total order that agrees with `<` and `==`. The sort in `union` needs it. | `timestamps_compare_as_their_nanoseconds` in `engine.rs` |
| `measured` | jiff's instants and durations behave as whole numbers: comparing, adding, subtracting, multiplying and dividing give the same results. Adding to an instant finds it whenever it exists. | `lengths_of_time_..._as_their_nanoseconds` in `engine.rs`; `instant_arithmetic_matches_integers` and `duration_arithmetic_matches_integers` in `assumptions.rs` |
| `chunked` | A source returns merged blocks; each chunk moves on and stays inside the range; all whole weeks are equally long; the cycle is longer than zero; working time never repeats for less than zero. | `a_chunk_is_a_window_onto_a_wider_one`, `chunks_move_on_inside_the_range` and `working_time_repeats_every_cycle_where_it_is_skipped` in `assumptions.rs` |
| `supplies` | All of a source's answers come from one set of working instants: the blocks of a range are that set inside it, "repeats" is true only of equal weeks, and working time does repeat every cycle as far as the source says. | `a_chunk_is_a_window_onto_a_wider_one`, `a_true_repeats_means_equal_weeks` and `working_time_repeats_every_cycle_where_it_is_skipped` in `assumptions.rs` |
| `bounded` | The search limit is not negative and is at least a week. | `a_search_crosses_at_least_a_week` in `assumptions.rs` |

Test files are in [`crates/workclock/src`](crates/workclock/src).

The proofs show that whole numbers satisfy `ordered`, `sortable` and `measured`,
so those do not contradict themselves. Nothing shows that a source satisfying `chunked`,
`supplies` and `bounded` exists. If `Schedule` broke one of them, the claims
would say nothing about it.

## What is not proved

- **Time zones.** Which instant a wall-clock time is, when offsets change, and
  the time zone data. All code that turns rules, holidays and special days into
  blocks is outside the proofs, including the answer to "do these weeks repeat?"
  and how far the 400-year repetition reaches.
- **Combining schedules.** How a `CombinedSchedule` applies `union` and
  `subtract` to its parts, and that its weeks repeat when those of every part
  do. Both are assumed (`chunked`, `supplies`) and sampled.
- **jiff.** Its arithmetic is assumed (`ordered`, `sortable`, `measured`), and its calendar
  and time zone code is not examined.
- **Panics.** The claims are about calls that return. Overflow in jiff's
  arithmetic, for example, is not ruled out.
- **The code around the kernel.** [`search.rs`](crates/workclock/src/search.rs)
  swaps the arguments of `between` when `b` is before `a`, turns a negative
  duration around, maps errors and passes the kernel its limits. The adapters
  that connect jiff and `Schedule` to the kernel are not checked either.
- **The bindings.** Python, JavaScript, C and the other languages.
- Under Kani, `union` of more than three blocks and `subtract` beyond one block
  from one.
- `business_days`, `add_business_days`, `next_period`, `previous_period`,
  `periods`, `is_working`, `status` and the next and previous change.
- The Rust compiler, the proof tools, and whether
  [DESIGN.md](DESIGN.md) says the right thing.
