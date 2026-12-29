// SPDX-FileCopyrightText: 2026 Karthik P
// SPDX-License-Identifier: MIT

//! Block arithmetic, proved with Verus (docs/adr/0025).
//!
//! `verification/` compiles this same file and checks the annotations, which
//! a normal build ignores. The code reaches instants only through `Instant`,
//! so it runs on `jiff::Timestamp` as it is. The proofs assume that instants
//! are `ordered`, `sortable` and `measured`, which `verification/src/spec.rs`
//! defines.

#[cfg(verus_only)]
use crate::spec::{
    after_empty, at, before_empty, bounded, chunked, comparable, covers, cycling, cycling_back,
    filled, followed, gathered, holds, is_backward, is_chunk, is_forward, is_time, is_work,
    lemma_adds, lemma_append, lemma_arrive, lemma_arrive_back, lemma_begin, lemma_begin_back,
    lemma_count, lemma_empty, lemma_empty_back, lemma_join, lemma_leave, lemma_leave_back,
    lemma_lengths, lemma_multiple, lemma_no_blocks, lemma_ordered, lemma_pass, lemma_pass_back,
    lemma_push, lemma_rank, lemma_rank_back, lemma_remembered, lemma_reuse, lemma_reuse_back,
    lemma_run_out, lemma_run_out_back, lemma_skip, lemma_skip_ahead, lemma_skip_back,
    lemma_sortable, lemma_sorted, lemma_sorted_pair, lemma_take, lemma_too_far, lemma_too_far_back,
    lemma_uncovered, lengths, measured, merged, merging, on_way, on_way_back, ordered, passed,
    passed_back, preceded, rank, remembered, size, sortable, supplies, working_time,
};
#[cfg(verus_only)]
use vstd::prelude::*;

/// Proof steps, which only Verus reads.
#[cfg(not(verus_only))]
macro_rules! proof {
    ($($steps:tt)*) => {};
}

/// An instant, and the arithmetic on lengths of time that the engine needs.
#[cfg_attr(verus_only, verus_verify)]
pub trait Instant: Copy + PartialOrd {
    type Length: Copy + PartialOrd;

    fn zero() -> Self::Length;

    /// The time from `earlier` to `self`.
    fn length_since(self, earlier: Self) -> Self::Length;

    fn plus(a: Self::Length, b: Self::Length) -> Self::Length;

    fn minus(a: Self::Length, b: Self::Length) -> Self::Length;

    /// The shorter of two lengths.
    fn shorter(a: Self::Length, b: Self::Length) -> Self::Length;

    /// How often `part` fits into `whole`, which must not be negative. A lower
    /// count is always safe.
    fn times(whole: Self::Length, part: Self::Length) -> i32;

    fn multiplied(length: Self::Length, n: i32) -> Self::Length;

    /// The instant `length` after `self`, if it can be represented.
    fn later(self, length: Self::Length) -> Option<Self>;

    /// The instant `length` before `self`, if it can be represented.
    fn earlier(self, length: Self::Length) -> Option<Self>;
}

/// A half-open interval, `[start, end)`.
#[cfg_attr(verus_only, verus_verify)]
#[cfg_attr(not(verus_only), derive(Debug, PartialEq, Eq))]
#[derive(Clone, Copy)]
pub struct Span<T> {
    pub start: T,
    pub end: T,
}

/// A source of working time, read in chunks.
///
/// `chunked` and `supplies` in `verification/src/spec.rs` state what the proof
/// of `between`, `forward` and `backward` assumes of an implementation.
#[cfg_attr(verus_only, verus_verify)]
pub trait Chunks {
    type Time: Instant;

    /// The working time inside `[lo, hi)`, sorted and merged.
    fn blocks(&self, lo: Self::Time, hi: Self::Time) -> Vec<Span<Self::Time>>;

    /// Where the chunk that starts at `lo` ends, no later than `end`.
    fn chunk_end(&self, lo: Self::Time, end: Self::Time) -> Self::Time;

    /// Where the chunk that ends at `hi` starts, no earlier than `first`.
    fn chunk_start(&self, hi: Self::Time, first: Self::Time) -> Self::Time;

    /// Whether `[lo, hi)` is a whole week.
    fn is_week(&self, lo: Self::Time, hi: Self::Time) -> bool;

    /// Whether the weeks either side of `at` hold the same working time. A
    /// false answer is always safe.
    fn repeats(&self, at: Self::Time) -> bool;

    /// The time after which working time repeats, where `cyclic_after` and
    /// `cyclic_before` say it does.
    fn cycle() -> <Self::Time as Instant>::Length;

    /// How far working time repeats every `cycle` from `at` on, never negative.
    fn cyclic_after(&self, at: Self::Time) -> <Self::Time as Instant>::Length;

    /// How far working time repeats every `cycle` back from `at`, never
    /// negative.
    fn cyclic_before(&self, at: Self::Time) -> <Self::Time as Instant>::Length;
}

