// SPDX-FileCopyrightText: 2026 Karthik P
// SPDX-License-Identifier: MIT

//! What the block arithmetic and working time mean, and the lemmas the proofs
//! use.

#[cfg(verus_only)]
use core::cmp::Ordering;

#[cfg(verus_only)]
use vstd::laws_cmp::{obeys_cmp, obeys_cmp_ord};
use vstd::prelude::*;
#[cfg(verus_only)]
use vstd::seq_lib::to_multiset_contains;
#[cfg(verus_only)]
use vstd::std_specs::cmp::{OrdSpec, PartialEqSpec, PartialOrdSpec};
#[cfg(verus_only)]
use vstd::std_specs::slice::key_le;

use crate::kernel::Instant;
#[cfg(verus_only)]
use crate::kernel::{start_of, Chunks, Cycle, Span, Stop};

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

/// Whether the arithmetic on `T` and its lengths of time gives the integers
/// that `pos` and `size` give, in one unit.
///
/// This speaks only of calls that return, so it does not rule out a panic.
///
/// Prophetic, like everything defined from it: Verus requires that of a
/// specification that mentions `call_ensures`, and it only limits where the
/// specification may be used.
#[verifier::prophetic]
pub open spec fn measures_as<T: Instant>(
    pos: spec_fn(T) -> int,
    size: spec_fn(T::Length) -> int,
) -> bool {
    &&& compares_as::<T>(pos)
    &&& compares_as::<T::Length>(size)
    &&& <T::Length as PartialEqSpec>::obeys_eq_spec()
    &&& forall|a: T::Length, b: T::Length| #[trigger] a.eq_spec(&b) == (size(a) == size(b))
    &&& forall|r: T::Length| #[trigger] call_ensures(T::zero, (), r) ==> size(r) == 0
    &&& forall|a: T, b: T, r: T::Length| #[trigger]
        call_ensures(T::length_since, (a, b), r) ==> size(r) == pos(a) - pos(b)
    &&& forall|a: T::Length, b: T::Length, r: T::Length| #[trigger]
        call_ensures(T::plus, (a, b), r) ==> size(r) == size(a) + size(b)
    &&& forall|a: T::Length, b: T::Length, r: T::Length| #[trigger]
        call_ensures(T::minus, (a, b), r) ==> size(r) == size(a) - size(b)
    &&& forall|a: T::Length, b: T::Length, r: T::Length| #[trigger]
        call_ensures(T::shorter, (a, b), r) ==> size(r) == if size(a) <= size(b) {
            size(a)
        } else {
            size(b)
        }
    &&& forall|whole: T::Length, part: T::Length, n: i32| #[trigger]
        call_ensures(T::times, (whole, part), n) ==> size(whole) >= 0 ==> size(part) > 0 ==> n > 0
            ==> (n as int) * size(part) <= size(whole)
    &&& forall|length: T::Length, n: i32, r: T::Length| #[trigger]
        call_ensures(T::multiplied, (length, n), r) ==> size(r) == (n as int) * size(length)
    &&& forall|t: T, length: T::Length, r: Option<T>| #[trigger]
        call_ensures(T::later, (t, length), r) ==> match r {
            Some(later) => pos(later) == pos(t) + size(length),
            None => size(length) >= 0 ==> forall|other: T|
                (#[trigger] pos(other)) < pos(t) + size(length),
        }
    &&& forall|t: T, length: T::Length, r: Option<T>| #[trigger]
        call_ensures(T::earlier, (t, length), r) ==> match r {
            Some(earlier) => pos(earlier) == pos(t) - size(length),
            None => size(length) >= 0 ==> forall|other: T|
                (#[trigger] pos(other)) > pos(t) - size(length),
        }
}

/// Integers for the instants and the lengths of time of `T`, if there are any
/// that agree with its arithmetic.
#[verifier::prophetic]
pub open spec fn model<T: Instant>() -> (spec_fn(T) -> int, spec_fn(T::Length) -> int) {
    choose|pos: spec_fn(T) -> int, size: spec_fn(T::Length) -> int| #[trigger]
        measures_as::<T>(pos, size)
}

/// The integer that stands for the instant `t`.
#[verifier::prophetic]
pub open spec fn at<T: Instant>(t: T) -> int {
    (model::<T>().0)(t)
}

/// The integer that stands for a length of time.
#[verifier::prophetic]
pub open spec fn size<T: Instant>(length: T::Length) -> int {
    (model::<T>().1)(length)
}

/// Whether comparing instants of type `T` compares their integers.
///
/// TRUSTED for `jiff::Timestamp`, the type the engine uses: Verus does not
/// check the engine's calls, nor jiff. By `lemma_measured` it is enough that
/// timestamps compare as their `as_nanosecond()` do, that lengths compare, add
/// up and multiply as their `as_nanos()` do, and that `later` and `earlier`
/// find every instant there is. The engine's property tests check this:
/// `timestamps_compare_as_their_nanoseconds`,
/// `lengths_of_time_compare_as_their_nanoseconds`,
/// `lengths_of_time_add_up_as_their_nanoseconds` and
/// `lengths_of_time_multiply_as_their_nanoseconds`.
#[verifier::prophetic]
pub open spec fn ordered<T: Instant>() -> bool {
    &&& T::obeys_partial_cmp_spec()
    &&& forall|a: T, b: T| #[trigger] a.partial_cmp_spec(&b) == Some(compare(at(a), at(b)))
}

/// Whether `Ord` on `T` is a total order that agrees with `<` and `==`. The
/// standard library's sort asks for this.
///
/// TRUSTED for `jiff::Timestamp`, as `ordered` is. The engine's property test
/// `timestamps_compare_as_their_nanoseconds` checks it.
pub open spec fn sortable<T: Instant + Ord>() -> bool {
    obeys_cmp::<T>()
}

/// Whether comparing lengths of time compares their integers. Follows from
/// `measured`.
#[verifier::prophetic]
pub open spec fn comparable<T: Instant>() -> bool {
    &&& <T::Length as PartialOrdSpec>::obeys_partial_cmp_spec()
    &&& forall|a: T::Length, b: T::Length| #[trigger]
        a.partial_cmp_spec(&b) == Some(compare(size::<T>(a), size::<T>(b)))
    &&& <T::Length as PartialEqSpec>::obeys_eq_spec()
    &&& forall|a: T::Length, b: T::Length| #[trigger]
        a.eq_spec(&b) == (size::<T>(a) == size::<T>(b))
}

/// Whether arithmetic on `T` is arithmetic on its integers.
///
/// TRUSTED for `jiff::Timestamp`, as `ordered` is.
#[verifier::prophetic]
pub open spec fn measured<T: Instant>() -> bool {
    measures_as::<T>(model::<T>().0, model::<T>().1)
}

/// Any integers that agree with the arithmetic of `T` are enough.
pub proof fn lemma_measured<T: Instant>(pos: spec_fn(T) -> int, size: spec_fn(T::Length) -> int)
    requires
        measures_as::<T>(pos, size),
    ensures
        ordered::<T>(),
        measured::<T>(),
{
    assert(measures_as::<T>(model::<T>().0, model::<T>().1));
}

/// Arithmetic that agrees with integers includes comparing as they do.
pub proof fn lemma_ordered<T: Instant>()
    requires
        measured::<T>(),
    ensures
        ordered::<T>(),
        comparable::<T>(),
{
    assert(compares_as::<T>(model::<T>().0));
    assert(compares_as::<T::Length>(model::<T>().1));
}

/// `Ord` on instants compares their integers too.
pub proof fn lemma_sortable<T: Instant + Ord>()
    requires
        ordered::<T>(),
        sortable::<T>(),
    ensures
        <T as OrdSpec>::obeys_cmp_spec(),
        forall|a: T, b: T| #[trigger] a.cmp_spec(&b) == compare(at(a), at(b)),
{
    reveal(obeys_cmp_ord);
    assert forall|a: T, b: T| #[trigger] a.cmp_spec(&b) == compare(at(a), at(b)) by {
        assert(a.partial_cmp_spec(&b) == Some(a.cmp_spec(&b)));
    }
}

/// Integers in the order of the instants of `T`, if there are any.
///
/// Loops over instants count down with these. `at` cannot serve, because it is
/// prophetic, which Verus does not allow in a `decreases` clause.
pub open spec fn ranking<T: Instant>() -> spec_fn(T) -> int {
    choose|pos: spec_fn(T) -> int| #[trigger] compares_as::<T>(pos)
}

/// The place of the instant `t` in the order of all instants.
pub open spec fn rank<T: Instant>(t: T) -> int {
    (ranking::<T>())(t)
}

/// Moving on from `lo` to `next` leaves less of the way to `end`.
pub proof fn lemma_rank<T: Instant>(lo: T, next: T, end: T)
    requires
        measured::<T>(),
        at(lo) < at(next) <= at(end),
    ensures
        0 <= rank(end) - rank(next) < rank(end) - rank(lo),
{
    assert(compares_as::<T>(model::<T>().0));
    assert(compares_as::<T>(ranking::<T>()));
    assert(lo.partial_cmp_spec(&next) == Some(compare(at(lo), at(next))));
    assert(lo.partial_cmp_spec(&next) == Some(compare(rank(lo), rank(next))));
    assert(next.partial_cmp_spec(&end) == Some(compare(at(next), at(end))));
    assert(next.partial_cmp_spec(&end) == Some(compare(rank(next), rank(end))));
}

/// Moving back from `hi` to `next` leaves less of the way to `first`.
pub proof fn lemma_rank_back<T: Instant>(hi: T, next: T, first: T)
    requires
        measured::<T>(),
        at(first) <= at(next) < at(hi),
    ensures
        0 <= rank(next) - rank(first) < rank(hi) - rank(first),
{
    assert(compares_as::<T>(model::<T>().0));
    assert(compares_as::<T>(ranking::<T>()));
    assert(next.partial_cmp_spec(&hi) == Some(compare(at(next), at(hi))));
    assert(next.partial_cmp_spec(&hi) == Some(compare(rank(next), rank(hi))));
    assert(first.partial_cmp_spec(&next) == Some(compare(at(first), at(next))));
    assert(first.partial_cmp_spec(&next) == Some(compare(rank(first), rank(next))));
}

/// The integer in `n`. Without one this never returns, as jiff's arithmetic
/// panics when a result is out of range.
#[verifier::exec_allows_no_decreases_clause]
fn fits(n: Option<i128>) -> (r: i128)
    ensures
        n == Some(r),
{
    match n {
        Some(r) => r,
        None => loop {
        },
    }
}

impl Instant for i128 {
    type Length = i128;

    fn zero() -> (r: i128)
        ensures
            r == 0,
    {
        0
    }

    fn length_since(self, earlier: Self) -> (r: i128)
        ensures
            r == self - earlier,
    {
        fits(self.checked_sub(earlier))
    }

    fn plus(a: i128, b: i128) -> (r: i128)
        ensures
            r == a + b,
    {
        fits(a.checked_add(b))
    }

    fn minus(a: i128, b: i128) -> (r: i128)
        ensures
            r == a - b,
    {
        fits(a.checked_sub(b))
    }

    fn shorter(a: i128, b: i128) -> (r: i128)
        ensures
            r == if a <= b {
                a
            } else {
                b
            },
    {
        if a <= b {
            a
        } else {
            b
        }
    }

    // A lower count is always allowed.
    fn times(whole: i128, part: i128) -> (n: i32)
        ensures
            n == 0,
    {
        0
    }

    fn multiplied(length: i128, n: i32) -> (r: i128)
        ensures
            r == (n as int) * length,
    {
        fits((n as i128).checked_mul(length))
    }

    fn later(self, length: i128) -> (r: Option<i128>)
        ensures
            match r {
                Some(later) => later == self + length,
                None => self + length > i128::MAX || self + length < i128::MIN,
            },
    {
        self.checked_add(length)
    }

    fn earlier(self, length: i128) -> (r: Option<i128>)
        ensures
            match r {
                Some(earlier) => earlier == self - length,
                None => self - length > i128::MAX || self - length < i128::MIN,
            },
    {
        self.checked_sub(length)
    }
}

/// The assumptions can be met: integers meet them.
pub proof fn lemma_integers_are_measured()
    ensures
        ordered::<i128>(),
        sortable::<i128>(),
        measured::<i128>(),
{
    assert(obeys_cmp::<i128>());
    lemma_measured::<i128>(|t: i128| t as int, |length: i128| length as int);
}

/// Whether `span` contains the instant at `t`.
#[verifier::prophetic]
pub open spec fn holds<T: Instant>(span: Span<T>, t: int) -> bool {
    at(span.start) <= t < at(span.end)
}

/// Whether any of `spans` contains the instant at `t`.
#[verifier::prophetic]
pub open spec fn covers<T: Instant>(spans: Seq<Span<T>>, t: int) -> bool {
    exists|k: int| 0 <= k < spans.len() && #[trigger] holds(spans[k], t)
}

/// Non-empty spans in order that do not overlap or touch.
#[verifier::prophetic]
pub open spec fn merged<T: Instant>(spans: Seq<Span<T>>) -> bool {
    &&& forall|k: int| 0 <= k < spans.len() ==> at((#[trigger] spans[k]).start) < at(spans[k].end)
    &&& forall|j: int, k: int| 0 <= j < k < spans.len() ==> at((#[trigger] spans[j]).end) < at((#[trigger] spans[k]).start)
}

/// Adding a span adds exactly its instants.
pub proof fn lemma_push<T: Instant>(spans: Seq<Span<T>>, span: Span<T>)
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
pub proof fn lemma_take<T: Instant>(spans: Seq<Span<T>>, i: int)
    requires
        0 <= i < spans.len(),
    ensures
        forall|t: int| #[trigger] covers(spans.take(i + 1), t)
            == (covers(spans.take(i), t) || holds(spans[i], t)),
{
    assert(spans.take(i + 1) =~= spans.take(i).push(spans[i]));
    lemma_push(spans.take(i), spans[i]);
}

/// Spans that each end after they start.
#[verifier::prophetic]
pub open spec fn filled<T: Instant>(spans: Seq<Span<T>>) -> bool {
    forall|k: int| 0 <= k < spans.len() ==> at((#[trigger] spans[k]).start) < at(spans[k].end)
}

/// Where `union` stands: the first `kept` spans are merged, and those from `i`
/// on are still to add, in the order of their starts.
#[verifier::prophetic]
pub open spec fn merging<T: Instant>(spans: Seq<Span<T>>, kept: int, i: int) -> bool {
    &&& 0 <= kept <= i <= spans.len()
    &&& merged(spans.take(kept))
    &&& forall|k: int| i <= k < spans.len() ==> at((#[trigger] spans[k]).start) < at(spans[k].end)
    &&& forall|j: int, k: int|
        (0 <= j < kept || i <= j) && i <= k && j < k < spans.len() ==> at(
            (#[trigger] spans[j]).start,
        ) <= at((#[trigger] spans[k]).start)
}

/// Whether the instant at `t` is in a span that `union` has merged or has
/// still to add.
#[verifier::prophetic]
pub open spec fn gathered<T: Instant>(spans: Seq<Span<T>>, kept: int, i: int, t: int) -> bool {
    covers(spans.take(kept), t) || covers(spans.skip(i), t)
}

/// If `whole` has every span of `part`, it covers what `part` covers.
pub proof fn lemma_among<T: Instant>(part: Seq<Span<T>>, whole: Seq<Span<T>>)
    requires
        forall|k: int| 0 <= k < part.len() ==> whole.contains(#[trigger] part[k]),
    ensures
        forall|t: int| #[trigger] covers(part, t) ==> covers(whole, t),
{
    assert forall|t: int| #[trigger] covers(part, t) implies covers(whole, t) by {
        let k = choose|k: int| 0 <= k < part.len() && #[trigger] holds(part[k], t);
        assert(whole.contains(part[k]));
        let j = choose|j: int| 0 <= j < whole.len() && #[trigger] whole[j] == part[k];
        assert(holds(whole[j], t));
    }
}

/// The spans from `i` on cover what span `i` does, and the ones after it.
pub proof fn lemma_rest<T: Instant>(spans: Seq<Span<T>>, i: int)
    requires
        0 <= i < spans.len(),
    ensures
        forall|t: int| #[trigger] covers(spans.skip(i), t)
            == (holds(spans[i], t) || covers(spans.skip(i + 1), t)),
{
    let from = spans.skip(i);
    let after = spans.skip(i + 1);
    assert(from[0] == spans[i]);
    assert forall|k: int| 0 <= k < after.len() implies #[trigger] after[k] == from[k + 1] by {}
    assert forall|t: int| #[trigger] covers(from, t) == (holds(spans[i], t) || covers(after, t)) by {
        if covers(from, t) {
            let k = choose|k: int| 0 <= k < from.len() && #[trigger] holds(from[k], t);
            if k > 0 {
                assert(after[k - 1] == from[k]);
                assert(holds(after[k - 1], t));
            }
        }
        if holds(spans[i], t) {
            assert(holds(from[0], t));
        }
        if covers(after, t) {
            let k = choose|k: int| 0 <= k < after.len() && #[trigger] holds(after[k], t);
            assert(holds(from[k + 1], t));
        }
    }
}

/// The standard library's sort by `start_of` puts `a` before `b` only if `a`
/// does not start later.
pub proof fn lemma_sorted_pair<T: Instant + Ord>(a: Span<T>, b: Span<T>)
    requires
        ordered::<T>(),
        sortable::<T>(),
        key_le(start_of::<T>, a, b),
    ensures
        at(a.start) <= at(b.start),
{
    lemma_sortable::<T>();
    assert(call_ensures(start_of::<T>, (&a,), a.start));
    assert(call_ensures(start_of::<T>, (&b,), b.start));
    assert(a.start.cmp_spec(&b.start) != Ordering::Greater);
}

/// Sorting loses no span, and leaves `union` with all of them still to add.
pub proof fn lemma_sorted<T: Instant>(before: Seq<Span<T>>, after: Seq<Span<T>>)
    requires
        filled(before),
        before.to_multiset() == after.to_multiset(),
        forall|j: int, k: int| 0 <= j < k < after.len() ==> at((#[trigger] after[j]).start) <= at(
            (#[trigger] after[k]).start,
        ),
    ensures
        merging(after, 0, 0),
        forall|t: int| #[trigger] covers(before, t) == gathered(after, 0, 0, t),
{
    assert forall|k: int| 0 <= k < after.len() implies before.contains(#[trigger] after[k]) by {
        assert(after.contains(after[k]));
        to_multiset_contains(after, after[k]);
        to_multiset_contains(before, after[k]);
    }
    assert forall|k: int| 0 <= k < before.len() implies after.contains(#[trigger] before[k]) by {
        assert(before.contains(before[k]));
        to_multiset_contains(after, before[k]);
        to_multiset_contains(before, before[k]);
    }
    lemma_among(after, before);
    lemma_among(before, after);
    assert forall|k: int| 0 <= k < after.len() implies at((#[trigger] after[k]).start) < at(
        after[k].end,
    ) by {
        assert(before.contains(after[k]));
        let j = choose|j: int| 0 <= j < before.len() && #[trigger] before[j] == after[k];
        assert(at(before[j].start) < at(before[j].end));
    }
    assert(after.skip(0) =~= after);
    assert(after.take(0).len() == 0);
    assert forall|t: int| #[trigger] covers(before, t) == gathered(after, 0, 0, t) by {
        assert(covers(after, t) == covers(before, t));
    }
}

/// `union` keeps span `i`, which starts after the last merged span ends.
pub proof fn lemma_append<T: Instant>(spans: Seq<Span<T>>, kept: int, i: int)
    requires
        merging(spans, kept, i),
        i < spans.len(),
        kept > 0 ==> at(spans[kept - 1].end) < at(spans[i].start),
    ensures
        merging(spans.update(kept, spans[i]), kept + 1, i + 1),
        forall|t: int| #[trigger] gathered(spans.update(kept, spans[i]), kept + 1, i + 1, t)
            == gathered(spans, kept, i, t),
{
    let next = spans.update(kept, spans[i]);
    let front = spans.take(kept);
    let longer = next.take(kept + 1);
    assert(longer =~= front.push(spans[i]));
    assert(next.skip(i + 1) =~= spans.skip(i + 1));
    lemma_push(front, spans[i]);
    lemma_rest(spans, i);

    assert forall|k: int| 0 <= k < longer.len() implies at((#[trigger] longer[k]).start) < at(
        longer[k].end,
    ) by {
        if k < kept {
            assert(longer[k] == front[k]);
        }
    }
    assert forall|j: int, k: int| 0 <= j < k < longer.len() implies at((#[trigger] longer[j]).end)
        < at((#[trigger] longer[k]).start) by {
        assert(longer[j] == front[j]);
        if k < kept {
            assert(longer[k] == front[k]);
        } else {
            assert(front[kept - 1] == spans[kept - 1]);
            assert(at(front[kept - 1].start) < at(front[kept - 1].end));
            if j < kept - 1 {
                assert(at(front[j].end) < at(front[kept - 1].start));
            }
        }
    }
    assert forall|k: int| i + 1 <= k < next.len() implies at((#[trigger] next[k]).start) < at(
        next[k].end,
    ) by {
        assert(next[k] == spans[k]);
    }
    assert forall|j: int, k: int|
        (0 <= j < kept + 1 || i + 1 <= j) && i + 1 <= k && j < k < next.len() implies at(
        (#[trigger] next[j]).start,
    ) <= at((#[trigger] next[k]).start) by {
        assert(next[k] == spans[k]);
        if j == kept {
            assert(next[j] == spans[i]);
        } else {
            assert(next[j] == spans[j]);
        }
    }
}

/// `union` joins span `i` to the last merged span, which it overlaps or
/// touches.
pub proof fn lemma_join<T: Instant>(spans: Seq<Span<T>>, kept: int, i: int, joined: Span<T>)
    requires
        merging(spans, kept, i),
        kept > 0,
        i < spans.len(),
        at(spans[i].start) <= at(spans[kept - 1].end),
        joined.start == spans[kept - 1].start,
        at(joined.end) == if at(spans[i].end) < at(spans[kept - 1].end) {
            at(spans[kept - 1].end)
        } else {
            at(spans[i].end)
        },
    ensures
        merging(spans.update(kept - 1, joined), kept, i + 1),
        forall|t: int| #[trigger] gathered(spans.update(kept - 1, joined), kept, i + 1, t)
            == gathered(spans, kept, i, t),
{
    let next = spans.update(kept - 1, joined);
    let last = spans[kept - 1];
    let front = spans.take(kept);
    let fewer = spans.take(kept - 1);
    let longer = next.take(kept);
    assert(front =~= fewer.push(last));
    assert(longer =~= fewer.push(joined));
    assert(next.skip(i + 1) =~= spans.skip(i + 1));
    lemma_push(fewer, last);
    lemma_push(fewer, joined);
    lemma_rest(spans, i);
    assert(front[kept - 1] == last);
    assert(at(last.start) < at(last.end));
    assert(at(last.start) <= at(spans[i].start));

    assert forall|k: int| 0 <= k < longer.len() implies at((#[trigger] longer[k]).start) < at(
        longer[k].end,
    ) by {
        if k < kept - 1 {
            assert(longer[k] == front[k]);
        }
    }
    assert forall|j: int, k: int| 0 <= j < k < longer.len() implies at((#[trigger] longer[j]).end)
        < at((#[trigger] longer[k]).start) by {
        assert(longer[j] == front[j]);
        assert(longer[k].start == front[k].start);
    }
    assert forall|k: int| i + 1 <= k < next.len() implies at((#[trigger] next[k]).start) < at(
        next[k].end,
    ) by {
        assert(next[k] == spans[k]);
    }
    assert forall|j: int, k: int|
        (0 <= j < kept || i + 1 <= j) && i + 1 <= k && j < k < next.len() implies at(
        (#[trigger] next[j]).start,
    ) <= at((#[trigger] next[k]).start) by {
        assert(next[k] == spans[k]);
        assert(next[j].start == spans[j].start);
    }
    assert forall|t: int| #[trigger] gathered(next, kept, i + 1, t) == gathered(
        spans,
        kept,
        i,
        t,
    ) by {
        assert(holds(joined, t) == (holds(last, t) || holds(spans[i], t)));
    }
}

/// Nothing covers a stretch between the spans before `next` and `next` itself.
pub proof fn lemma_uncovered<T: Instant>(spans: Seq<Span<T>>, next: int, lo: int, hi: int)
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

/// The working time in `[lo, hi)`, where `w` tells which instants are working
/// time: how many of the range's instants are.
///
/// This is `|W ∩ [a, b)|` in DESIGN.md, which defines `between`, `add` and
/// `sub`.
pub open spec fn working_time(w: spec_fn(int) -> bool, lo: int, hi: int) -> int
    decreases hi - lo,
{
    if hi <= lo {
        0
    } else if w(hi - 1) {
        working_time(w, lo, hi - 1) + 1
    } else {
        working_time(w, lo, hi - 1)
    }
}

/// Whether `spans` are the part of `w` inside `[lo, hi)`.
#[verifier::prophetic]
pub open spec fn is_work<T: Instant>(
    spans: Seq<Span<T>>,
    w: spec_fn(int) -> bool,
    lo: int,
    hi: int,
) -> bool {
    forall|t: int| #[trigger] covers(spans, t) == (lo <= t < hi && w(t))
}

/// The sum of the lengths of `spans`.
#[verifier::prophetic]
pub open spec fn lengths<T: Instant>(spans: Seq<Span<T>>) -> int
    decreases spans.len(),
{
    if spans.len() == 0 {
        0
    } else {
        lengths(spans.drop_last()) + at(spans.last().end) - at(spans.last().start)
    }
}

/// The working time in a range is the sum of that in its two parts.
pub proof fn lemma_split(w: spec_fn(int) -> bool, lo: int, mid: int, hi: int)
    requires
        lo <= mid <= hi,
    ensures
        working_time(w, lo, hi) == working_time(w, lo, mid) + working_time(w, mid, hi),
    decreases hi - mid,
{
    if mid < hi {
        lemma_split(w, lo, mid, hi - 1);
    }
}

/// A range that is all working time, or has none.
pub proof fn lemma_uniform(w: spec_fn(int) -> bool, lo: int, hi: int, work: bool)
    requires
        forall|t: int| lo <= t < hi ==> #[trigger] w(t) == work,
    ensures
        working_time(w, lo, hi) == if work && lo < hi { hi - lo } else { 0 },
    decreases hi - lo,
{
    if lo < hi {
        assert(w(hi - 1) == work);
        lemma_uniform(w, lo, hi - 1, work);
    }
}

/// The lengths of merged spans add up to the working time they are part of.
pub proof fn lemma_lengths<T: Instant>(
    spans: Seq<Span<T>>,
    w: spec_fn(int) -> bool,
    lo: int,
    hi: int,
)
    requires
        merged(spans),
        is_work(spans, w, lo, hi),
    ensures
        working_time(w, lo, hi) == lengths(spans),
    decreases spans.len(),
{
    if spans.len() == 0 {
        assert forall|t: int| lo <= t < hi implies #[trigger] w(t) == false by {
            assert(!covers(spans, t));
        }
        lemma_uniform(w, lo, hi, false);
    } else {
        let n = spans.len() - 1;
        let rest = spans.drop_last();
        let last = spans[n];
        let start = at(last.start);
        let end = at(last.end);
        assert(spans =~= rest.push(last));
        lemma_push(rest, last);

        // The last span lies inside the range.
        assert(start < end);
        assert(holds(last, start) && holds(last, end - 1));
        assert(covers(spans, start) && covers(spans, end - 1));

        assert forall|t: int| #[trigger] covers(rest, t) implies t < start by {
            let k = choose|k: int| 0 <= k < rest.len() && #[trigger] holds(rest[k], t);
            assert(rest[k] == spans[k]);
            assert(at(spans[k].end) < at(spans[n].start));
        }
        assert forall|t: int| #[trigger] covers(rest, t) == (lo <= t < start && w(t)) by {
            assert(covers(spans, t) == (covers(rest, t) || holds(last, t)));
        }
        assert(merged(rest)) by {
            assert forall|k: int| 0 <= k < rest.len() implies #[trigger] rest[k] == spans[k] by {}
        }
        lemma_lengths(rest, w, lo, start);

        assert forall|t: int| start <= t < end implies #[trigger] w(t) == true by {
            assert(holds(last, t));
            assert(covers(spans, t));
        }
        lemma_uniform(w, start, end, true);

        assert forall|t: int| end <= t < hi implies #[trigger] w(t) == false by {
            assert(!covers(rest, t) && !holds(last, t));
            assert(!covers(spans, t));
        }
        lemma_uniform(w, end, hi, false);

        lemma_split(w, lo, start, hi);
        lemma_split(w, start, end, hi);
    }
}

/// Whether `source` moves on, stays inside the range it is asked for and
/// returns sorted and merged blocks.
///
/// This speaks only of calls that return, as `measures_as` does.
///
/// TRUSTED for `Schedule` and `CombinedSchedule`, whose code Verus does not
/// check. Property tests in the engine's `assumptions.rs` sample each clause:
///
/// - Blocks are sorted and merged: `a_chunk_is_a_window_onto_a_wider_one`.
/// - Chunks move on, forward or back, and stay inside the range:
///   `chunks_move_on_inside_the_range`.
/// - Whole weeks are equally long: `chunks_move_on_inside_the_range`.
/// - A cycle is longer than zero, and working time never repeats for less than
///   zero: `working_time_repeats_every_cycle_where_it_is_skipped`.
#[verifier::prophetic]
pub open spec fn chunked<S: Chunks>(source: &S) -> bool {
    &&& forall|lo: S::Time, hi: S::Time, blocks: Vec<Span<S::Time>>| #[trigger]
        call_ensures(S::blocks, (source, lo, hi), blocks) ==> at(lo) < at(hi) ==> merged(blocks@)
    &&& forall|lo: S::Time, end: S::Time, hi: S::Time| #[trigger]
        call_ensures(S::chunk_end, (source, lo, end), hi) ==> at(lo) < at(end) ==> at(lo) < at(hi)
            <= at(end)
    &&& forall|hi: S::Time, first: S::Time, lo: S::Time| #[trigger]
        call_ensures(S::chunk_start, (source, hi, first), lo) ==> at(first) < at(hi) ==> at(first)
            <= at(lo) < at(hi)
    &&& forall|lo: S::Time, hi: S::Time, other_lo: S::Time, other_hi: S::Time|
        (#[trigger] call_ensures(S::is_week, (source, lo, hi), true)
            && #[trigger] call_ensures(S::is_week, (source, other_lo, other_hi), true)) ==> at(hi)
            - at(lo) == at(other_hi) - at(other_lo)
    &&& forall|cycle: <S::Time as Instant>::Length| #[trigger]
        call_ensures(S::cycle, (), cycle) ==> size::<S::Time>(cycle) > 0
    &&& forall|lo: S::Time, cyclic: <S::Time as Instant>::Length| #[trigger]
        call_ensures(S::cyclic_after, (source, lo), cyclic) ==> size::<S::Time>(cyclic) >= 0
    &&& forall|hi: S::Time, cyclic: <S::Time as Instant>::Length| #[trigger]
        call_ensures(S::cyclic_before, (source, hi), cyclic) ==> size::<S::Time>(cyclic) >= 0
}

/// Whether `w` holds the same instants a `cycle` later, inside `[lo, hi)`.
pub open spec fn repeats_every(w: spec_fn(int) -> bool, lo: int, hi: int, cycle: int) -> bool {
    forall|t: int, later: int|
        lo <= t && later == t + cycle && later < hi ==> (#[trigger] w(t)) == (#[trigger] w(later))
}

/// Whether `source` answers from the one set `w` of working instants.
///
/// TRUSTED for `Schedule` and `CombinedSchedule`. Property tests in the
/// engine's `assumptions.rs` sample each clause:
///
/// - The blocks of `[lo, hi)` are the part of `w` inside it:
///   `a_chunk_is_a_window_onto_a_wider_one`.
/// - When `repeats` is true, the weeks either side hold the same working time:
///   `a_true_repeats_means_equal_weeks`.
/// - `w` repeats every `cycle` as far as `cyclic_after` and `cyclic_before` say:
///   `working_time_repeats_every_cycle_where_it_is_skipped`.
#[verifier::prophetic]
pub open spec fn supplies<S: Chunks>(source: &S, w: spec_fn(int) -> bool) -> bool {
    &&& forall|lo: S::Time, hi: S::Time, blocks: Vec<Span<S::Time>>| #[trigger]
        call_ensures(S::blocks, (source, lo, hi), blocks) ==> at(lo) < at(hi) ==> is_work(
            blocks@,
            w,
            at(lo),
            at(hi),
        )
    &&& forall|lo: S::Time, mid: S::Time, hi: S::Time|
        (#[trigger] call_ensures(S::is_week, (source, lo, mid), true)
            && #[trigger] call_ensures(S::is_week, (source, mid, hi), true)
            && call_ensures(S::repeats, (source, mid), true)) ==> repeats_every(
            w,
            at(lo),
            at(hi),
            at(mid) - at(lo),
        )
    &&& forall|
        lo: S::Time,
        cyclic: <S::Time as Instant>::Length,
        cycle: <S::Time as Instant>::Length,
    |
        (#[trigger] call_ensures(S::cyclic_after, (source, lo), cyclic)
            && #[trigger] call_ensures(S::cycle, (), cycle)) ==> repeats_every(
            w,
            at(lo),
            at(lo) + size::<S::Time>(cyclic),
            size::<S::Time>(cycle),
        )
    &&& forall|
        hi: S::Time,
        cyclic: <S::Time as Instant>::Length,
        cycle: <S::Time as Instant>::Length,
    |
        (#[trigger] call_ensures(S::cyclic_before, (source, hi), cyclic)
            && #[trigger] call_ensures(S::cycle, (), cycle)) ==> repeats_every(
            w,
            at(hi) - size::<S::Time>(cyclic),
            at(hi),
            size::<S::Time>(cycle),
        )
}

/// Whether `time` is the working time in `[lo, hi)` of any set that `source`
/// supplies.
#[verifier::prophetic]
pub open spec fn is_time<S: Chunks>(
    source: &S,
    lo: S::Time,
    hi: S::Time,
    time: <S::Time as Instant>::Length,
) -> bool {
    forall|w: spec_fn(int) -> bool| #[trigger] supplies(source, w)
        ==> working_time(w, at(lo), at(hi)) == size::<S::Time>(time)
}

/// Whether `previous`, if there is one, is the working time of any week from
/// `lo` that repeats the one before it.
#[verifier::prophetic]
pub open spec fn remembered<S: Chunks>(
    source: &S,
    lo: S::Time,
    previous: Option<<S::Time as Instant>::Length>,
) -> bool {
    match previous {
        Some(time) => forall|hi: S::Time| #[trigger]
            call_ensures(S::is_week, (source, lo, hi), true) ==> call_ensures(
                S::repeats,
                (source, lo),
                true,
            ) ==> is_time(source, lo, hi, time),
        None => true,
    }
}

/// The working time of a week that was just counted can be remembered.
pub proof fn lemma_remembered<S: Chunks>(
    source: &S,
    before: S::Time,
    lo: S::Time,
    time: <S::Time as Instant>::Length,
)
    requires
        chunked(source),
        at(before) <= at(lo),
        call_ensures(S::is_week, (source, before, lo), true),
        is_time(source, before, lo, time),
    ensures
        remembered(source, lo, Some(time)),
{
    assert forall|hi: S::Time| #[trigger]
        call_ensures(S::is_week, (source, lo, hi), true) && call_ensures(
            S::repeats,
            (source, lo),
            true,
        ) implies is_time(source, lo, hi, time) by {
        assert forall|w: spec_fn(int) -> bool| #[trigger] supplies(source, w) implies working_time(
            w,
            at(lo),
            at(hi),
        ) == size::<S::Time>(time) by {
            let week = at(lo) - at(before);
            assert(at(hi) - at(lo) == week);
            assert(repeats_every(w, at(before), at(hi), week));
            lemma_shift(w, at(before), at(hi), week, at(before), at(lo));
            assert(at(before) + week == at(lo));
            assert(at(lo) + week == at(hi));
            assert(working_time(w, at(before), at(lo)) == size::<S::Time>(time));
        }
    }
}

/// The working times of two ranges that meet add up.
pub proof fn lemma_adds<S: Chunks>(
    source: &S,
    a: S::Time,
    lo: S::Time,
    hi: S::Time,
    total: <S::Time as Instant>::Length,
    time: <S::Time as Instant>::Length,
    sum: <S::Time as Instant>::Length,
)
    requires
        at(a) <= at(lo) <= at(hi),
        is_time(source, a, lo, total),
        is_time(source, lo, hi, time),
        size::<S::Time>(sum) == size::<S::Time>(total) + size::<S::Time>(time),
    ensures
        is_time(source, a, hi, sum),
{
    assert forall|w: spec_fn(int) -> bool| #[trigger] supplies(source, w) implies working_time(
        w,
        at(a),
        at(hi),
    ) == size::<S::Time>(sum) by {
        assert(working_time(w, at(a), at(lo)) == size::<S::Time>(total));
        assert(working_time(w, at(lo), at(hi)) == size::<S::Time>(time));
        lemma_split(w, at(a), at(lo), at(hi));
    }
}

/// More than one cycle ends after the first one does.
pub proof fn lemma_multiple(n: int, cycle: int)
    requires
        n > 1,
        cycle > 0,
    ensures
        0 < cycle < n * cycle,
{
    assert(cycle < n * cycle) by (nonlinear_arith)
        requires
            n > 1,
            cycle > 0,
    ;
}

/// `[a, b)` holds as much working time a cycle later.
pub proof fn lemma_shift(
    w: spec_fn(int) -> bool,
    lo: int,
    hi: int,
    cycle: int,
    a: int,
    b: int,
)
    requires
        repeats_every(w, lo, hi, cycle),
        lo <= a <= b,
        b + cycle <= hi,
    ensures
        working_time(w, a, b) == working_time(w, a + cycle, b + cycle),
    decreases b - a,
{
    if a < b {
        lemma_shift(w, lo, hi, cycle, a, b - 1);
        let later = b + cycle - 1;
        assert(b - 1 + cycle == later);
        assert(w(b - 1) == w(later));
        assert(working_time(w, a, b - 1) == working_time(w, a + cycle, later));
    }
}

/// `n` cycles hold `n` times the working time of the first.
pub proof fn lemma_cycles(w: spec_fn(int) -> bool, lo: int, hi: int, cycle: int, n: int)
    requires
        repeats_every(w, lo, hi, cycle),
        cycle > 0,
        n >= 0,
        lo + n * cycle <= hi,
    ensures
        working_time(w, lo, lo + n * cycle) == n * working_time(w, lo, lo + cycle),
    decreases n,
{
    let one = working_time(w, lo, lo + cycle);
    if n == 0 {
        assert(n * cycle == 0) by (nonlinear_arith)
            requires
                n == 0,
        ;
        assert(n * one == 0) by (nonlinear_arith)
            requires
                n == 0,
        ;
    } else {
        let rest = (n - 1) * cycle;
        assert(n * cycle == rest + cycle) by (nonlinear_arith)
            requires
                rest == (n - 1) * cycle,
        ;
        assert(n * one == (n - 1) * one + one) by (nonlinear_arith);
        assert(rest >= 0) by (nonlinear_arith)
            requires
                rest == (n - 1) * cycle,
                n >= 1,
                cycle > 0,
        ;
        lemma_cycles(w, lo, hi, cycle, n - 1);
        lemma_shift(w, lo, hi, cycle, lo, lo + rest);
        assert(lo + rest + cycle == lo + n * cycle);
        lemma_split(w, lo, lo + cycle, lo + n * cycle);
    }
}

/// `n` cycles from `lo` hold `n` times the working time `one` of the first,
/// wherever working time repeats that far.
pub proof fn lemma_skip<S: Chunks>(
    source: &S,
    lo: S::Time,
    cyclic: <S::Time as Instant>::Length,
    cycle: <S::Time as Instant>::Length,
    n: i32,
    first: S::Time,
    one: <S::Time as Instant>::Length,
    next: S::Time,
    time: <S::Time as Instant>::Length,
)
    requires
        call_ensures(S::cyclic_after, (source, lo), cyclic),
        call_ensures(S::cycle, (), cycle),
        size::<S::Time>(cycle) > 0,
        n > 0,
        (n as int) * size::<S::Time>(cycle) <= size::<S::Time>(cyclic),
        at(first) == at(lo) + size::<S::Time>(cycle),
        is_time(source, lo, first, one),
        at(next) == at(lo) + (n as int) * size::<S::Time>(cycle),
        size::<S::Time>(time) == (n as int) * size::<S::Time>(one),
    ensures
        is_time(source, lo, next, time),
{
    assert forall|w: spec_fn(int) -> bool| #[trigger] supplies(source, w) implies working_time(
        w,
        at(lo),
        at(next),
    ) == size::<S::Time>(time) by {
        let hi = at(lo) + size::<S::Time>(cyclic);
        assert(repeats_every(w, at(lo), hi, size::<S::Time>(cycle)));
        lemma_cycles(w, at(lo), hi, size::<S::Time>(cycle), n as int);
        assert(working_time(w, at(lo), at(first)) == size::<S::Time>(one));
    }
}

/// Whether `[lo, hi)` has no working time.
pub open spec fn idle(w: spec_fn(int) -> bool, lo: int, hi: int) -> bool {
    forall|t: int| lo <= t < hi ==> !#[trigger] w(t)
}

/// Whether `[lo, hi)` is all working time.
pub open spec fn busy(w: spec_fn(int) -> bool, lo: int, hi: int) -> bool {
    forall|t: int| lo <= t < hi ==> #[trigger] w(t)
}

/// Whether a search for `d` of working time from `t` gives up: some stretch
/// longer than `limit` has no working time, and begins before the work is
/// done. It ends no later than `last`, the last supported instant.
pub open spec fn gives_up(w: spec_fn(int) -> bool, t: int, d: int, limit: int, last: int) -> bool {
    exists|s: int, e: int|
        t <= s && e <= last && e - s > limit && #[trigger] idle(w, s, e) && working_time(w, t, s)
            < d
}

/// Whether `x` is the earliest instant with working time `d` since `t`.
pub open spec fn earliest(w: spec_fn(int) -> bool, t: int, d: int, x: int) -> bool {
    &&& t <= x
    &&& working_time(w, t, x) == d
    &&& forall|y: int| t <= y < x ==> #[trigger] working_time(w, t, y) < d
}

/// Whether `out` is what DESIGN.md says `add` returns for `d > 0`.
#[verifier::prophetic]
pub open spec fn answers<T: Instant>(
    w: spec_fn(int) -> bool,
    t: int,
    d: int,
    limit: int,
    last: int,
    out: Result<T, Stop>,
) -> bool {
    match out {
        Ok(x) => {
            &&& !gives_up(w, t, d, limit, last)
            &&& earliest(w, t, d, at(x))
            &&& at(x) <= last
        },
        Err(Stop::NoWorkingTime) => gives_up(w, t, d, limit, last),
        Err(Stop::OutOfRange) => {
            &&& !gives_up(w, t, d, limit, last)
            &&& working_time(w, t, last) < d
        },
    }
}

/// Whether `out` is right for any set of instants that `source` supplies.
#[verifier::prophetic]
pub open spec fn is_forward<S: Chunks>(
    source: &S,
    t: S::Time,
    d: <S::Time as Instant>::Length,
    limit: <S::Time as Instant>::Length,
    last: S::Time,
    out: Result<S::Time, Stop>,
) -> bool {
    forall|w: spec_fn(int) -> bool| #[trigger] supplies(source, w)
        ==> answers(w, at(t), size::<S::Time>(d), size::<S::Time>(limit), at(last), out)
}

/// Working time is never negative.
pub proof fn lemma_not_negative(w: spec_fn(int) -> bool, lo: int, hi: int)
    ensures
        working_time(w, lo, hi) >= 0,
    decreases hi - lo,
{
    if lo < hi {
        lemma_not_negative(w, lo, hi - 1);
    }
}

/// A longer range holds no less working time.
pub proof fn lemma_grows(w: spec_fn(int) -> bool, t: int, a: int, b: int)
    requires
        t <= a <= b,
    ensures
        working_time(w, t, a) <= working_time(w, t, b),
{
    lemma_split(w, t, a, b);
    lemma_not_negative(w, a, b);
}

/// Exactly one answer is right.
pub proof fn lemma_one_answer<T: Instant>(
    w: spec_fn(int) -> bool,
    t: int,
    d: int,
    limit: int,
    last: int,
    a: Result<T, Stop>,
    b: Result<T, Stop>,
)
    requires
        answers(w, t, d, limit, last, a),
        answers(w, t, d, limit, last, b),
    ensures
        match (a, b) {
            (Ok(x), Ok(y)) => at(x) == at(y),
            (Err(Stop::NoWorkingTime), Err(Stop::NoWorkingTime)) => true,
            (Err(Stop::OutOfRange), Err(Stop::OutOfRange)) => true,
            _ => false,
        },
{
    if let Ok(x) = a {
        lemma_grows(w, t, at(x), last);
    }
    if let Ok(y) = b {
        lemma_grows(w, t, at(y), last);
    }
}

/// How a walk for `d` of working time from `t` stands at `lo`: `left` is still
/// to find, `last_work` is where the last work found ends, or `t`, and no
/// stretch so far is longer than `limit` without working time.
pub open spec fn walked(
    w: spec_fn(int) -> bool,
    t: int,
    d: int,
    limit: int,
    lo: int,
    last_work: int,
    left: int,
) -> bool {
    &&& t <= last_work <= lo
    &&& left > 0
    &&& limit >= 0
    &&& working_time(w, t, last_work) == d - left
    &&& idle(w, last_work, lo)
    &&& last_work == t || w(last_work - 1)
    &&& forall|s: int, e: int| t <= s && e <= lo && #[trigger] idle(w, s, e) ==> e - s <= limit
}

/// All the work found lies before `last_work`.
pub proof fn lemma_found_so_far(
    w: spec_fn(int) -> bool,
    t: int,
    d: int,
    limit: int,
    lo: int,
    last_work: int,
    left: int,
)
    requires
        walked(w, t, d, limit, lo, last_work, left),
    ensures
        working_time(w, t, lo) == d - left,
{
    assert forall|x: int| last_work <= x < lo implies #[trigger] w(x) == false by {}
    lemma_uniform(w, last_work, lo, false);
    lemma_split(w, t, last_work, lo);
}

/// A walk crosses a stretch without working time.
pub proof fn lemma_wait(
    w: spec_fn(int) -> bool,
    t: int,
    d: int,
    limit: int,
    lo: int,
    last_work: int,
    left: int,
    next: int,
)
    requires
        walked(w, t, d, limit, lo, last_work, left),
        lo <= next,
        idle(w, lo, next),
        next - last_work <= limit,
    ensures
        walked(w, t, d, limit, next, last_work, left),
{
    assert forall|x: int| last_work <= x < next implies !#[trigger] w(x) by {
        if x < lo {
        }
    }
    assert forall|s: int, e: int| t <= s && e <= next && #[trigger] idle(w, s, e) implies e - s
        <= limit by {
        if e > lo && s < last_work {
            assert(w(last_work - 1));
        }
    }
}

/// A stretch without working time that is too long ends the walk.
pub proof fn lemma_gives_up(
    w: spec_fn(int) -> bool,
    t: int,
    d: int,
    limit: int,
    lo: int,
    last_work: int,
    left: int,
    next: int,
    last: int,
)
    requires
        walked(w, t, d, limit, lo, last_work, left),
        lo <= next <= last,
        idle(w, lo, next),
        next - last_work > limit,
    ensures
        gives_up(w, t, d, limit, last),
{
    assert(idle(w, last_work, next)) by {
        assert forall|x: int| last_work <= x < next implies !#[trigger] w(x) by {
            if x < lo {
            }
        }
    }
}

/// A walk passes a block that ends before the work is done.
pub proof fn lemma_work(
    w: spec_fn(int) -> bool,
    t: int,
    d: int,
    limit: int,
    start: int,
    last_work: int,
    left: int,
    end: int,
)
    requires
        walked(w, t, d, limit, start, last_work, left),
        start < end,
        busy(w, start, end),
        end - start < left,
    ensures
        walked(w, t, d, limit, end, end, left - (end - start)),
{
    lemma_found_so_far(w, t, d, limit, start, last_work, left);
    assert forall|x: int| start <= x < end implies #[trigger] w(x) == true by {}
    lemma_uniform(w, start, end, true);
    lemma_split(w, t, start, end);
    assert(w(end - 1));
    assert forall|s: int, e: int| t <= s && e <= end && #[trigger] idle(w, s, e) implies e - s
        <= limit by {
        if e > start && s < e {
            if s < start {
                assert(w(start));
            } else {
                assert(w(s));
            }
        }
    }
}

/// A walk ends in the block where the work is done.
pub proof fn lemma_done(
    w: spec_fn(int) -> bool,
    t: int,
    d: int,
    limit: int,
    start: int,
    last_work: int,
    left: int,
    end: int,
    last: int,
)
    requires
        walked(w, t, d, limit, start, last_work, left),
        start < end <= last,
        busy(w, start, end),
        left <= end - start,
    ensures
        earliest(w, t, d, start + left),
        !gives_up(w, t, d, limit, last),
{
    let x = start + left;
    lemma_found_so_far(w, t, d, limit, start, last_work, left);
    assert forall|y: int| start <= y < x implies #[trigger] w(y) == true by {}
    lemma_uniform(w, start, x, true);
    lemma_split(w, t, start, x);
    assert forall|y: int| t <= y < x implies #[trigger] working_time(w, t, y) < d by {
        if y <= start {
            lemma_grows(w, t, y, start);
        } else {
            lemma_uniform(w, start, y, true);
            lemma_split(w, t, start, y);
        }
    }
    assert forall|s: int, e: int|
        t <= s && e <= last && e - s > limit && #[trigger] idle(w, s, e) implies working_time(
        w,
        t,
        s,
    ) >= d by {
        if s >= x {
            lemma_grows(w, t, x, s);
        } else if e > start {
            if s < start {
                assert(w(start));
            } else {
                assert(w(s));
            }
        }
    }
}

/// A week that repeats the one before it moves the walk on by a week.
pub proof fn lemma_week(
    w: spec_fn(int) -> bool,
    t: int,
    d: int,
    limit: int,
    before: int,
    lo: int,
    hi: int,
    last_work: int,
    left: int,
    time: int,
)
    requires
        walked(w, t, d, limit, lo, last_work, left),
        t <= before < last_work,
        hi - lo == lo - before,
        hi - lo <= limit,
        repeats_every(w, before, hi, lo - before),
        working_time(w, before, lo) == time,
        time < left,
    ensures
        walked(w, t, d, limit, hi, last_work + (hi - lo), left - time),
        working_time(w, lo, hi) == time,
{
    let week = hi - lo;
    let work = last_work + week;
    assert(lo - before == week);
    lemma_shift(w, before, hi, week, before, lo);
    assert(before + week == lo && lo + week == hi);
    assert(w(last_work - 1));
    assert(work - 1 == last_work - 1 + week);
    assert(w(work - 1));
    assert forall|x: int| work <= x < hi implies #[trigger] w(x) == false by {
        let earlier = x - week;
        assert(x == earlier + week);
        assert(!w(earlier));
        assert(w(earlier) == w(x));
    }
    lemma_found_so_far(w, t, d, limit, lo, last_work, left);
    lemma_split(w, t, lo, hi);
    lemma_uniform(w, work, hi, false);
    lemma_split(w, t, work, hi);
    assert forall|s: int, e: int| t <= s && e <= hi && #[trigger] idle(w, s, e) implies e - s
        <= limit by {
        if e > lo {
            if s < last_work {
                assert(w(last_work - 1));
            } else if s < work && e >= work {
                assert(w(work - 1));
            }
        }
    }
}

/// A cycle that repeats the one before it moves the walk on by a cycle, if the
/// walk leaves the one before no further from the last work than it entered it.
pub proof fn lemma_cycle(
    w: spec_fn(int) -> bool,
    t: int,
    d: int,
    limit: int,
    start: int,
    start_work: int,
    start_left: int,
    lo: int,
    last_work: int,
    left: int,
    hi: int,
    cycle: int,
    time: int,
)
    requires
        walked(w, t, d, limit, start, start_work, start_left),
        walked(w, t, d, limit, lo, last_work, left),
        lo - last_work <= start - start_work,
        lo == start + cycle,
        cycle > 0,
        time == start_left - left,
        0 < time < left,
        repeats_every(w, start, hi, cycle),
        lo + cycle <= hi,
    ensures
        walked(w, t, d, limit, lo + cycle, last_work + cycle, left - time),
{
    let next = lo + cycle;
    let work = last_work + cycle;
    lemma_found_so_far(w, t, d, limit, start, start_work, start_left);
    lemma_found_so_far(w, t, d, limit, lo, last_work, left);
    lemma_split(w, t, start, lo);
    if last_work <= start {
        assert forall|x: int| start <= x < lo implies #[trigger] w(x) == false by {}
        lemma_uniform(w, start, lo, false);
    }
    assert(start < last_work);
    assert(w(last_work - 1));
    assert(work - 1 == last_work - 1 + cycle);
    assert(w(work - 1));
    lemma_shift(w, start, hi, cycle, start, lo);
    assert(start + cycle == lo && lo + cycle == next);
    assert forall|x: int| work <= x < next implies #[trigger] w(x) == false by {
        let earlier = x - cycle;
        assert(x == earlier + cycle);
        assert(!w(earlier));
        assert(w(earlier) == w(x));
    }
    lemma_split(w, t, lo, next);
    lemma_uniform(w, work, next, false);
    lemma_split(w, t, work, next);
    assert forall|s: int, e: int| t <= s && e <= next && #[trigger] idle(w, s, e) implies e - s
        <= limit by {
        if e > lo {
            if s < last_work {
                assert(w(last_work - 1));
            } else if s < lo {
                // The stretch goes on into the first cycle as the walk did.
                assert forall|x: int| start_work <= x < e - cycle implies !#[trigger] w(x) by {
                    if x >= start {
                        let later = x + cycle;
                        assert(!w(later));
                        assert(w(x) == w(later));
                    }
                }
                assert(idle(w, start_work, e - cycle));
            } else {
                assert forall|x: int| s - cycle <= x < e - cycle implies !#[trigger] w(x) by {
                    let later = x + cycle;
                    assert(!w(later));
                    assert(w(x) == w(later));
                }
                assert(idle(w, s - cycle, e - cycle));
            }
        }
    }
}

/// `n` more cycles move the walk on by `n` cycles.
pub proof fn lemma_more_cycles(
    w: spec_fn(int) -> bool,
    t: int,
    d: int,
    limit: int,
    start: int,
    start_work: int,
    start_left: int,
    lo: int,
    last_work: int,
    left: int,
    hi: int,
    cycle: int,
    time: int,
    n: int,
)
    requires
        walked(w, t, d, limit, start, start_work, start_left),
        walked(w, t, d, limit, lo, last_work, left),
        lo - last_work <= start - start_work,
        lo == start + cycle,
        cycle > 0,
        time == start_left - left,
        time > 0,
        n >= 0,
        n * time < left,
        repeats_every(w, start, hi, cycle),
        lo + n * cycle <= hi,
    ensures
        walked(w, t, d, limit, lo + n * cycle, last_work + n * cycle, left - n * time),
    decreases n,
{
    if n == 0 {
        assert(n * cycle == 0 && n * time == 0) by (nonlinear_arith)
            requires
                n == 0,
        ;
    } else {
        let rest = (n - 1) * cycle;
        let rest_time = (n - 1) * time;
        assert(n * cycle == rest + cycle) by (nonlinear_arith)
            requires
                rest == (n - 1) * cycle,
        ;
        assert(n * time == rest_time + time) by (nonlinear_arith)
            requires
                rest_time == (n - 1) * time,
        ;
        assert(rest >= 0) by (nonlinear_arith)
            requires
                rest == (n - 1) * cycle,
                n >= 1,
                cycle > 0,
        ;
        assert(rest_time >= 0) by (nonlinear_arith)
            requires
                rest_time == (n - 1) * time,
                n >= 1,
                time > 0,
        ;
        lemma_cycle(
            w,
            t,
            d,
            limit,
            start,
            start_work,
            start_left,
            lo,
            last_work,
            left,
            hi,
            cycle,
            time,
        );
        assert(repeats_every(w, lo, hi, cycle));
        lemma_more_cycles(
            w,
            t,
            d,
            limit,
            lo,
            last_work,
            left,
            lo + cycle,
            last_work + cycle,
            left - time,
            hi,
            cycle,
            time,
            n - 1,
        );
        assert(lo + cycle + rest == lo + n * cycle);
        assert(last_work + cycle + rest == last_work + n * cycle);
        assert(left - time - rest_time == left - n * time);
    }
}

/// The number of cycles that a walk skips keeps to both bounds, and leaves
/// some of `left`. `n` is the smaller of `needed` and `within`.
pub proof fn lemma_count(
    needed: int,
    within: int,
    n: int,
    time: int,
    left: int,
    reach: int,
    cycle: int,
)
    requires
        time > 0,
        cycle > 0,
        left > 0,
        n <= needed,
        n <= within,
        needed > 0 ==> needed * time <= left,
        within > 0 ==> within * cycle <= reach,
    ensures
        n <= 0 ==> n * time < left,
        n > 0 ==> n * cycle <= reach && (n - 1) * cycle <= reach && (n - 1) * time < left,
{
    if n <= 0 {
        assert(n * time <= 0) by (nonlinear_arith)
            requires
                n <= 0,
                time > 0,
        ;
    } else {
        assert(n * time <= needed * time) by (nonlinear_arith)
            requires
                n <= needed,
                time > 0,
        ;
        assert(n * cycle <= within * cycle) by (nonlinear_arith)
            requires
                n <= within,
                cycle > 0,
        ;
        assert((n - 1) * time == n * time - time) by (nonlinear_arith);
        assert((n - 1) * cycle == n * cycle - cycle) by (nonlinear_arith);
    }
}

/// How a walk stands at `lo`, for any set that `source` supplies.
#[verifier::prophetic]
pub open spec fn on_way<S: Chunks>(
    source: &S,
    t: S::Time,
    d: <S::Time as Instant>::Length,
    limit: <S::Time as Instant>::Length,
    lo: int,
    last_work: int,
    left: <S::Time as Instant>::Length,
) -> bool {
    forall|w: spec_fn(int) -> bool| #[trigger] supplies(source, w) ==> walked(
        w,
        at(t),
        size::<S::Time>(d),
        size::<S::Time>(limit),
        lo,
        last_work,
        size::<S::Time>(left),
    )
}

/// Whether `limit`, the longest stretch without working time that a search
/// crosses, is at least a week. A walk does not check the gap that leads into
/// a week it reuses.
///
/// TRUSTED for the search limit of `Schedule` and `CombinedSchedule`. The
/// engine's property test `a_search_crosses_at_least_a_week` samples it.
#[verifier::prophetic]
pub open spec fn bounded<S: Chunks>(source: &S, limit: <S::Time as Instant>::Length) -> bool {
    &&& size::<S::Time>(limit) >= 0
    &&& forall|lo: S::Time, hi: S::Time| #[trigger]
        call_ensures(S::is_week, (source, lo, hi), true) ==> at(hi) - at(lo) <= size::<S::Time>(
            limit,
        )
}

/// A walk starts with nothing found.
pub proof fn lemma_begin<S: Chunks>(
    source: &S,
    t: S::Time,
    d: <S::Time as Instant>::Length,
    limit: <S::Time as Instant>::Length,
)
    requires
        size::<S::Time>(d) > 0,
        size::<S::Time>(limit) >= 0,
    ensures
        on_way(source, t, d, limit, at(t), at(t), d),
{
}

/// A walk that reaches the last supported instant fails.
pub proof fn lemma_run_out<S: Chunks>(
    source: &S,
    t: S::Time,
    d: <S::Time as Instant>::Length,
    limit: <S::Time as Instant>::Length,
    last: S::Time,
    last_work: S::Time,
    left: <S::Time as Instant>::Length,
)
    requires
        on_way(source, t, d, limit, at(last), at(last_work), left),
    ensures
        is_forward(source, t, d, limit, last, Err(Stop::OutOfRange)),
{
    assert forall|w: spec_fn(int) -> bool| #[trigger] supplies(source, w) implies answers::<
        S::Time,
    >(
        w,
        at(t),
        size::<S::Time>(d),
        size::<S::Time>(limit),
        at(last),
        Err(Stop::OutOfRange),
    ) by {
        lemma_found_so_far(
            w,
            at(t),
            size::<S::Time>(d),
            size::<S::Time>(limit),
            at(last),
            at(last_work),
            size::<S::Time>(left),
        );
    }
}

/// Whether `previous`, if there is one, is the working time of the week before
/// `lo`, in which `last_work` lies.
#[verifier::prophetic]
pub open spec fn preceded<S: Chunks>(
    source: &S,
    t: S::Time,
    lo: S::Time,
    last_work: S::Time,
    previous: Option<<S::Time as Instant>::Length>,
) -> bool {
    match previous {
        Some(time) => exists|before: S::Time|
            {
                &&& #[trigger] call_ensures(S::is_week, (source, before, lo), true)
                &&& at(t) <= at(before)
                &&& is_time(source, before, lo, time)
                &&& forall|w: spec_fn(int) -> bool| #[trigger]
                    supplies(source, w) ==> at(before) < at(last_work)
            },
        None => true,
    }
}

/// Whether no set that `source` supplies has working time in `[lo, hi)`.
#[verifier::prophetic]
pub open spec fn is_empty<S: Chunks>(source: &S, lo: S::Time, hi: S::Time) -> bool {
    forall|w: spec_fn(int) -> bool| #[trigger] supplies(source, w) ==> idle(w, at(lo), at(hi))
}

/// Whether the week before `lo` has no working time, if `empty` says so.
#[verifier::prophetic]
pub open spec fn after_empty<S: Chunks>(source: &S, lo: S::Time, empty: bool) -> bool {
    empty ==> exists|before: S::Time|
        #[trigger] call_ensures(S::is_week, (source, before, lo), true) && is_empty(
            source,
            before,
            lo,
        )
}

/// Whether the week after `hi` has no working time, if `empty` says so.
#[verifier::prophetic]
pub open spec fn before_empty<S: Chunks>(source: &S, hi: S::Time, empty: bool) -> bool {
    empty ==> exists|after: S::Time|
        #[trigger] call_ensures(S::is_week, (source, hi, after), true) && is_empty(
            source,
            hi,
            after,
        )
}

/// A chunk without blocks has no working time.
pub proof fn lemma_no_blocks<S: Chunks>(
    source: &S,
    blocks: Seq<Span<S::Time>>,
    lo: S::Time,
    hi: S::Time,
)
    requires
        is_chunk(source, blocks, lo, hi),
        blocks.len() == 0,
    ensures
        is_empty(source, lo, hi),
{
    assert forall|w: spec_fn(int) -> bool| #[trigger] supplies(source, w) implies idle(
        w,
        at(lo),
        at(hi),
    ) by {
        assert forall|t: int| at(lo) <= t < at(hi) implies !#[trigger] w(t) by {
            assert(!covers(blocks, t));
        }
    }
}

/// A week that repeats an empty one before it is empty.
pub proof fn lemma_empty<S: Chunks>(source: &S, lo: S::Time, hi: S::Time)
    requires
        chunked(source),
        at(lo) < at(hi),
        after_empty(source, lo, true),
        call_ensures(S::is_week, (source, lo, hi), true),
        call_ensures(S::repeats, (source, lo), true),
    ensures
        is_empty(source, lo, hi),
        is_chunk(source, Seq::<Span<S::Time>>::empty(), lo, hi),
{
    let before = choose|before: S::Time|
        #[trigger] call_ensures(S::is_week, (source, before, lo), true) && is_empty(
            source,
            before,
            lo,
        );
    let week = at(lo) - at(before);
    assert(at(hi) - at(lo) == week);
    let none = Seq::<Span<S::Time>>::empty();
    assert forall|w: spec_fn(int) -> bool| #[trigger] supplies(source, w) implies idle(
        w,
        at(lo),
        at(hi),
    ) && is_work(none, w, at(lo), at(hi)) by {
        assert(repeats_every(w, at(before), at(hi), week));
        assert(idle(w, at(before), at(lo)));
        assert forall|t: int| at(lo) <= t < at(hi) implies !#[trigger] w(t) by {
            assert(!w(t - week));
        }
    }
}

/// A week that an empty one after it repeats is empty.
pub proof fn lemma_empty_back<S: Chunks>(source: &S, lo: S::Time, hi: S::Time)
    requires
        chunked(source),
        at(lo) < at(hi),
        before_empty(source, hi, true),
        call_ensures(S::is_week, (source, lo, hi), true),
        call_ensures(S::repeats, (source, hi), true),
    ensures
        is_empty(source, lo, hi),
        is_chunk(source, Seq::<Span<S::Time>>::empty(), lo, hi),
{
    let after = choose|after: S::Time|
        #[trigger] call_ensures(S::is_week, (source, hi, after), true) && is_empty(
            source,
            hi,
            after,
        );
    let week = at(hi) - at(lo);
    assert(at(after) - at(hi) == week);
    let none = Seq::<Span<S::Time>>::empty();
    assert forall|w: spec_fn(int) -> bool| #[trigger] supplies(source, w) implies idle(
        w,
        at(lo),
        at(hi),
    ) && is_work(none, w, at(lo), at(hi)) by {
        assert(repeats_every(w, at(lo), at(after), week));
        assert(idle(w, at(hi), at(after)));
        assert forall|t: int| at(lo) <= t < at(hi) implies !#[trigger] w(t) by {
            assert(!w(t + week));
        }
    }
}

/// A week that repeats the one before it can be reused.
pub proof fn lemma_reuse<S: Chunks>(
    source: &S,
    t: S::Time,
    d: <S::Time as Instant>::Length,
    limit: <S::Time as Instant>::Length,
    lo: S::Time,
    hi: S::Time,
    last_work: S::Time,
    left: <S::Time as Instant>::Length,
    time: <S::Time as Instant>::Length,
    work: S::Time,
    rest: <S::Time as Instant>::Length,
)
    requires
        chunked(source),
        bounded(source, limit),
        at(t) <= at(lo) < at(hi),
        on_way(source, t, d, limit, at(lo), at(last_work), left),
        preceded(source, t, lo, last_work, Some(time)),
        call_ensures(S::is_week, (source, lo, hi), true),
        call_ensures(S::repeats, (source, lo), true),
        size::<S::Time>(time) < size::<S::Time>(left),
        at(work) == at(last_work) + (at(hi) - at(lo)),
        size::<S::Time>(rest) == size::<S::Time>(left) - size::<S::Time>(time),
    ensures
        on_way(source, t, d, limit, at(hi), at(work), rest),
        preceded(source, t, hi, work, Some(time)),
{
    let before = choose|before: S::Time|
        {
            &&& #[trigger] call_ensures(S::is_week, (source, before, lo), true)
            &&& at(t) <= at(before)
            &&& is_time(source, before, lo, time)
            &&& forall|w: spec_fn(int) -> bool| #[trigger]
                supplies(source, w) ==> at(before) < at(last_work)
        };
    assert(at(hi) - at(lo) == at(lo) - at(before));
    assert forall|w: spec_fn(int) -> bool| #[trigger] supplies(source, w) implies walked(
        w,
        at(t),
        size::<S::Time>(d),
        size::<S::Time>(limit),
        at(hi),
        at(work),
        size::<S::Time>(rest),
    ) && working_time(w, at(lo), at(hi)) == size::<S::Time>(time) && at(lo) < at(work) by {
        assert(repeats_every(w, at(before), at(hi), at(lo) - at(before)));
        assert(working_time(w, at(before), at(lo)) == size::<S::Time>(time));
        lemma_week(
            w,
            at(t),
            size::<S::Time>(d),
            size::<S::Time>(limit),
            at(before),
            at(lo),
            at(hi),
            at(last_work),
            size::<S::Time>(left),
            size::<S::Time>(time),
        );
    }
    assert(is_time(source, lo, hi, time));
}

