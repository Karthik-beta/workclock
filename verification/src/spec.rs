// SPDX-FileCopyrightText: 2026 Karthik P
// SPDX-License-Identifier: MIT

//! What the block arithmetic means, and the lemmas its proofs use.

use vstd::prelude::*;

#[cfg(verus_only)]
use crate::kernel::Span;

verus! {

/// Whether `span` contains the instant `t`.
pub open spec fn holds(span: Span, t: int) -> bool {
    span.start <= t < span.end
}

/// Whether any of `spans` contains the instant `t`.
pub open spec fn covers(spans: Seq<Span>, t: int) -> bool {
    exists|k: int| 0 <= k < spans.len() && #[trigger] holds(spans[k], t)
}

/// Non-empty spans in order that do not overlap or touch.
pub open spec fn merged(spans: Seq<Span>) -> bool {
    &&& forall|k: int| 0 <= k < spans.len() ==> (#[trigger] spans[k]).start < spans[k].end
    &&& forall|j: int, k: int| 0 <= j < k < spans.len() ==> (#[trigger] spans[j]).end < (#[trigger] spans[k]).start
}

/// Adding a span adds exactly its instants.
pub proof fn lemma_push(spans: Seq<Span>, span: Span)
    ensures
        forall|t: int| #[trigger] covers(spans.push(span), t) == (covers(spans, t) || holds(span, t)),
{
    let longer = spans.push(span);
    assert forall|t: int| #[trigger] covers(longer, t) == (covers(spans, t) || holds(span, t)) by {
        if covers(spans, t) {
            let k = choose|k: int| 0 <= k < spans.len() && #[trigger] holds(spans[k], t);
            assert(holds(longer[k], t));
        }
        if holds(span, t) {
            assert(holds(longer[spans.len() as int], t));
        }
        if covers(longer, t) {
            let k = choose|k: int| 0 <= k < longer.len() && #[trigger] holds(longer[k], t);
            if k < spans.len() {
                assert(holds(spans[k], t));
            }
        }
    }
}

/// The first `i + 1` spans cover what the first `i` do, and the next one.
pub proof fn lemma_take(spans: Seq<Span>, i: int)
    requires
        0 <= i < spans.len(),
    ensures
        forall|t: int| #[trigger] covers(spans.take(i + 1), t)
            == (covers(spans.take(i), t) || holds(spans[i], t)),
{
    assert(spans.take(i + 1) =~= spans.take(i).push(spans[i]));
    lemma_push(spans.take(i), spans[i]);
}

/// Nothing covers a stretch between the spans before `next` and `next` itself.
pub proof fn lemma_uncovered(spans: Seq<Span>, next: int, lo: int, hi: int)
    requires
        merged(spans),
        0 <= next <= spans.len(),
        forall|k: int| 0 <= k < next ==> (#[trigger] spans[k]).end <= lo,
        next < spans.len() ==> hi <= spans[next].start,
    ensures
        forall|t: int| lo <= t < hi ==> !#[trigger] covers(spans, t),
{
    assert forall|t: int| lo <= t < hi implies !#[trigger] covers(spans, t) by {
        if covers(spans, t) {
            let k = choose|k: int| 0 <= k < spans.len() && #[trigger] holds(spans[k], t);
            if k < next {
                assert(spans[k].end <= lo);
            } else if k > next {
                assert(spans[next].end < spans[k].start);
                assert(spans[next].start < spans[next].end);
            }
        }
    }
}

} // verus!