/// Where `span` starts, which `union` sorts by.
#[cfg_attr(verus_only, verus_spec(out =>
    ensures
        out == span.start,
))]
#[inline]
pub fn start_of<T: Instant>(span: &Span<T>) -> T {
    span.start
}

/// Sorts `blocks` and merges the ones that overlap or touch. None of them may
/// be empty or end before it starts.
#[cfg_attr(verus_only, verus_spec(
    requires
        ordered::<T>(),
        sortable::<T>(),
        filled(old(blocks)@),
    ensures
        merged(final(blocks)@),
        forall|t: int| #[trigger] covers(final(blocks)@, t) == covers(old(blocks)@, t),
))]
pub fn union<T: Instant + Ord>(blocks: &mut Vec<Span<T>>) {
    proof! {
        lemma_sortable::<T>();
    }
    blocks.sort_unstable_by_key(start_of);
    proof! {
        assert forall|j: int, k: int| 0 <= j < k < blocks@.len() implies
            at((#[trigger] blocks@[j]).start) <= at((#[trigger] blocks@[k]).start) by {
            lemma_sorted_pair(blocks@[j], blocks@[k]);
        }
        lemma_sorted(old(blocks)@, blocks@);
    }
    // The first `kept` blocks are merged, and those from `i` on are still to do.
    let mut kept = 0;
    let mut i = 0;
    #[cfg_attr(verus_only, verus_spec(
        invariant
            ordered::<T>(),
            sortable::<T>(),
            merging(blocks@, kept as int, i as int),
            forall|t: int| #[trigger] covers(old(blocks)@, t)
                == gathered(blocks@, kept as int, i as int, t),
        decreases blocks@.len() - i,
    ))]
    while i < blocks.len() {
        let block = blocks[i];
        if kept > 0 && block.start <= blocks[kept - 1].end {
            let last = blocks[kept - 1];
            proof! {
                lemma_sortable::<T>();
            }
            let joined = Span {
                start: last.start,
                end: last.end.max(block.end),
            };
            proof! {
                lemma_join(blocks@, kept as int, i as int, joined);
            }
            blocks[kept - 1] = joined;
        } else {
            proof! {
                lemma_append(blocks@, kept as int, i as int);
            }
            blocks[kept] = block;
            kept += 1;
        }
        i += 1;
    }
    blocks.truncate(kept);
}