/// Whether `cycle`, if there is one, is where a walk stood, and more than one
/// cycle of `length` repeats from there.
#[verifier::prophetic]
pub open spec fn cycling<S: Chunks>(
    source: &S,
    t: S::Time,
    d: <S::Time as Instant>::Length,
    limit: <S::Time as Instant>::Length,
    length: <S::Time as Instant>::Length,
    cycle: Option<Cycle<S::Time, <S::Time as Instant>::Length>>,
) -> bool {
    match cycle {
        Some(entered) => {
            &&& call_ensures(S::cyclic_after, (source, entered.at), entered.cyclic)
            &&& size::<S::Time>(entered.cyclic) > size::<S::Time>(length)
            &&& on_way(
                source,
                t,
                d,
                limit,
                at(entered.at),
                at(entered.at) - size::<S::Time>(entered.gap),
                entered.left,
            )
        },
        None => true,
    }
}

/// A walk that is a whole cycle past `entered` can skip `n` more.
pub proof fn lemma_skip_ahead<S: Chunks>(
    source: &S,
    t: S::Time,
    d: <S::Time as Instant>::Length,
    limit: <S::Time as Instant>::Length,
    length: <S::Time as Instant>::Length,
    entered: Cycle<S::Time, <S::Time as Instant>::Length>,
    lo: S::Time,
    last_work: S::Time,
    left: <S::Time as Instant>::Length,
    time: int,
    n: int,
    next: S::Time,
    work: S::Time,
    rest: <S::Time as Instant>::Length,
)
    requires
        call_ensures(S::cycle, (), length),
        size::<S::Time>(length) > 0,
        cycling(source, t, d, limit, length, Some(entered)),
        on_way(source, t, d, limit, at(lo), at(last_work), left),
        at(lo) == at(entered.at) + size::<S::Time>(length),
        at(lo) - at(last_work) <= size::<S::Time>(entered.gap),
        time == size::<S::Time>(entered.left) - size::<S::Time>(left),
        time > 0,
        n > 0,
        n * time < size::<S::Time>(left),
        n * size::<S::Time>(length) <= size::<S::Time>(entered.cyclic) - size::<S::Time>(length),
        at(next) == at(lo) + n * size::<S::Time>(length),
        at(work) == at(last_work) + n * size::<S::Time>(length),
        size::<S::Time>(rest) == size::<S::Time>(left) - n * time,
    ensures
        on_way(source, t, d, limit, at(next), at(work), rest),
{
    assert forall|w: spec_fn(int) -> bool| #[trigger] supplies(source, w) implies walked(
        w,
        at(t),
        size::<S::Time>(d),
        size::<S::Time>(limit),
        at(next),
        at(work),
        size::<S::Time>(rest),
    ) by {
        let hi = at(entered.at) + size::<S::Time>(entered.cyclic);
        assert(repeats_every(w, at(entered.at), hi, size::<S::Time>(length)));
        lemma_more_cycles(
            w,
            at(t),
            size::<S::Time>(d),
            size::<S::Time>(limit),
            at(entered.at),
            at(entered.at) - size::<S::Time>(entered.gap),
            size::<S::Time>(entered.left),
            at(lo),
            at(last_work),
            size::<S::Time>(left),
            hi,
            size::<S::Time>(length),
            time,
            n,
        );
    }
}

