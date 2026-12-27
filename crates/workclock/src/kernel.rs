// SPDX-FileCopyrightText: 2026 Karthik P
// SPDX-License-Identifier: MIT

//! Block arithmetic, proved with Verus (docs/adr/0025).
//!
//! `verification/` compiles this same file and checks the annotations, which
//! a normal build ignores. The code reaches instants only through `Instant`,
//! so it runs on `jiff::Timestamp` as it is. The proofs assume that instants
//! are `ordered` and `measured`, which `verification/src/spec.rs` defines.

#[cfg(verus_only)]
use crate::spec::{
    at, chunked, covers, holds, is_time, is_work, lemma_adds, lemma_lengths, lemma_multiple,
    lemma_ordered, lemma_push, lemma_rank, lemma_remembered, lemma_skip, lemma_take,
    lemma_uncovered, lengths, measured, merged, ordered, rank, remembered, size, supplies,
    working_time,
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
    type Length: Copy;

    fn zero() -> Self::Length;

    /// The time from `earlier` to `self`.
    fn length_since(self, earlier: Self) -> Self::Length;

    fn plus(a: Self::Length, b: Self::Length) -> Self::Length;

    /// The shorter of two lengths.
    fn shorter(a: Self::Length, b: Self::Length) -> Self::Length;

    /// How often `part` fits into `whole`, which must not be negative. A lower
    /// count is always safe.
    fn times(whole: Self::Length, part: Self::Length) -> i32;

    fn multiplied(length: Self::Length, n: i32) -> Self::Length;

    /// The instant `length` after `self`, if it can be represented.
    fn later(self, length: Self::Length) -> Option<Self>;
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
/// of `between` assumes of an implementation.
#[cfg_attr(verus_only, verus_verify)]
pub trait Chunks {
    type Time: Instant;

    /// The working time inside `[lo, hi)`, sorted and merged.
    fn blocks(&self, lo: Self::Time, hi: Self::Time) -> Vec<Span<Self::Time>>;

    /// Where the chunk that starts at `lo` ends, no later than `end`.
    fn chunk_end(&self, lo: Self::Time, end: Self::Time) -> Self::Time;

    /// Whether `[lo, hi)` is a whole week.
    fn is_week(&self, lo: Self::Time, hi: Self::Time) -> bool;

    /// Whether the weeks either side of `at` hold the same working time. A
    /// false answer is always safe.
    fn repeats(&self, at: Self::Time) -> bool;

    /// The time after which working time repeats, where `cyclic_after` says it
    /// does.
    fn cycle() -> <Self::Time as Instant>::Length;

    /// How far working time repeats every `cycle` from `at` on, never negative.
    fn cyclic_after(&self, at: Self::Time) -> <Self::Time as Instant>::Length;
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