/// Removes `off` from `on`. Both must be sorted and merged, as
/// `union` leaves them.
#[cfg_attr(verus_only, verus_spec(out =>
    requires
        ordered::<T>(),
        merged(on@),
        merged(off@),
    ensures
        merged(out@),
        forall|t: int| #[trigger] covers(out@, t) == (covers(on@, t) && !covers(off@, t)),
))]
pub fn subtract<T: Instant>(on: &[Span<T>], off: &[Span<T>]) -> Vec<Span<T>> {
    let mut out: Vec<Span<T>> = Vec::with_capacity(on.len());
    let mut next = 0;
    let mut i = 0;
    #[cfg_attr(verus_only, verus_spec(
        invariant
            ordered::<T>(),
            merged(on@),
            merged(off@),
            merged(out@),
            0 <= i <= on.len(),
            0 <= next <= off.len(),
            forall|k: int| 0 <= k < out.len() ==> i > 0 && at((#[trigger] out[k]).end) <= at(on[i - 1].end),
            forall|k: int| 0 <= k < next ==> i > 0 && at((#[trigger] off[k]).end) <= at(on[i - 1].end),
            forall|t: int| #[trigger] covers(out@, t)
                == (covers(on@.take(i as int), t) && !covers(off@, t)),
        decreases on.len() - i,
    ))]
    while i < on.len() {
        let block = on[i];
        let mut start = block.start;
        proof! {
            lemma_take(on@, i as int);
        }
        #[cfg_attr(verus_only, verus_spec(
            invariant
                ordered::<T>(),
                merged(off@),
                merged(out@),
                0 <= next <= off.len(),
                at(block.start) <= at(start),
                forall|k: int| 0 <= k < out.len() ==> at((#[trigger] out[k]).end) < at(start),
                forall|k: int| 0 <= k < out.len() ==> at((#[trigger] out[k]).end) <= at(block.end),
                forall|k: int| 0 <= k < next ==> at((#[trigger] off[k]).end) <= at(start),
                forall|k: int| 0 <= k < next ==> at((#[trigger] off[k]).end) <= at(block.end),
                forall|t: int| #[trigger] covers(out@, t)
                    == ((covers(on@.take(i as int), t) || at(block.start) <= t < at(start))
                        && !covers(off@, t)),
            invariant_except_break
                at(start) < at(block.end),
            ensures
                at(start) < at(block.end) ==> next == off.len()
                    || at(off[next as int].start) >= at(block.end),
                at(start) >= at(block.end) ==> next < off.len()
                    && at(off[next as int].start) < at(block.end)
                    && off[next as int].end == start,
            decreases off.len() - next,
        ))]
        while next < off.len() {
            let gap = off[next];
            if gap.end <= start {
                next += 1;
                continue;
            }
            if gap.start >= block.end {
                break;
            }
            if gap.start > start {
                proof! {
                    lemma_uncovered(off@, next as int, at(start), at(gap.start));
                    lemma_push(out@, Span { start, end: gap.start });
                }
                out.push(Span {
                    start,
                    end: gap.start,
                });
            }
            proof! {
                assert forall|t: int| at(gap.start) <= t < at(gap.end) implies covers(off@, t) by {
                    assert(holds(off@[next as int], t));
                }
            }
            start = gap.end;
            if start >= block.end {
                break;
            }
            next += 1;
        }
        proof! {
            if at(start) < at(block.end) {
                lemma_uncovered(off@, next as int, at(start), at(block.end));
                lemma_push(out@, Span { start, end: block.end });
            } else {
                assert forall|t: int| at(block.end) <= t < at(start) implies covers(off@, t) by {
                    assert(holds(off@[next as int], t));
                }
            }
        }
        if start < block.end {
            out.push(Span {
                start,
                end: block.end,
            });
        }
        i += 1;
    }
    proof! {
        assert(on@.take(on.len() as int) =~= on@);
    }
    out
}

/// The working time in `blocks`, which must be sorted and merged.
///
/// Whatever set `w` of instants the blocks are the part of inside `[lo, hi)`,
/// the result is the working time of `w` in `[lo, hi)`.
#[cfg_attr(verus_only, verus_spec(out =>
    requires
        measured::<T>(),
        merged(blocks@),
    ensures
        forall|w: spec_fn(int) -> bool, lo: int, hi: int| is_work(blocks@, w, lo, hi)
            ==> #[trigger] working_time(w, lo, hi) == size::<T>(out),
))]
pub fn total_length<T: Instant>(blocks: &[Span<T>]) -> T::Length {
    let mut total = T::zero();
    let mut i = 0;
    #[cfg_attr(verus_only, verus_spec(
        invariant
            measured::<T>(),
            0 <= i <= blocks.len(),
            size::<T>(total) == lengths(blocks@.take(i as int)),
        decreases blocks.len() - i,
    ))]
    while i < blocks.len() {
        let block = blocks[i];
        proof! {
            assert(blocks@.take(i + 1).drop_last() =~= blocks@.take(i as int));
        }
        total = T::plus(total, T::length_since(block.end, block.start));
        i += 1;
    }
    proof! {
        assert(blocks@.take(blocks.len() as int) =~= blocks@);
        assert forall|w: spec_fn(int) -> bool, lo: int, hi: int| is_work(blocks@, w, lo, hi)
            implies #[trigger] working_time(w, lo, hi) == size::<T>(total) by {
            lemma_lengths(blocks@, w, lo, hi);
        }
    }
    total
}

/// The working time from `lo` to a later instant, no later than `end`, and
/// that instant, if there are repeating cycles to skip.
///
/// It counts one cycle and multiplies. That count skips nothing itself, as it
/// has only one cycle before it.
#[cfg_attr(verus_only, verus_spec(out =>
    requires
        measured::<S::Time>(),
        chunked(source),
        at(lo) < at(end),
    ensures
        match out {
            Some((time, next)) => at(lo) < at(next) <= at(end) && is_time(source, lo, next, time),
            None => true,
        },
    decreases rank(end) - rank(lo), 0int,
))]
#[inline]
pub fn skip<S: Chunks>(
    source: &S,
    lo: S::Time,
    end: S::Time,
) -> Option<(<S::Time as Instant>::Length, S::Time)> {
    let cycle = S::cycle();
    let cyclic = source.cyclic_after(lo);
    let reach = S::Time::shorter(cyclic, S::Time::length_since(end, lo));
    let cycles = S::Time::times(reach, cycle);
    if cycles > 1 {
        proof! {
            lemma_multiple(cycles as int, size::<S::Time>(cycle));
        }
        if let Some(first) = S::Time::later(lo, cycle) {
            proof! {
                lemma_rank(lo, first, end);
                lemma_rank(first, end, end);
            }
            let one = between(source, lo, first);
            let time = S::Time::multiplied(one, cycles);
            let length = S::Time::multiplied(cycle, cycles);
            if let Some(next) = S::Time::later(lo, length) {
                proof! {
                    assert(is_time(source, lo, first, one));
                    lemma_skip(source, lo, cyclic, cycle, cycles, first, one, next, time);
                }
                return Some((time, next));
            }
        }
    }
    None
}