/// Where the first `i` of `blocks` end, in a chunk that starts at `lo`.
#[verifier::prophetic]
pub open spec fn reached<T: Instant>(blocks: Seq<Span<T>>, i: int, lo: int) -> int {
    if i <= 0 {
        lo
    } else {
        at(blocks[i - 1].end)
    }
}

/// Where the block after the first `i` starts, or the chunk ends at `hi`.
#[verifier::prophetic]
pub open spec fn upcoming<T: Instant>(blocks: Seq<Span<T>>, i: int, hi: int) -> int {
    if i < blocks.len() {
        at(blocks[i].start)
    } else {
        hi
    }
}

/// Whether `blocks` are the working time inside `[lo, hi)`, for any set that
/// `source` supplies.
#[verifier::prophetic]
pub open spec fn is_chunk<S: Chunks>(
    source: &S,
    blocks: Seq<Span<S::Time>>,
    lo: S::Time,
    hi: S::Time,
) -> bool {
    &&& at(lo) < at(hi)
    &&& merged(blocks)
    &&& forall|w: spec_fn(int) -> bool| #[trigger]
        supplies(source, w) ==> is_work(blocks, w, at(lo), at(hi))
}

/// A block of a chunk is working time inside it.
pub proof fn lemma_block<T: Instant>(
    blocks: Seq<Span<T>>,
    w: spec_fn(int) -> bool,
    lo: int,
    hi: int,
    i: int,
)
    requires
        merged(blocks),
        is_work(blocks, w, lo, hi),
        0 <= i < blocks.len(),
    ensures
        lo <= at(blocks[i].start) < at(blocks[i].end) <= hi,
        busy(w, at(blocks[i].start), at(blocks[i].end)),
{
    let block = blocks[i];
    assert(at(block.start) < at(block.end));
    assert(holds(block, at(block.start)));
    assert(covers(blocks, at(block.start)));
    assert(holds(block, at(block.end) - 1));
    assert(covers(blocks, at(block.end) - 1));
    assert forall|x: int| at(block.start) <= x < at(block.end) implies #[trigger] w(x) by {
        assert(holds(blocks[i], x));
        assert(covers(blocks, x));
    }
}

