// SPDX-FileCopyrightText: 2026 Karthik P
// SPDX-License-Identifier: MIT

//! What the block arithmetic and working time mean, and the lemmas the proofs
//! use.

#[cfg(verus_only)]
use core::cmp::Ordering;

use vstd::prelude::*;
#[cfg(verus_only)]
use vstd::std_specs::cmp::PartialOrdSpec;

use crate::kernel::Instant;
#[cfg(verus_only)]
use crate::kernel::{Chunks, Span};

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
    &&& forall|r: T::Length| #[trigger] call_ensures(T::zero, (), r) ==> size(r) == 0
    &&& forall|a: T, b: T, r: T::Length| #[trigger]
        call_ensures(T::length_since, (a, b), r) ==> size(r) == pos(a) - pos(b)
    &&& forall|a: T::Length, b: T::Length, r: T::Length| #[trigger]
        call_ensures(T::plus, (a, b), r) ==> size(r) == size(a) + size(b)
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
/// timestamps compare as their `as_nanosecond()` do, and that lengths add up
/// as their `as_nanos()` do. The engine's property tests check both:
/// `timestamps_compare_as_their_nanoseconds` and
/// `lengths_of_time_add_up_as_their_nanoseconds`.
#[verifier::prophetic]
pub open spec fn ordered<T: Instant>() -> bool {
    &&& T::obeys_partial_cmp_spec()
    &&& forall|a: T, b: T| #[trigger] a.partial_cmp_spec(&b) == Some(compare(at(a), at(b)))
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
{
    assert(compares_as::<T>(model::<T>().0));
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

impl Instant for i128 {
    type Length = Ghost<int>;

    fn zero() -> (r: Ghost<int>)
        ensures
            r@ == 0,
    {
        Ghost(0int)
    }

    fn length_since(self, earlier: Self) -> (r: Ghost<int>)
        ensures
            r@ == self - earlier,
    {
        Ghost(self - earlier)
    }

    fn plus(a: Ghost<int>, b: Ghost<int>) -> (r: Ghost<int>)
        ensures
            r@ == a@ + b@,
    {
        Ghost(a@ + b@)
    }
}

/// The assumptions can be met: integers meet them.
pub proof fn lemma_integers_are_measured()
    ensures
        ordered::<i128>(),
        measured::<i128>(),
{
    lemma_measured::<i128>(|t: i128| t as int, |length: Ghost<int>| length@);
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

/// Whether `source` moves forward, stays inside the range it is asked for and
/// returns sorted and merged blocks.
///
/// This speaks only of calls that return, as `measures_as` does.
///
/// TRUSTED for `Schedule` and `CombinedSchedule`, whose code Verus does not
/// check. For the steps, the engine's test
/// `chunks_and_skips_move_forward_inside_the_range` samples it.
#[verifier::prophetic]
pub open spec fn chunked<S: Chunks>(source: &S) -> bool {
    &&& forall|lo: S::Time, hi: S::Time, blocks: Vec<Span<S::Time>>| #[trigger]
        call_ensures(S::blocks, (source, lo, hi), blocks) ==> at(lo) < at(hi) ==> merged(blocks@)
    &&& forall|lo: S::Time, end: S::Time, hi: S::Time| #[trigger]
        call_ensures(S::chunk_end, (source, lo, end), hi) ==> at(lo) < at(end) ==> at(lo) < at(hi)
            <= at(end)
    &&& forall|
        lo: S::Time,
        end: S::Time,
        skipped: Option<(<S::Time as Instant>::Length, S::Time)>,
    | #[trigger]
        call_ensures(S::skip, (source, lo, end), skipped) ==> at(lo) < at(end) ==> match skipped {
            Some((time, next)) => at(lo) < at(next) <= at(end),
            None => true,
        }
}

/// Whether `source` answers from the one set `w` of working instants.
///
/// TRUSTED for `Schedule` and `CombinedSchedule`:
///
/// - The blocks of `[lo, hi)` are the part of `w` inside it.
/// - When `repeats` is true, the weeks either side hold as much working time.
/// - What `skip` returns is the working time up to where it moves. Skipping
///   cycles is therefore assumed here, not proved: the engine multiplies the
///   working time of one cycle, and that this is right is still to be shown.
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
            && call_ensures(S::repeats, (source, mid), true))
            ==> working_time(w, at(lo), at(mid)) == working_time(w, at(mid), at(hi))
    &&& forall|
        lo: S::Time,
        end: S::Time,
        skipped: Option<(<S::Time as Instant>::Length, S::Time)>,
    | #[trigger]
        call_ensures(S::skip, (source, lo, end), skipped) ==> at(lo) < at(end) ==> match skipped {
            Some((time, next)) => working_time(w, at(lo), at(next)) == size::<S::Time>(time),
            None => true,
        }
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
            assert(working_time(w, at(before), at(lo)) == working_time(w, at(lo), at(hi)));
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

/// What a skip returns, by the assumptions on `skip`.
pub proof fn lemma_skip<S: Chunks>(
    source: &S,
    lo: S::Time,
    end: S::Time,
    time: <S::Time as Instant>::Length,
    next: S::Time,
)
    requires
        chunked(source),
        at(lo) < at(end),
        call_ensures(S::skip, (source, lo, end), Some((time, next))),
    ensures
        at(lo) < at(next) <= at(end),
        is_time(source, lo, next, time),
{
    assert forall|w: spec_fn(int) -> bool| #[trigger] supplies(source, w) implies working_time(
        w,
        at(lo),
        at(next),
    ) == size::<S::Time>(time) by {
        assert(call_ensures(S::skip, (source, lo, end), Some((time, next))));
    }
}

} // verus!