/// The working time between `a` and `b`, which must not be before `a`.
///
/// Whatever set of instants the source supplies, the result is its working
/// time in `[a, b)`.
#[cfg_attr(verus_only, verus_spec(out =>
    requires
        measured::<S::Time>(),
        chunked(source),
        at(a) <= at(b),
    ensures
        forall|w: spec_fn(int) -> bool| #[trigger] supplies(source, w)
            ==> working_time(w, at(a), at(b)) == size::<S::Time>(out),
    decreases rank(b) - rank(a), 1int,
))]
pub fn between<S: Chunks>(source: &S, a: S::Time, b: S::Time) -> <S::Time as Instant>::Length {
    let mut total = S::Time::zero();
    let mut previous: Option<<S::Time as Instant>::Length> = None;
    let mut lo = a;
    proof! {
        lemma_ordered::<S::Time>();
        assert(is_time(source, a, a, total));
    }
    #[cfg_attr(verus_only, verus_spec(
        invariant
            ordered::<S::Time>(),
            measured::<S::Time>(),
            chunked(source),
            at(a) <= at(lo) <= at(b),
            rank(a) <= rank(lo),
            is_time(source, a, lo, total),
            remembered(source, lo, previous),
        decreases rank(b) - rank(lo),
    ))]
    while lo < b {
        proof! {
            lemma_rank(lo, b, b);
        }
        if let Some((time, next)) = skip(source, lo, b) {
            let sum = S::Time::plus(total, time);
            proof! {
                lemma_adds(source, a, lo, next, total, time, sum);
                lemma_rank(lo, next, b);
            }
            total = sum;
            lo = next;
            previous = None;
            continue;
        }
        let hi = source.chunk_end(lo, b);
        let week = source.is_week(lo, hi);
        let time = match previous {
            Some(time) if week && source.repeats(lo) => {
                proof! {
                    assert(is_time(source, lo, hi, time));
                }
                time
            }
            _ => {
                let blocks = source.blocks(lo, hi);
                proof! {
                    assert(merged(blocks@));
                    assert forall|w: spec_fn(int) -> bool| #[trigger] supplies(source, w)
                        implies is_work(blocks@, w, at(lo), at(hi)) by {}
                }
                total_length(blocks.as_slice())
            }
        };
        let sum = S::Time::plus(total, time);
        proof! {
            assert(is_time(source, lo, hi, time));
            lemma_adds(source, a, lo, hi, total, time, sum);
            lemma_rank(lo, hi, b);
        }
        total = sum;
        previous = if week { Some(time) } else { None };
        proof! {
            if week {
                lemma_remembered(source, lo, hi, time);
            }
            assert(remembered(source, hi, previous));
        }
        lo = hi;
    }
    proof! {
        assert(at(lo) == at(b));
    }
    total
}

/// Why a search found no answer.
#[cfg_attr(verus_only, verus_verify)]
pub enum Stop {
    /// A stretch longer than the search limit has no working time.
    NoWorkingTime,
    /// The range of supported instants ends before the work is done.
    OutOfRange,
}

/// Where a walk stood when it entered a cycle.
#[cfg_attr(verus_only, verus_verify)]
#[derive(Clone, Copy)]
pub struct Cycle<T, L> {
    pub at: T,
    pub left: L,
    /// The time since the last work found.
    pub gap: L,
    /// How far working time repeats from `at` on, in the walk's direction.
    pub cyclic: L,
}

/// How many cycles a walk that is now a whole cycle past `entered` can skip,
/// and the working time in each. `room` is how far the supported instants go
/// on. The walk must still find the last of `left` itself.
#[cfg_attr(verus_only, verus_spec(out =>
    requires
        measured::<T>(),
        size::<T>(length) > 0,
        size::<T>(left) > 0,
        size::<T>(room) >= 0,
        size::<T>(entered.cyclic) > size::<T>(length),
    ensures
        match out {
            Some((n, time)) => {
                &&& n > 0
                &&& size::<T>(gap) <= size::<T>(entered.gap)
                &&& size::<T>(time) == size::<T>(entered.left) - size::<T>(left)
                &&& size::<T>(time) > 0
                &&& (n as int) * size::<T>(time) < size::<T>(left)
                &&& (n as int) * size::<T>(length) <= size::<T>(entered.cyclic) - size::<T>(length)
                &&& (n as int) * size::<T>(length) <= size::<T>(room)
            },
            None => true,
        },
))]
#[inline]
fn cycles_to_skip<T: Instant>(
    entered: Cycle<T, T::Length>,
    length: T::Length,
    gap: T::Length,
    left: T::Length,
    room: T::Length,
) -> Option<(i32, T::Length)> {
    proof! {
        lemma_ordered::<T>();
    }
    let time = T::minus(entered.left, left);
    // A longer gap than on the way in could pass the search limit.
    if time <= T::zero() || gap > entered.gap {
        return None;
    }
    let reach = T::shorter(T::minus(entered.cyclic, length), room);
    let needed = T::times(left, time);
    let within = T::times(reach, length);
    let most = needed.min(within);
    proof! {
        lemma_count(
            needed as int,
            within as int,
            most as int,
            size::<T>(time),
            size::<T>(left),
            size::<T>(reach),
            size::<T>(length),
        );
    }
    let n = if T::multiplied(time, most) >= left {
        most - 1
    } else {
        most
    };
    if n <= 0 {
        return None;
    }
    Some((n, time))
}