/// There is no working time between the blocks of a chunk.
pub proof fn lemma_between_blocks<T: Instant>(
    blocks: Seq<Span<T>>,
    w: spec_fn(int) -> bool,
    lo: int,
    hi: int,
    i: int,
)
    requires
        merged(blocks),
        is_work(blocks, w, lo, hi),
        lo <= hi,
        0 <= i <= blocks.len(),
    ensures
        lo <= reached(blocks, i, lo) <= upcoming(blocks, i, hi) <= hi,
        idle(w, reached(blocks, i, lo), upcoming(blocks, i, hi)),
{
    if i > 0 {
        lemma_block(blocks, w, lo, hi, i - 1);
    }
    if i < blocks.len() {
        lemma_block(blocks, w, lo, hi, i);
    }
    let from = reached(blocks, i, lo);
    let to = upcoming(blocks, i, hi);
    assert forall|k: int| 0 <= k < i implies at((#[trigger] blocks[k]).end) <= from by {
        if k < i - 1 {
            assert(at(blocks[k].end) < at(blocks[i - 1].start));
            assert(at(blocks[i - 1].start) < at(blocks[i - 1].end));
        }
    }
    if 0 < i < blocks.len() {
        assert(at(blocks[i - 1].end) < at(blocks[i].start));
    }
    lemma_uncovered(blocks, i, from, to);
    assert forall|x: int| from <= x < to implies !#[trigger] w(x) by {
        assert(!covers(blocks, x));
    }
}

