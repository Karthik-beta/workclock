// SPDX-FileCopyrightText: 2026 Karthik P
// SPDX-License-Identifier: MIT

//! What the block arithmetic means, and the lemmas its proofs use.

#[cfg(verus_only)]
use core::cmp::Ordering;

use vstd::prelude::*;
#[cfg(verus_only)]
use vstd::std_specs::cmp::PartialOrdSpec;

#[cfg(verus_only)]
use crate::kernel::Span;

verus! {

/// How two integers compare.
pub open spec fn compare(a: int, b: int) -> Ordering {
    if a < b {
        Ordering::Less
    } else if a == b {
        Ordering::Equal
    } else {
        Ordering::Greater
    }
}

/// Whether `<`, `<=`, `>` and `>=` on `T` compare the integers `pos` gives.
pub open spec fn compares_as<T: PartialOrd>(pos: spec_fn(T) -> int) -> bool {
    &&& T::obeys_partial_cmp_spec()
    &&& forall|a: T, b: T| #[trigger] a.partial_cmp_spec(&b) == Some(compare(pos(a), pos(b)))
}

/// A map to integers that keeps the order of `T`, if there is one.
pub open spec fn position<T: PartialOrd>() -> spec_fn(T) -> int {
    choose|pos: spec_fn(T) -> int| #[trigger] compares_as::<T>(pos)
}

/// The integer that stands for the instant `t`.
pub open spec fn at<T: PartialOrd>(t: T) -> int {
    position::<T>()(t)
}

/// Whether comparing instants of type `T` compares their integers.
///
/// TRUSTED for `jiff::Timestamp`, the type the engine uses: Verus does not
/// check the engine's calls, nor jiff. By `lemma_ordered` it is enough that
/// timestamps compare as their `as_nanosecond()` do, which the property test
/// `timestamps_compare_as_their_nanoseconds` in the engine checks.
pub open spec fn ordered<T: PartialOrd>() -> bool {
    &&& T::obeys_partial_cmp_spec()
    &&& forall|a: T, b: T| #[trigger] a.partial_cmp_spec(&b) == Some(compare(at(a), at(b)))
}

/// Any map to integers that keeps the order makes `T` ordered.
pub proof fn lemma_ordered<T: PartialOrd>(pos: spec_fn(T) -> int)
    requires
        compares_as::<T>(pos),
    ensures
        ordered::<T>(),
{
    assert(compares_as::<T>(position::<T>()));
}

/// The assumption can be met: integers are ordered.
pub proof fn lemma_integers_are_ordered()
    ensures
        ordered::<i128>(),
{
    lemma_ordered::<i128>(|t: i128| t as int);
}

/// Whether `span` contains the instant at `t`.
pub open spec fn holds<T: PartialOrd>(span: Span<T>, t: int) -> bool {
    at(span.start) <= t < at(span.end)
}

/// Whether any of `spans` contains the instant at `t`.
pub open spec fn covers<T: PartialOrd>(spans: Seq<Span<T>>, t: int) -> bool {
    exists|k: int| 0 <= k < spans.len() && #[trigger] holds(spans[k], t)
}

/// Non-empty spans in order that do not overlap or touch.
pub open spec fn merged<T: PartialOrd>(spans: Seq<Span<T>>) -> bool {
    &&& forall|k: int| 0 <= k < spans.len() ==> at((#[trigger] spans[k]).start) < at(spans[k].end)
    &&& forall|j: int, k: int| 0 <= j < k < spans.len() ==> at((#[trigger] spans[j]).end) < at((#[trigger] spans[k]).start)
}

/// Adding a span adds exactly its instants.
pub proof fn lemma_push<T: PartialOrd>(spans: Seq<Span<T>>, span: Span<T>)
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
pub proof fn lemma_take<T: PartialOrd>(spans: Seq<Span<T>>, i: int)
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
pub proof fn lemma_uncovered<T: PartialOrd>(spans: Seq<Span<T>>, next: int, lo: int, hi: int)
    requires
        merged(spans),
        0 <= next <= spans.len(),
        forall|k: int| 0 <= k < next ==> at((#[trigger] spans[k]).end) <= lo,
        next < spans.len() ==> hi <= at(spans[next].start),
    ensures
        forall|t: int| lo <= t < hi ==> !#[trigger] covers(spans, t),
{
    assert forall|t: int| lo <= t < hi implies !#[trigger] covers(spans, t) by {
        if covers(spans, t) {
            let k = choose|k: int| 0 <= k < spans.len() && #[trigger] holds(spans[k], t);
            if k < next {
                assert(at(spans[k].end) <= lo);
            } else if k > next {
                assert(at(spans[next].end) < at(spans[k].start));
                assert(at(spans[next].start) < at(spans[next].end));
            }
        }
    }
}

} // verus!