/// An instant, the edge of the last work found and the work left.
type Skipped<T> = (T, T, <T as Instant>::Length);

/// Where a walk that is now a whole cycle past `entered` stands after the
/// cycles it can skip, if there are any.
#[cfg_attr(verus_only, verus_spec(out =>
    requires
        measured::<S::Time>(),
        call_ensures(S::cycle, (), length),
        size::<S::Time>(length) > 0,
        at(lo) == at(entered.at) + size::<S::Time>(length),
        at(lo) < at(last),
        size::<S::Time>(left) > 0,
        size::<S::Time>(entered.cyclic) > size::<S::Time>(length),
    ensures
        match out {
            Some((next, work, rest)) => {
                &&& at(lo) < at(next) <= at(last)
                &&& size::<S::Time>(rest) > 0
                &&& forall|
                    source: &S,
                    t: S::Time,
                    d: <S::Time as Instant>::Length,
                    limit: <S::Time as Instant>::Length,
                | #[trigger] on_way(source, t, d, limit, at(lo), at(last_work), left)
                    && cycling(source, t, d, limit, length, Some(entered))
                    ==> on_way(source, t, d, limit, at(next), at(work), rest)
            },
            None => true,
        },
))]
#[inline]
pub fn skip_ahead<S: Chunks>(
    entered: Cycle<S::Time, <S::Time as Instant>::Length>,
    length: <S::Time as Instant>::Length,
    lo: S::Time,
    last_work: S::Time,
    left: <S::Time as Instant>::Length,
    last: S::Time,
) -> Option<Skipped<S::Time>> {
    proof! {
        lemma_ordered::<S::Time>();
    }
    let gap = S::Time::length_since(lo, last_work);
    let room = S::Time::length_since(last, lo);
    if let Some((n, time)) = cycles_to_skip::<S::Time>(entered, length, gap, left, room) {
        let skipped = S::Time::multiplied(length, n);
        if let (Some(next), Some(work)) = (
            S::Time::later(lo, skipped),
            S::Time::later(last_work, skipped),
        ) {
            let done = S::Time::multiplied(time, n);
            let rest = S::Time::minus(left, done);
            proof! {
                let cycle = size::<S::Time>(length);
                assert(n * cycle > 0) by (nonlinear_arith)
                    requires
                        n > 0,
                        cycle > 0,
                ;
                assert forall|
                    source: &S,
                    t: S::Time,
                    d: <S::Time as Instant>::Length,
                    limit: <S::Time as Instant>::Length,
                | #[trigger] on_way(source, t, d, limit, at(lo), at(last_work), left)
                    && cycling(source, t, d, limit, length, Some(entered))
                    implies on_way(source, t, d, limit, at(next), at(work), rest) by {
                    lemma_skip_ahead(
                        source,
                        t,
                        d,
                        limit,
                        length,
                        entered,
                        lo,
                        last_work,
                        left,
                        size::<S::Time>(time),
                        n as int,
                        next,
                        work,
                        rest,
                    );
                }
            }
            return Some((next, work, rest));
        }
    }
    None
}

/// `skip_ahead` for a walk back in time.
#[cfg_attr(verus_only, verus_spec(out =>
    requires
        measured::<S::Time>(),
        call_ensures(S::cycle, (), length),
        size::<S::Time>(length) > 0,
        at(hi) == at(entered.at) - size::<S::Time>(length),
        at(first) < at(hi),
        size::<S::Time>(left) > 0,
        size::<S::Time>(entered.cyclic) > size::<S::Time>(length),
    ensures
        match out {
            Some((next, work, rest)) => {
                &&& at(first) <= at(next) < at(hi)
                &&& size::<S::Time>(rest) > 0
                &&& forall|
                    source: &S,
                    t: S::Time,
                    d: <S::Time as Instant>::Length,
                    limit: <S::Time as Instant>::Length,
                | #[trigger] on_way_back(source, t, d, limit, at(hi), at(last_work), left)
                    && cycling_back(source, t, d, limit, length, Some(entered))
                    ==> on_way_back(source, t, d, limit, at(next), at(work), rest)
            },
            None => true,
        },
))]
#[inline]
pub fn skip_back<S: Chunks>(
    entered: Cycle<S::Time, <S::Time as Instant>::Length>,
    length: <S::Time as Instant>::Length,
    hi: S::Time,
    last_work: S::Time,
    left: <S::Time as Instant>::Length,
    first: S::Time,
) -> Option<Skipped<S::Time>> {
    proof! {
        lemma_ordered::<S::Time>();
    }
    let gap = S::Time::length_since(last_work, hi);
    let room = S::Time::length_since(hi, first);
    if let Some((n, time)) = cycles_to_skip::<S::Time>(entered, length, gap, left, room) {
        let skipped = S::Time::multiplied(length, n);
        if let (Some(next), Some(work)) = (
            S::Time::earlier(hi, skipped),
            S::Time::earlier(last_work, skipped),
        ) {
            let done = S::Time::multiplied(time, n);
            let rest = S::Time::minus(left, done);
            proof! {
                let cycle = size::<S::Time>(length);
                assert(n * cycle > 0) by (nonlinear_arith)
                    requires
                        n > 0,
                        cycle > 0,
                ;
                assert forall|
                    source: &S,
                    t: S::Time,
                    d: <S::Time as Instant>::Length,
                    limit: <S::Time as Instant>::Length,
                | #[trigger] on_way_back(source, t, d, limit, at(hi), at(last_work), left)
                    && cycling_back(source, t, d, limit, length, Some(entered))
                    implies on_way_back(source, t, d, limit, at(next), at(work), rest) by {
                    lemma_skip_back(
                        source,
                        t,
                        d,
                        limit,
                        length,
                        entered,
                        hi,
                        last_work,
                        left,
                        size::<S::Time>(time),
                        n as int,
                        next,
                        work,
                        rest,
                    );
                }
            }
            return Some((next, work, rest));
        }
    }
    None
}