/// How a walk stands after the first `i` blocks of the chunk that starts at
/// `lo`, which hold the working time `time`.
#[verifier::prophetic]
pub open spec fn passed<S: Chunks>(
    source: &S,
    t: S::Time,
    d: <S::Time as Instant>::Length,
    limit: <S::Time as Instant>::Length,
    lo: S::Time,
    blocks: Seq<Span<S::Time>>,
    i: int,
    last_work: S::Time,
    left: <S::Time as Instant>::Length,
    time: <S::Time as Instant>::Length,
) -> bool {
    &&& on_way(source, t, d, limit, reached(blocks, i, at(lo)), at(last_work), left)
    &&& forall|w: spec_fn(int) -> bool| #[trigger] supplies(source, w)
        ==> working_time(w, at(lo), reached(blocks, i, at(lo))) == size::<S::Time>(time)
    &&& if i > 0 {
        at(last_work) == at(blocks[i - 1].end) && size::<S::Time>(time) > 0
    } else {
        size::<S::Time>(time) == 0
    }
}

/// The walk gives up at the block after the first `i`, or at the chunk's end.
pub proof fn lemma_too_far<S: Chunks>(
    source: &S,
    t: S::Time,
    d: <S::Time as Instant>::Length,
    limit: <S::Time as Instant>::Length,
    last: S::Time,
    lo: S::Time,
    hi: S::Time,
    blocks: Seq<Span<S::Time>>,
    i: int,
    last_work: S::Time,
    left: <S::Time as Instant>::Length,
    time: <S::Time as Instant>::Length,
)
    requires
        is_chunk(source, blocks, lo, hi),
        at(hi) <= at(last),
        0 <= i <= blocks.len(),
        passed(source, t, d, limit, lo, blocks, i, last_work, left, time),
        upcoming(blocks, i, at(hi)) - at(last_work) > size::<S::Time>(limit),
    ensures
        is_forward(source, t, d, limit, last, Err(Stop::NoWorkingTime)),
{
    assert forall|w: spec_fn(int) -> bool| #[trigger] supplies(source, w) implies answers::<
        S::Time,
    >(
        w,
        at(t),
        size::<S::Time>(d),
        size::<S::Time>(limit),
        at(last),
        Err(Stop::NoWorkingTime),
    ) by {
        lemma_between_blocks(blocks, w, at(lo), at(hi), i);
        lemma_gives_up(
            w,
            at(t),
            size::<S::Time>(d),
            size::<S::Time>(limit),
            reached(blocks, i, at(lo)),
            at(last_work),
            size::<S::Time>(left),
            upcoming(blocks, i, at(hi)),
            at(last),
        );
    }
}

