// SPDX-FileCopyrightText: 2026 Karthik P
// SPDX-License-Identifier: MIT

//! Block arithmetic, proved with Verus (docs/adr/0025).
//!
//! `verification/` compiles this same file and checks the annotations, which
//! a normal build ignores. The code only copies and compares instants, so it
//! runs on `jiff::Timestamp` as it is. The proof assumes that the instants
//! are `ordered`, which `verification/src/spec.rs` defines.

#[cfg(verus_only)]
use crate::spec::{at, covers, holds, lemma_push, lemma_take, lemma_uncovered, merged, ordered};
#[cfg(verus_only)]
use vstd::prelude::*;

/// Proof steps, which only Verus reads.
#[cfg(not(verus_only))]
macro_rules! proof {
    ($($steps:tt)*) => {};
}

/// A half-open interval, `[start, end)`.
#[cfg_attr(verus_only, verus_verify)]
#[cfg_attr(not(verus_only), derive(Debug, PartialEq, Eq))]
#[derive(Clone, Copy)]
pub struct Span<T> {
    pub start: T,
    pub end: T,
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
pub fn subtract<T: Copy + PartialOrd>(on: &[Span<T>], off: &[Span<T>]) -> Vec<Span<T>> {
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