/// The earliest instant with working time `d` after `t`, for `d` of zero or
/// more. The search gives up at a stretch longer than `limit` without working
/// time. `last` is the last supported instant.
///
/// Whatever set of instants the source supplies, `is_forward` states the
/// result.
#[cfg_attr(verus_only, verus_spec(out =>
    requires
        measured::<S::Time>(),
        chunked(source),
        bounded(source, limit),
        at(t) <= at(last),
        size::<S::Time>(d) >= 0,
    ensures
        size::<S::Time>(d) == 0 ==> out == Ok::<S::Time, Stop>(t),
        size::<S::Time>(d) > 0 ==> is_forward(source, t, d, limit, last, out),
))]
#[allow(clippy::too_many_lines)]
pub fn forward<S: Chunks>(
    source: &S,
    t: S::Time,
    d: <S::Time as Instant>::Length,
    limit: <S::Time as Instant>::Length,
    last: S::Time,
) -> Result<S::Time, Stop> {
    proof! {
        lemma_ordered::<S::Time>();
    }
    if d <= S::Time::zero() {
        return Ok(t);
    }
    let length = S::cycle();
    let mut left = d;
    let mut last_work = t;
    let mut previous: Option<<S::Time as Instant>::Length> = None;
    // Whether the week just walked had no working time.
    let mut empty = false;
    let mut cycle: Option<Cycle<S::Time, <S::Time as Instant>::Length>> = None;
    let mut lo = t;
    proof! {
        lemma_begin(source, t, d, limit);
    }
    #[cfg_attr(verus_only, verus_spec(
        invariant
            ordered::<S::Time>(),
            comparable::<S::Time>(),
            measured::<S::Time>(),
            chunked(source),
            bounded(source, limit),
            call_ensures(S::cycle, (), length),
            size::<S::Time>(length) > 0,
            size::<S::Time>(d) > 0,
            size::<S::Time>(left) > 0,
            at(t) <= at(lo) <= at(last),
            on_way(source, t, d, limit, at(lo), at(last_work), left),
            preceded(source, t, lo, last_work, previous),
            after_empty(source, lo, empty),
            cycling(source, t, d, limit, length, cycle),
        decreases rank(last) - rank(lo),
    ))]
    while lo < last {
        proof! {
            lemma_rank(lo, last, last);
        }
        let cyclic = source.cyclic_after(lo);
        let gap = S::Time::length_since(lo, last_work);
        match cycle {
            Some(entered) if S::Time::length_since(lo, entered.at) == length => {
                cycle = None;
                if let Some((next, work, rest)) =
                    skip_ahead::<S>(entered, length, lo, last_work, left, last)
                {
                    proof! {
                        assert(on_way(source, t, d, limit, at(next), at(work), rest));
                        lemma_rank(lo, next, last);
                    }
                    lo = next;
                    last_work = work;
                    left = rest;
                    previous = None;
                    empty = false;
                    continue;
                }
            }
            None if left < d && cyclic > length => {
                proof! {
                    assert(at(lo) - size::<S::Time>(gap) == at(last_work));
                }
                cycle = Some(Cycle {
                    at: lo,
                    left,
                    gap,
                    cyclic,
                });
            }
            _ => {}
        }
        let hi = source.chunk_end(lo, last);
        let week = source.is_week(lo, hi);
        proof! {
            lemma_rank(lo, hi, last);
        }
        if let Some(time) = previous {
            if left > time && week && source.repeats(lo) {
                if let Some(work) = S::Time::later(last_work, S::Time::length_since(hi, lo)) {
                    let rest = S::Time::minus(left, time);
                    proof! {
                        lemma_reuse(source, t, d, limit, lo, hi, last_work, left, time, work, rest);
                        if empty {
                            lemma_empty(source, lo, hi);
                        }
                    }
                    left = rest;
                    last_work = work;
                    lo = hi;
                    continue;
                }
            }
        }
        let blocks = if empty && week && source.repeats(lo) {
            proof! {
                lemma_empty(source, lo, hi);
            }
            Vec::new()
        } else {
            source.blocks(lo, hi)
        };
        let mut time = S::Time::zero();
        let mut i = 0;
        proof! {
            assert(is_chunk(source, blocks@, lo, hi));
            assert(passed(source, t, d, limit, lo, blocks@, 0, last_work, left, time));
        }
        #[cfg_attr(verus_only, verus_spec(
            invariant
                ordered::<S::Time>(),
                comparable::<S::Time>(),
                measured::<S::Time>(),
                size::<S::Time>(d) > 0,
                size::<S::Time>(left) > 0,
                at(hi) <= at(last),
                is_chunk(source, blocks@, lo, hi),
                0 <= i <= blocks.len(),
                passed(source, t, d, limit, lo, blocks@, i as int, last_work, left, time),
            decreases blocks.len() - i,
        ))]
        while i < blocks.len() {
            let block = blocks[i];
            if S::Time::length_since(block.start, last_work) > limit {
                proof! {
                    lemma_too_far(
                        source, t, d, limit, last, lo, hi, blocks@, i as int, last_work, left, time,
                    );
                }
                return Err(Stop::NoWorkingTime);
            }
            let found = S::Time::length_since(block.end, block.start);
            if left <= found {
                if let Some(x) = S::Time::later(block.start, left) {
                    proof! {
                        lemma_arrive(
                            source, t, d, limit, last, lo, hi, blocks@, i as int, last_work, left,
                            time, x,
                        );
                    }
                    return Ok(x);
                }
                // Never reached, as the block ends no earlier.
                proof! {
                    assert(at(block.end) < at(block.start) + size::<S::Time>(left));
                }
                return Err(Stop::OutOfRange);
            }
            let rest = S::Time::minus(left, found);
            let sum = S::Time::plus(time, found);
            proof! {
                lemma_pass(
                    source, t, d, limit, lo, hi, blocks@, i as int, last_work, left, time, rest, sum,
                );
            }
            left = rest;
            time = sum;
            last_work = block.end;
            i += 1;
        }
        if S::Time::length_since(hi, last_work) > limit {
            proof! {
                lemma_too_far(
                    source, t, d, limit, last, lo, hi, blocks@, i as int, last_work, left, time,
                );
            }
            return Err(Stop::NoWorkingTime);
        }
        proof! {
            lemma_leave(source, t, d, limit, lo, hi, blocks@, last_work, left, time);
        }
        previous = if week && time > S::Time::zero() {
            Some(time)
        } else {
            None
        };
        empty = week && blocks.is_empty();
        proof! {
            if empty {
                lemma_no_blocks(source, blocks@, lo, hi);
            }
        }
        lo = hi;
    }
    proof! {
        assert(at(lo) == at(last));
        lemma_run_out(source, t, d, limit, last, last_work, left);
    }
    Err(Stop::OutOfRange)
}

