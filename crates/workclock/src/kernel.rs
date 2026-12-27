// SPDX-FileCopyrightText: 2026 Karthik P
// SPDX-License-Identifier: MIT

//! Block arithmetic on integers, proved with Verus (docs/adr/0025).
//!
//! `verification/` compiles this same file and checks the annotations, which
//! a normal build ignores.

#[cfg(verus_only)]
use crate::spec::{covers, holds, lemma_push, lemma_take, lemma_uncovered, merged};
#[cfg(verus_only)]
use vstd::prelude::*;

/// Proof steps, which only Verus reads.
#[cfg(not(verus_only))]
macro_rules! proof {
    ($($steps:tt)*) => {};
}

/// A half-open interval, `[start, end)`.
#[cfg_attr(verus_only, verus_verify)]
#[derive(Clone, Copy)]
pub struct Span {
    pub start: i128,
    pub end: i128,
}

/// Removes `off` from `on`. Both must be sorted and merged.
#[cfg_attr(verus_only, verus_spec(out =>
    requires
        merged(on@),
        merged(off@),
    ensures
        merged(out@),
        forall|t: int| #[trigger] covers(out@, t) == (covers(on@, t) && !covers(off@, t)),
))]
pub fn subtract(on: &[Span], off: &[Span]) -> Vec<Span> {
    let mut out: Vec<Span> = Vec::with_capacity(on.len());
    let mut next = 0;
    let mut i = 0;
    #[cfg_attr(verus_only, verus_spec(
        invariant
            merged(on@),
            merged(off@),
            merged(out@),
            0 <= i <= on.len(),
            0 <= next <= off.len(),
            forall|k: int| 0 <= k < out.len() ==> i > 0 && (#[trigger] out[k]).end <= on[i - 1].end,
            forall|k: int| 0 <= k < next ==> i > 0 && (#[trigger] off[k]).end <= on[i - 1].end,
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
                merged(off@),
                merged(out@),
                0 <= next <= off.len(),
                block.start <= start,
                forall|k: int| 0 <= k < out.len() ==> (#[trigger] out[k]).end < start,
                forall|k: int| 0 <= k < out.len() ==> (#[trigger] out[k]).end <= block.end,
                forall|k: int| 0 <= k < next ==> (#[trigger] off[k]).end <= start,
                forall|k: int| 0 <= k < next ==> (#[trigger] off[k]).end <= block.end,
                forall|t: int| #[trigger] covers(out@, t)
                    == ((covers(on@.take(i as int), t) || block.start <= t < start)
                        && !covers(off@, t)),
            invariant_except_break
                start < block.end,
            ensures
                start < block.end ==> next == off.len() || off[next as int].start >= block.end,
                start >= block.end ==> next < off.len() && off[next as int].start < block.end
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
                    lemma_uncovered(off@, next as int, start as int, gap.start as int);
                    lemma_push(out@, Span { start, end: gap.start });
                }
                out.push(Span {
                    start,
                    end: gap.start,
                });
            }
            proof! {
                assert forall|t: int| gap.start <= t < gap.end implies covers(off@, t) by {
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
            if start < block.end {
                lemma_uncovered(off@, next as int, start as int, block.end as int);
                lemma_push(out@, Span { start, end: block.end });
            } else {
                assert forall|t: int| block.end <= t < start implies covers(off@, t) by {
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