/// The walk ends in the block after the first `i`.
pub proof fn lemma_arrive<S: Chunks>(
    source: &S,
    t: S::Time,
    d: <S::Time as Instant>::Length,
    limit: <S::Time as Instant>::Length,
    last: S::Time,
    lo: S::Time,
    hi: S::Time,
    blocks: Seq<Span<S::Time>>,
    i: int,
    last_work: S::Time,
    left: <S::Time as Instant>::Length,
    time: <S::Time as Instant>::Length,
    x: S::Time,
)
    requires
        is_chunk(source, blocks, lo, hi),
        at(hi) <= at(last),
        0 <= i < blocks.len(),
        passed(source, t, d, limit, lo, blocks, i, last_work, left, time),
        at(blocks[i].start) - at(last_work) <= size::<S::Time>(limit),
        size::<S::Time>(left) <= at(blocks[i].end) - at(blocks[i].start),
        at(x) == at(blocks[i].start) + size::<S::Time>(left),
    ensures
        is_forward(source, t, d, limit, last, Ok(x)),
{
    let start = at(blocks[i].start);
    let end = at(blocks[i].end);
    assert forall|w: spec_fn(int) -> bool| #[trigger] supplies(source, w) implies answers::<
        S::Time,
    >(w, at(t), size::<S::Time>(d), size::<S::Time>(limit), at(last), Ok(x)) by {
        let (d, limit, left) = (
            size::<S::Time>(d),
            size::<S::Time>(limit),
            size::<S::Time>(left),
        );
        let from = reached(blocks, i, at(lo));
        lemma_between_blocks(blocks, w, at(lo), at(hi), i);
        lemma_block(blocks, w, at(lo), at(hi), i);
        lemma_wait(w, at(t), d, limit, from, at(last_work), left, start);
        lemma_done(w, at(t), d, limit, start, at(last_work), left, end, at(last));
    }
}

/// The walk passes the block after the first `i`.
pub proof fn lemma_pass<S: Chunks>(
    source: &S,
    t: S::Time,
    d: <S::Time as Instant>::Length,
    limit: <S::Time as Instant>::Length,
    lo: S::Time,
    hi: S::Time,
    blocks: Seq<Span<S::Time>>,
    i: int,
    last_work: S::Time,
    left: <S::Time as Instant>::Length,
    time: <S::Time as Instant>::Length,
    rest: <S::Time as Instant>::Length,
    sum: <S::Time as Instant>::Length,
)
    requires
        is_chunk(source, blocks, lo, hi),
        0 <= i < blocks.len(),
        passed(source, t, d, limit, lo, blocks, i, last_work, left, time),
        at(blocks[i].start) - at(last_work) <= size::<S::Time>(limit),
        size::<S::Time>(left) > at(blocks[i].end) - at(blocks[i].start),
        size::<S::Time>(rest) == size::<S::Time>(left) - (at(blocks[i].end) - at(blocks[i].start)),
        size::<S::Time>(sum) == size::<S::Time>(time) + (at(blocks[i].end) - at(blocks[i].start)),
    ensures
        passed(source, t, d, limit, lo, blocks, i + 1, blocks[i].end, rest, sum),
{
    let start = at(blocks[i].start);
    let end = at(blocks[i].end);
    assert(start < end);
    assert forall|w: spec_fn(int) -> bool| #[trigger] supplies(source, w) implies walked(
        w,
        at(t),
        size::<S::Time>(d),
        size::<S::Time>(limit),
        end,
        end,
        size::<S::Time>(rest),
    ) && working_time(w, at(lo), end) == size::<S::Time>(sum) by {
        let (d, limit, left) = (
            size::<S::Time>(d),
            size::<S::Time>(limit),
            size::<S::Time>(left),
        );
        let from = reached(blocks, i, at(lo));
        lemma_between_blocks(blocks, w, at(lo), at(hi), i);
        lemma_block(blocks, w, at(lo), at(hi), i);
        lemma_wait(w, at(t), d, limit, from, at(last_work), left, start);
        lemma_work(w, at(t), d, limit, start, at(last_work), left, end);
        assert forall|x: int| from <= x < start implies #[trigger] w(x) == false by {}
        lemma_uniform(w, from, start, false);
        assert forall|x: int| start <= x < end implies #[trigger] w(x) == true by {}
        lemma_uniform(w, start, end, true);
        lemma_split(w, at(lo), from, start);
        lemma_split(w, at(lo), start, end);
    }
    assert(reached(blocks, i + 1, at(lo)) == end);
}

/// The walk leaves a chunk after its last block, and can remember it if it is a
/// week with working time.
pub proof fn lemma_leave<S: Chunks>(
    source: &S,
    t: S::Time,
    d: <S::Time as Instant>::Length,
    limit: <S::Time as Instant>::Length,
    lo: S::Time,
    hi: S::Time,
    blocks: Seq<Span<S::Time>>,
    last_work: S::Time,
    left: <S::Time as Instant>::Length,
    time: <S::Time as Instant>::Length,
)
    requires
        is_chunk(source, blocks, lo, hi),
        at(t) <= at(lo),
        passed(source, t, d, limit, lo, blocks, blocks.len() as int, last_work, left, time),
        at(hi) - at(last_work) <= size::<S::Time>(limit),
    ensures
        on_way(source, t, d, limit, at(hi), at(last_work), left),
        call_ensures(S::is_week, (source, lo, hi), true) && size::<S::Time>(time) > 0
            ==> preceded(source, t, hi, last_work, Some(time)),
{
    let n = blocks.len() as int;
    let from = reached(blocks, n, at(lo));
    assert forall|w: spec_fn(int) -> bool| #[trigger] supplies(source, w) implies walked(
        w,
        at(t),
        size::<S::Time>(d),
        size::<S::Time>(limit),
        at(hi),
        at(last_work),
        size::<S::Time>(left),
    ) && working_time(w, at(lo), at(hi)) == size::<S::Time>(time) && (size::<S::Time>(time) > 0
        ==> at(lo) < at(last_work)) by {
        lemma_between_blocks(blocks, w, at(lo), at(hi), n);
        lemma_wait(
            w,
            at(t),
            size::<S::Time>(d),
            size::<S::Time>(limit),
            from,
            at(last_work),
            size::<S::Time>(left),
            at(hi),
        );
        assert forall|x: int| from <= x < at(hi) implies #[trigger] w(x) == false by {}
        lemma_uniform(w, from, at(hi), false);
        lemma_split(w, at(lo), from, at(hi));
        if n > 0 {
            lemma_block(blocks, w, at(lo), at(hi), n - 1);
        }
    }
    assert(is_time(source, lo, hi, time));
}