/// The latest instant with working time `d` before `t`, for `d` of zero or
/// more. The search gives up at a stretch longer than `limit` without working
/// time. `first` is the first supported instant.
///
/// Whatever set of instants the source supplies, `is_backward` states the
/// result.
#[cfg_attr(verus_only, verus_spec(out =>
    requires
        measured::<S::Time>(),
        chunked(source),
        bounded(source, limit),
        at(first) <= at(t),
        size::<S::Time>(d) >= 0,
    ensures
        size::<S::Time>(d) == 0 ==> out == Ok::<S::Time, Stop>(t),
        size::<S::Time>(d) > 0 ==> is_backward(source, t, d, limit, first, out),
))]
#[allow(clippy::too_many_lines)]
pub fn backward<S: Chunks>(
    source: &S,
    t: S::Time,
    d: <S::Time as Instant>::Length,
    limit: <S::Time as Instant>::Length,
    first: S::Time,
) -> Result<S::Time, Stop> {
    proof! {
        lemma_ordered::<S::Time>();
    }
    if d <= S::Time::zero() {
        return Ok(t);
    }
    let length = S::cycle();
    let mut left = d;
    let mut last_work = t;
    let mut previous: Option<<S::Time as Instant>::Length> = None;
    // Whether the week just walked had no working time.
    let mut empty = false;
    let mut cycle: Option<Cycle<S::Time, <S::Time as Instant>::Length>> = None;
    let mut hi = t;
    proof! {
        lemma_begin_back(source, t, d, limit);
    }
    #[cfg_attr(verus_only, verus_spec(
        invariant
            ordered::<S::Time>(),
            comparable::<S::Time>(),
            measured::<S::Time>(),
            chunked(source),
            bounded(source, limit),
            call_ensures(S::cycle, (), length),
            size::<S::Time>(length) > 0,
            size::<S::Time>(d) > 0,
            size::<S::Time>(left) > 0,
            at(first) <= at(hi) <= at(t),
            on_way_back(source, t, d, limit, at(hi), at(last_work), left),
            followed(source, t, hi, last_work, previous),
            before_empty(source, hi, empty),
            cycling_back(source, t, d, limit, length, cycle),
        decreases rank(hi) - rank(first),
    ))]
    while hi > first {
        proof! {
            lemma_rank_back(hi, first, first);
        }
        let cyclic = source.cyclic_before(hi);
        let gap = S::Time::length_since(last_work, hi);
        match cycle {
            Some(entered) if S::Time::length_since(entered.at, hi) == length => {
                cycle = None;
                if let Some((next, work, rest)) =
                    skip_back::<S>(entered, length, hi, last_work, left, first)
                {
                    proof! {
                        assert(on_way_back(source, t, d, limit, at(next), at(work), rest));
                        lemma_rank_back(hi, next, first);
                    }
                    hi = next;
                    last_work = work;
                    left = rest;
                    previous = None;
                    empty = false;
                    continue;
                }
            }
            None if left < d && cyclic > length => {
                proof! {
                    assert(at(hi) + size::<S::Time>(gap) == at(last_work));
                }
                cycle = Some(Cycle {
                    at: hi,
                    left,
                    gap,
                    cyclic,
                });
            }
            _ => {}
        }
        let lo = source.chunk_start(hi, first);
        let week = source.is_week(lo, hi);
        proof! {
            lemma_rank_back(hi, lo, first);
        }
        if let Some(time) = previous {
            if left > time && week && source.repeats(hi) {
                if let Some(work) = S::Time::earlier(last_work, S::Time::length_since(hi, lo)) {
                    let rest = S::Time::minus(left, time);
                    proof! {
                        lemma_reuse_back(
                            source, t, d, limit, lo, hi, last_work, left, time, work, rest,
                        );
                        if empty {
                            lemma_empty_back(source, lo, hi);
                        }
                    }
                    left = rest;
                    last_work = work;
                    hi = lo;
                    continue;
                }
            }
        }
        let blocks = if empty && week && source.repeats(hi) {
            proof! {
                lemma_empty_back(source, lo, hi);
            }
            Vec::new()
        } else {
            source.blocks(lo, hi)
        };
        let mut time = S::Time::zero();
        let mut i = blocks.len();
        proof! {
            assert(is_chunk(source, blocks@, lo, hi));
            assert(passed_back(source, t, d, limit, hi, blocks@, i as int, last_work, left, time));
        }
        #[cfg_attr(verus_only, verus_spec(
            invariant
                ordered::<S::Time>(),
                comparable::<S::Time>(),
                measured::<S::Time>(),
                size::<S::Time>(d) > 0,
                size::<S::Time>(left) > 0,
                at(first) <= at(lo),
                is_chunk(source, blocks@, lo, hi),
                0 <= i <= blocks.len(),
                passed_back(source, t, d, limit, hi, blocks@, i as int, last_work, left, time),
            decreases i,
        ))]
        while i > 0 {
            let block = blocks[i - 1];
            if S::Time::length_since(last_work, block.end) > limit {
                proof! {
                    lemma_too_far_back(
                        source, t, d, limit, first, lo, hi, blocks@, i as int, last_work, left, time,
                    );
                }
                return Err(Stop::NoWorkingTime);
            }
            let found = S::Time::length_since(block.end, block.start);
            if left <= found {
                if let Some(x) = S::Time::earlier(block.end, left) {
                    proof! {
                        lemma_arrive_back(
                            source, t, d, limit, first, lo, hi, blocks@, i as int, last_work, left,
                            time, x,
                        );
                    }
                    return Ok(x);
                }
                // Never reached, as the block starts no later.
                proof! {
                    assert(at(block.start) > at(block.end) - size::<S::Time>(left));
                }
                return Err(Stop::OutOfRange);
            }
            let rest = S::Time::minus(left, found);
            let sum = S::Time::plus(time, found);
            proof! {
                lemma_pass_back(
                    source, t, d, limit, lo, hi, blocks@, i as int, last_work, left, time, rest, sum,
                );
            }
            left = rest;
            time = sum;
            last_work = block.start;
            i -= 1;
        }
        if S::Time::length_since(last_work, lo) > limit {
            proof! {
                lemma_too_far_back(
                    source, t, d, limit, first, lo, hi, blocks@, i as int, last_work, left, time,
                );
            }
            return Err(Stop::NoWorkingTime);
        }
        proof! {
            lemma_leave_back(source, t, d, limit, lo, hi, blocks@, last_work, left, time);
        }
        previous = if week && time > S::Time::zero() {
            Some(time)
        } else {
            None
        };
        empty = week && blocks.is_empty();
        proof! {
            if empty {
                lemma_no_blocks(source, blocks@, lo, hi);
            }
        }
        hi = lo;
    }
    proof! {
        assert(at(hi) == at(first));
        lemma_run_out_back(source, t, d, limit, first, last_work, left);
    }
    Err(Stop::OutOfRange)
}