/// Whether a search back for `d` of working time from `t` gives up: some
/// stretch longer than `limit` has no working time, and less than `d` lies
/// between it and `t`. It starts no earlier than `first`, the first supported
/// instant.
pub open spec fn gives_up_back(
    w: spec_fn(int) -> bool,
    t: int,
    d: int,
    limit: int,
    first: int,
) -> bool {
    exists|s: int, e: int|
        first <= s && e <= t && e - s > limit && #[trigger] idle(w, s, e) && working_time(w, e, t)
            < d
}

/// Whether `x` is the latest instant with working time `d` until `t`.
pub open spec fn latest(w: spec_fn(int) -> bool, t: int, d: int, x: int) -> bool {
    &&& x <= t
    &&& working_time(w, x, t) == d
    &&& forall|y: int| x < y <= t ==> #[trigger] working_time(w, y, t) < d
}

/// Whether `out` is what DESIGN.md says `sub` returns for `d > 0`.
#[verifier::prophetic]
pub open spec fn answers_back<T: Instant>(
    w: spec_fn(int) -> bool,
    t: int,
    d: int,
    limit: int,
    first: int,
    out: Result<T, Stop>,
) -> bool {
    match out {
        Ok(x) => {
            &&& !gives_up_back(w, t, d, limit, first)
            &&& latest(w, t, d, at(x))
            &&& first <= at(x)
        },
        Err(Stop::NoWorkingTime) => gives_up_back(w, t, d, limit, first),
        Err(Stop::OutOfRange) => {
            &&& !gives_up_back(w, t, d, limit, first)
            &&& working_time(w, first, t) < d
        },
    }
}

/// Whether `out` is right for any set of instants that `source` supplies.
#[verifier::prophetic]
pub open spec fn is_backward<S: Chunks>(
    source: &S,
    t: S::Time,
    d: <S::Time as Instant>::Length,
    limit: <S::Time as Instant>::Length,
    first: S::Time,
    out: Result<S::Time, Stop>,
) -> bool {
    forall|w: spec_fn(int) -> bool| #[trigger] supplies(source, w)
        ==> answers_back(w, at(t), size::<S::Time>(d), size::<S::Time>(limit), at(first), out)
}

/// Exactly one answer is right.
pub proof fn lemma_one_answer_back<T: Instant>(
    w: spec_fn(int) -> bool,
    t: int,
    d: int,
    limit: int,
    first: int,
    a: Result<T, Stop>,
    b: Result<T, Stop>,
)
    requires
        answers_back(w, t, d, limit, first, a),
        answers_back(w, t, d, limit, first, b),
    ensures
        match (a, b) {
            (Ok(x), Ok(y)) => at(x) == at(y),
            (Err(Stop::NoWorkingTime), Err(Stop::NoWorkingTime)) => true,
            (Err(Stop::OutOfRange), Err(Stop::OutOfRange)) => true,
            _ => false,
        },
{
    if let Ok(x) = a {
        lemma_split(w, first, at(x), t);
        lemma_not_negative(w, first, at(x));
    }
    if let Ok(y) = b {
        lemma_split(w, first, at(y), t);
        lemma_not_negative(w, first, at(y));
    }
}

/// `w` with time running the other way: what `w` holds in `[lo, hi)`, this
/// holds in `[-hi, -lo)`.
///
/// A walk back from `t` is a walk forward from `-t` over this set, so the
/// lemmas about `walked` serve both.
pub open spec fn flipped(w: spec_fn(int) -> bool) -> (spec_fn(int) -> bool) {
    |x: int| w(-x - 1)
}

/// A range holds as much working time with time running the other way.
pub proof fn lemma_flipped_time(w: spec_fn(int) -> bool, lo: int, hi: int)
    ensures
        working_time(flipped(w), -hi, -lo) == working_time(w, lo, hi),
    decreases hi - lo,
{
    if lo < hi {
        lemma_flipped_time(w, lo + 1, hi);
        assert(-(lo + 1) == -lo - 1);
        assert(-(-lo - 1) - 1 == lo);
        assert(flipped(w)(-lo - 1) == w(lo));
        assert forall|t: int| lo <= t < lo + 1 implies #[trigger] w(t) == w(lo) by {
            assert(t == lo);
        }
        lemma_uniform(w, lo, lo + 1, w(lo));
        lemma_split(w, lo, lo + 1, hi);
    }
}

/// A stretch without working time is one with time running the other way.
pub proof fn lemma_flipped_idle(w: spec_fn(int) -> bool, lo: int, hi: int)
    ensures
        idle(flipped(w), -hi, -lo) == idle(w, lo, hi),
{
    let back = flipped(w);
    if idle(w, lo, hi) {
        assert forall|x: int| -hi <= x < -lo implies !#[trigger] back(x) by {
            assert(!w(-x - 1));
        }
    }
    if idle(back, -hi, -lo) {
        assert forall|x: int| lo <= x < hi implies !#[trigger] w(x) by {
            assert(!back(-x - 1));
            assert(-(-x - 1) - 1 == x);
        }
    }
}

/// A stretch of working time is one with time running the other way.
pub proof fn lemma_flipped_busy(w: spec_fn(int) -> bool, lo: int, hi: int)
    requires
        busy(w, lo, hi),
    ensures
        busy(flipped(w), -hi, -lo),
{
    let back = flipped(w);
    assert forall|x: int| -hi <= x < -lo implies #[trigger] back(x) by {
        assert(w(-x - 1));
    }
}

/// What repeats does so with time running the other way.
pub proof fn lemma_flipped_repeats(w: spec_fn(int) -> bool, lo: int, hi: int, cycle: int)
    requires
        repeats_every(w, lo, hi, cycle),
    ensures
        repeats_every(flipped(w), -hi, -lo, cycle),
{
    let back = flipped(w);
    assert forall|t: int, later: int|
        -hi <= t && later == t + cycle && later < -lo implies (#[trigger] back(t)) == (
    #[trigger] back(later)) by {
        let from = -later - 1;
        let to = -t - 1;
        assert(to == from + cycle);
        assert(w(from) == w(to));
    }
}

/// A search back gives up where a search forward does with time running the
/// other way.
pub proof fn lemma_flipped_gives_up(
    w: spec_fn(int) -> bool,
    t: int,
    d: int,
    limit: int,
    first: int,
)
    ensures
        gives_up(flipped(w), -t, d, limit, -first) == gives_up_back(w, t, d, limit, first),
{
    let back = flipped(w);
    if gives_up_back(w, t, d, limit, first) {
        let (s, e) = choose|s: int, e: int|
            first <= s && e <= t && e - s > limit && #[trigger] idle(w, s, e) && working_time(
                w,
                e,
                t,
            ) < d;
        lemma_flipped_idle(w, s, e);
        lemma_flipped_time(w, e, t);
        assert(idle(back, -e, -s));
    }
    if gives_up(back, -t, d, limit, -first) {
        let (s, e) = choose|s: int, e: int|
            -t <= s && e <= -first && e - s > limit && #[trigger] idle(back, s, e) && working_time(
                back,
                -t,
                s,
            ) < d;
        lemma_flipped_idle(w, -e, -s);
        lemma_flipped_time(w, -s, t);
        assert(-(-s) == s && -(-e) == e);
        assert(idle(w, -e, -s));
    }
}

/// The latest instant is the earliest with time running the other way.
pub proof fn lemma_flipped_earliest(w: spec_fn(int) -> bool, t: int, d: int, x: int)
    requires
        earliest(flipped(w), -t, d, -x),
    ensures
        latest(w, t, d, x),
{
    lemma_flipped_time(w, x, t);
    assert forall|y: int| x < y <= t implies #[trigger] working_time(w, y, t) < d by {
        lemma_flipped_time(w, y, t);
        assert(working_time(flipped(w), -t, -y) < d);
    }
}

/// How a walk back stands at `hi`, for any set that `source` supplies.
#[verifier::prophetic]
pub open spec fn on_way_back<S: Chunks>(
    source: &S,
    t: S::Time,
    d: <S::Time as Instant>::Length,
    limit: <S::Time as Instant>::Length,
    hi: int,
    last_work: int,
    left: <S::Time as Instant>::Length,
) -> bool {
    forall|w: spec_fn(int) -> bool| #[trigger] supplies(source, w) ==> walked(
        flipped(w),
        -at(t),
        size::<S::Time>(d),
        size::<S::Time>(limit),
        -hi,
        -last_work,
        size::<S::Time>(left),
    )
}

/// A walk back starts with nothing found.
pub proof fn lemma_begin_back<S: Chunks>(
    source: &S,
    t: S::Time,
    d: <S::Time as Instant>::Length,
    limit: <S::Time as Instant>::Length,
)
    requires
        size::<S::Time>(d) > 0,
        size::<S::Time>(limit) >= 0,
    ensures
        on_way_back(source, t, d, limit, at(t), at(t), d),
{
}

/// A walk back that reaches the first supported instant fails.
pub proof fn lemma_run_out_back<S: Chunks>(
    source: &S,
    t: S::Time,
    d: <S::Time as Instant>::Length,
    limit: <S::Time as Instant>::Length,
    first: S::Time,
    last_work: S::Time,
    left: <S::Time as Instant>::Length,
)
    requires
        on_way_back(source, t, d, limit, at(first), at(last_work), left),
    ensures
        is_backward(source, t, d, limit, first, Err(Stop::OutOfRange)),
{
    assert forall|w: spec_fn(int) -> bool| #[trigger] supplies(source, w) implies answers_back::<
        S::Time,
    >(
        w,
        at(t),
        size::<S::Time>(d),
        size::<S::Time>(limit),
        at(first),
        Err(Stop::OutOfRange),
    ) by {
        let (d, limit) = (size::<S::Time>(d), size::<S::Time>(limit));
        lemma_found_so_far(
            flipped(w),
            -at(t),
            d,
            limit,
            -at(first),
            -at(last_work),
            size::<S::Time>(left),
        );
        assert(!gives_up(flipped(w), -at(t), d, limit, -at(first)));
        lemma_flipped_gives_up(w, at(t), d, limit, at(first));
        lemma_flipped_time(w, at(first), at(t));
    }
}

/// Whether `next`, if there is one, is the working time of the week after `hi`,
/// in which `last_work` lies.
#[verifier::prophetic]
pub open spec fn followed<S: Chunks>(
    source: &S,
    t: S::Time,
    hi: S::Time,
    last_work: S::Time,
    next: Option<<S::Time as Instant>::Length>,
) -> bool {
    match next {
        Some(time) => exists|after: S::Time|
            {
                &&& #[trigger] call_ensures(S::is_week, (source, hi, after), true)
                &&& at(after) <= at(t)
                &&& is_time(source, hi, after, time)
                &&& forall|w: spec_fn(int) -> bool| #[trigger]
                    supplies(source, w) ==> at(last_work) < at(after)
            },
        None => true,
    }
}

/// A week that the one after it repeats can be reused.
pub proof fn lemma_reuse_back<S: Chunks>(
    source: &S,
    t: S::Time,
    d: <S::Time as Instant>::Length,
    limit: <S::Time as Instant>::Length,
    lo: S::Time,
    hi: S::Time,
    last_work: S::Time,
    left: <S::Time as Instant>::Length,
    time: <S::Time as Instant>::Length,
    work: S::Time,
    rest: <S::Time as Instant>::Length,
)
    requires
        chunked(source),
        bounded(source, limit),
        at(lo) < at(hi) <= at(t),
        on_way_back(source, t, d, limit, at(hi), at(last_work), left),
        followed(source, t, hi, last_work, Some(time)),
        call_ensures(S::is_week, (source, lo, hi), true),
        call_ensures(S::repeats, (source, hi), true),
        size::<S::Time>(time) < size::<S::Time>(left),
        at(work) == at(last_work) - (at(hi) - at(lo)),
        size::<S::Time>(rest) == size::<S::Time>(left) - size::<S::Time>(time),
    ensures
        on_way_back(source, t, d, limit, at(lo), at(work), rest),
        followed(source, t, lo, work, Some(time)),
{
    let after = choose|after: S::Time|
        {
            &&& #[trigger] call_ensures(S::is_week, (source, hi, after), true)
            &&& at(after) <= at(t)
            &&& is_time(source, hi, after, time)
            &&& forall|w: spec_fn(int) -> bool| #[trigger]
                supplies(source, w) ==> at(last_work) < at(after)
        };
    let week = at(hi) - at(lo);
    assert(at(after) - at(hi) == week);
    assert forall|w: spec_fn(int) -> bool| #[trigger] supplies(source, w) implies walked(
        flipped(w),
        -at(t),
        size::<S::Time>(d),
        size::<S::Time>(limit),
        -at(lo),
        -at(work),
        size::<S::Time>(rest),
    ) && working_time(w, at(lo), at(hi)) == size::<S::Time>(time) && at(work) < at(hi) by {
        assert(repeats_every(w, at(lo), at(after), week));
        assert(working_time(w, at(hi), at(after)) == size::<S::Time>(time));
        lemma_flipped_repeats(w, at(lo), at(after), week);
        lemma_flipped_time(w, at(hi), at(after));
        assert(-at(hi) - -at(after) == week);
        lemma_week(
            flipped(w),
            -at(t),
            size::<S::Time>(d),
            size::<S::Time>(limit),
            -at(after),
            -at(hi),
            -at(lo),
            -at(last_work),
            size::<S::Time>(left),
            size::<S::Time>(time),
        );
        assert(-at(last_work) + (-at(lo) - -at(hi)) == -at(work));
        lemma_flipped_time(w, at(lo), at(hi));
    }
    assert(is_time(source, lo, hi, time));
}

/// Whether `cycle`, if there is one, is where a walk back stood, and more than
/// one cycle of `length` repeats before there.
#[verifier::prophetic]
pub open spec fn cycling_back<S: Chunks>(
    source: &S,
    t: S::Time,
    d: <S::Time as Instant>::Length,
    limit: <S::Time as Instant>::Length,
    length: <S::Time as Instant>::Length,
    cycle: Option<Cycle<S::Time, <S::Time as Instant>::Length>>,
) -> bool {
    match cycle {
        Some(entered) => {
            &&& call_ensures(S::cyclic_before, (source, entered.at), entered.cyclic)
            &&& size::<S::Time>(entered.cyclic) > size::<S::Time>(length)
            &&& on_way_back(
                source,
                t,
                d,
                limit,
                at(entered.at),
                at(entered.at) + size::<S::Time>(entered.gap),
                entered.left,
            )
        },
        None => true,
    }
}

/// A walk back that is a whole cycle past `entered` can skip `n` more.
pub proof fn lemma_skip_back<S: Chunks>(
    source: &S,
    t: S::Time,
    d: <S::Time as Instant>::Length,
    limit: <S::Time as Instant>::Length,
    length: <S::Time as Instant>::Length,
    entered: Cycle<S::Time, <S::Time as Instant>::Length>,
    hi: S::Time,
    last_work: S::Time,
    left: <S::Time as Instant>::Length,
    time: int,
    n: int,
    next: S::Time,
    work: S::Time,
    rest: <S::Time as Instant>::Length,
)
    requires
        call_ensures(S::cycle, (), length),
        size::<S::Time>(length) > 0,
        cycling_back(source, t, d, limit, length, Some(entered)),
        on_way_back(source, t, d, limit, at(hi), at(last_work), left),
        at(hi) == at(entered.at) - size::<S::Time>(length),
        at(last_work) - at(hi) <= size::<S::Time>(entered.gap),
        time == size::<S::Time>(entered.left) - size::<S::Time>(left),
        time > 0,
        n > 0,
        n * time < size::<S::Time>(left),
        n * size::<S::Time>(length) <= size::<S::Time>(entered.cyclic) - size::<S::Time>(length),
        at(next) == at(hi) - n * size::<S::Time>(length),
        at(work) == at(last_work) - n * size::<S::Time>(length),
        size::<S::Time>(rest) == size::<S::Time>(left) - n * time,
    ensures
        on_way_back(source, t, d, limit, at(next), at(work), rest),
{
    assert forall|w: spec_fn(int) -> bool| #[trigger] supplies(source, w) implies walked(
        flipped(w),
        -at(t),
        size::<S::Time>(d),
        size::<S::Time>(limit),
        -at(next),
        -at(work),
        size::<S::Time>(rest),
    ) by {
        let cycle = size::<S::Time>(length);
        let lo = at(entered.at) - size::<S::Time>(entered.cyclic);
        assert(repeats_every(w, lo, at(entered.at), cycle));
        lemma_flipped_repeats(w, lo, at(entered.at), cycle);
        lemma_more_cycles(
            flipped(w),
            -at(t),
            size::<S::Time>(d),
            size::<S::Time>(limit),
            -at(entered.at),
            -(at(entered.at) + size::<S::Time>(entered.gap)),
            size::<S::Time>(entered.left),
            -at(hi),
            -at(last_work),
            size::<S::Time>(left),
            -lo,
            cycle,
            time,
            n,
        );
        assert(-at(hi) + n * cycle == -at(next));
        assert(-at(last_work) + n * cycle == -at(work));
    }
}

/// How a walk back stands when the first `i` blocks of the chunk that ends at
/// `hi` are still ahead of it. The others hold the working time `time`.
#[verifier::prophetic]
pub open spec fn passed_back<S: Chunks>(
    source: &S,
    t: S::Time,
    d: <S::Time as Instant>::Length,
    limit: <S::Time as Instant>::Length,
    hi: S::Time,
    blocks: Seq<Span<S::Time>>,
    i: int,
    last_work: S::Time,
    left: <S::Time as Instant>::Length,
    time: <S::Time as Instant>::Length,
) -> bool {
    &&& on_way_back(source, t, d, limit, upcoming(blocks, i, at(hi)), at(last_work), left)
    &&& forall|w: spec_fn(int) -> bool| #[trigger] supplies(source, w)
        ==> working_time(w, upcoming(blocks, i, at(hi)), at(hi)) == size::<S::Time>(time)
    &&& if i < blocks.len() {
        at(last_work) == at(blocks[i].start) && size::<S::Time>(time) > 0
    } else {
        size::<S::Time>(time) == 0
    }
}

/// A walk back crosses the stretch before the blocks it has passed.
pub proof fn lemma_wait_back<S: Chunks>(
    source: &S,
    w: spec_fn(int) -> bool,
    t: int,
    d: int,
    limit: int,
    lo: S::Time,
    hi: S::Time,
    blocks: Seq<Span<S::Time>>,
    i: int,
    last_work: int,
    left: int,
)
    requires
        is_chunk(source, blocks, lo, hi),
        supplies(source, w),
        0 <= i <= blocks.len(),
        walked(flipped(w), -t, d, limit, -upcoming(blocks, i, at(hi)), -last_work, left),
        last_work - reached(blocks, i, at(lo)) <= limit,
    ensures
        walked(flipped(w), -t, d, limit, -reached(blocks, i, at(lo)), -last_work, left),
{
    let from = upcoming(blocks, i, at(hi));
    let to = reached(blocks, i, at(lo));
    lemma_between_blocks(blocks, w, at(lo), at(hi), i);
    lemma_flipped_idle(w, to, from);
    lemma_wait(flipped(w), -t, d, limit, -from, -last_work, left, -to);
}

/// The walk back gives up at the last of the first `i` blocks, or at the
/// chunk's start.
pub proof fn lemma_too_far_back<S: Chunks>(
    source: &S,
    t: S::Time,
    d: <S::Time as Instant>::Length,
    limit: <S::Time as Instant>::Length,
    first: S::Time,
    lo: S::Time,
    hi: S::Time,
    blocks: Seq<Span<S::Time>>,
    i: int,
    last_work: S::Time,
    left: <S::Time as Instant>::Length,
    time: <S::Time as Instant>::Length,
)
    requires
        is_chunk(source, blocks, lo, hi),
        at(first) <= at(lo),
        0 <= i <= blocks.len(),
        passed_back(source, t, d, limit, hi, blocks, i, last_work, left, time),
        at(last_work) - reached(blocks, i, at(lo)) > size::<S::Time>(limit),
    ensures
        is_backward(source, t, d, limit, first, Err(Stop::NoWorkingTime)),
{
    assert forall|w: spec_fn(int) -> bool| #[trigger] supplies(source, w) implies answers_back::<
        S::Time,
    >(
        w,
        at(t),
        size::<S::Time>(d),
        size::<S::Time>(limit),
        at(first),
        Err(Stop::NoWorkingTime),
    ) by {
        let (d, limit) = (size::<S::Time>(d), size::<S::Time>(limit));
        let from = upcoming(blocks, i, at(hi));
        let to = reached(blocks, i, at(lo));
        lemma_between_blocks(blocks, w, at(lo), at(hi), i);
        lemma_flipped_idle(w, to, from);
        lemma_gives_up(
            flipped(w),
            -at(t),
            d,
            limit,
            -from,
            -at(last_work),
            size::<S::Time>(left),
            -to,
            -at(first),
        );
        lemma_flipped_gives_up(w, at(t), d, limit, at(first));
    }
}

/// The walk back ends in the last of the first `i` blocks.
pub proof fn lemma_arrive_back<S: Chunks>(
    source: &S,
    t: S::Time,
    d: <S::Time as Instant>::Length,
    limit: <S::Time as Instant>::Length,
    first: S::Time,
    lo: S::Time,
    hi: S::Time,
    blocks: Seq<Span<S::Time>>,
    i: int,
    last_work: S::Time,
    left: <S::Time as Instant>::Length,
    time: <S::Time as Instant>::Length,
    x: S::Time,
)
    requires
        is_chunk(source, blocks, lo, hi),
        at(first) <= at(lo),
        0 < i <= blocks.len(),
        passed_back(source, t, d, limit, hi, blocks, i, last_work, left, time),
        at(last_work) - at(blocks[i - 1].end) <= size::<S::Time>(limit),
        size::<S::Time>(left) <= at(blocks[i - 1].end) - at(blocks[i - 1].start),
        at(x) == at(blocks[i - 1].end) - size::<S::Time>(left),
    ensures
        is_backward(source, t, d, limit, first, Ok(x)),
{
    let start = at(blocks[i - 1].start);
    let end = at(blocks[i - 1].end);
    assert forall|w: spec_fn(int) -> bool| #[trigger] supplies(source, w) implies answers_back::<
        S::Time,
    >(w, at(t), size::<S::Time>(d), size::<S::Time>(limit), at(first), Ok(x)) by {
        let (d, limit, left) = (
            size::<S::Time>(d),
            size::<S::Time>(limit),
            size::<S::Time>(left),
        );
        lemma_wait_back(source, w, at(t), d, limit, lo, hi, blocks, i, at(last_work), left);
        lemma_block(blocks, w, at(lo), at(hi), i - 1);
        lemma_flipped_busy(w, start, end);
        lemma_done(flipped(w), -at(t), d, limit, -end, -at(last_work), left, -start, -at(first));
        assert(-end + left == -at(x));
        lemma_flipped_earliest(w, at(t), d, at(x));
        lemma_flipped_gives_up(w, at(t), d, limit, at(first));
    }
}

/// The walk back passes the last of the first `i` blocks.
pub proof fn lemma_pass_back<S: Chunks>(
    source: &S,
    t: S::Time,
    d: <S::Time as Instant>::Length,
    limit: <S::Time as Instant>::Length,
    lo: S::Time,
    hi: S::Time,
    blocks: Seq<Span<S::Time>>,
    i: int,
    last_work: S::Time,
    left: <S::Time as Instant>::Length,
    time: <S::Time as Instant>::Length,
    rest: <S::Time as Instant>::Length,
    sum: <S::Time as Instant>::Length,
)
    requires
        is_chunk(source, blocks, lo, hi),
        0 < i <= blocks.len(),
        passed_back(source, t, d, limit, hi, blocks, i, last_work, left, time),
        at(last_work) - at(blocks[i - 1].end) <= size::<S::Time>(limit),
        size::<S::Time>(left) > at(blocks[i - 1].end) - at(blocks[i - 1].start),
        size::<S::Time>(rest) == size::<S::Time>(left) - (at(blocks[i - 1].end) - at(
            blocks[i - 1].start,
        )),
        size::<S::Time>(sum) == size::<S::Time>(time) + (at(blocks[i - 1].end) - at(
            blocks[i - 1].start,
        )),
    ensures
        passed_back(source, t, d, limit, hi, blocks, i - 1, blocks[i - 1].start, rest, sum),
{
    let start = at(blocks[i - 1].start);
    let end = at(blocks[i - 1].end);
    assert(start < end);
    assert forall|w: spec_fn(int) -> bool| #[trigger] supplies(source, w) implies walked(
        flipped(w),
        -at(t),
        size::<S::Time>(d),
        size::<S::Time>(limit),
        -start,
        -start,
        size::<S::Time>(rest),
    ) && working_time(w, start, at(hi)) == size::<S::Time>(sum) by {
        let (d, limit, left) = (
            size::<S::Time>(d),
            size::<S::Time>(limit),
            size::<S::Time>(left),
        );
        let from = upcoming(blocks, i, at(hi));
        lemma_wait_back(source, w, at(t), d, limit, lo, hi, blocks, i, at(last_work), left);
        lemma_block(blocks, w, at(lo), at(hi), i - 1);
        lemma_flipped_busy(w, start, end);
        lemma_work(flipped(w), -at(t), d, limit, -end, -at(last_work), left, -start);
        lemma_between_blocks(blocks, w, at(lo), at(hi), i);
        assert forall|x: int| end <= x < from implies #[trigger] w(x) == false by {}
        lemma_uniform(w, end, from, false);
        assert forall|x: int| start <= x < end implies #[trigger] w(x) == true by {}
        lemma_uniform(w, start, end, true);
        lemma_split(w, end, from, at(hi));
        lemma_split(w, start, end, at(hi));
    }
    assert(upcoming(blocks, i - 1, at(hi)) == start);
}

/// The walk back leaves a chunk before its first block, and can remember it if
/// it is a week with working time.
pub proof fn lemma_leave_back<S: Chunks>(
    source: &S,
    t: S::Time,
    d: <S::Time as Instant>::Length,
    limit: <S::Time as Instant>::Length,
    lo: S::Time,
    hi: S::Time,
    blocks: Seq<Span<S::Time>>,
    last_work: S::Time,
    left: <S::Time as Instant>::Length,
    time: <S::Time as Instant>::Length,
)
    requires
        is_chunk(source, blocks, lo, hi),
        at(hi) <= at(t),
        passed_back(source, t, d, limit, hi, blocks, 0, last_work, left, time),
        at(last_work) - at(lo) <= size::<S::Time>(limit),
    ensures
        on_way_back(source, t, d, limit, at(lo), at(last_work), left),
        call_ensures(S::is_week, (source, lo, hi), true) && size::<S::Time>(time) > 0
            ==> followed(source, t, lo, last_work, Some(time)),
{
    let from = upcoming(blocks, 0, at(hi));
    assert forall|w: spec_fn(int) -> bool| #[trigger] supplies(source, w) implies walked(
        flipped(w),
        -at(t),
        size::<S::Time>(d),
        size::<S::Time>(limit),
        -at(lo),
        -at(last_work),
        size::<S::Time>(left),
    ) && working_time(w, at(lo), at(hi)) == size::<S::Time>(time) && (size::<S::Time>(time) > 0
        ==> at(last_work) < at(hi)) by {
        lemma_wait_back(
            source,
            w,
            at(t),
            size::<S::Time>(d),
            size::<S::Time>(limit),
            lo,
            hi,
            blocks,
            0,
            at(last_work),
            size::<S::Time>(left),
        );
        lemma_between_blocks(blocks, w, at(lo), at(hi), 0);
        assert forall|x: int| at(lo) <= x < from implies #[trigger] w(x) == false by {}
        lemma_uniform(w, at(lo), from, false);
        lemma_split(w, at(lo), from, at(hi));
        if blocks.len() > 0 {
            lemma_block(blocks, w, at(lo), at(hi), 0);
        }
    }
    assert(is_time(source, lo, hi, time));
}

} // verus!
