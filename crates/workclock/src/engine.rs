// SPDX-FileCopyrightText: 2026 Karthik P
// SPDX-License-Identifier: MIT

//! Interval arithmetic over blocks of working time.

use std::ops::RangeInclusive;

use jiff::civil::{Date, Time};
use jiff::tz::TimeZone;
use jiff::{SignedDuration, Timestamp};

pub(crate) use crate::kernel::subtract;
use crate::kernel::{Instant, Span};

impl Instant for Timestamp {
    type Length = SignedDuration;

    #[inline]
    fn zero() -> SignedDuration {
        SignedDuration::ZERO
    }

    #[inline]
    fn length_since(self, earlier: Self) -> SignedDuration {
        self.duration_since(earlier)
    }

    #[inline]
    fn plus(a: SignedDuration, b: SignedDuration) -> SignedDuration {
        a + b
    }

    #[inline]
    fn minus(a: SignedDuration, b: SignedDuration) -> SignedDuration {
        a - b
    }

    #[inline]
    fn shorter(a: SignedDuration, b: SignedDuration) -> SignedDuration {
        a.min(b)
    }

    #[inline]
    fn times(whole: SignedDuration, part: SignedDuration) -> i32 {
        i32::try_from(whole.as_nanos() / part.as_nanos()).unwrap_or(i32::MAX)
    }

    #[inline]
    fn multiplied(length: SignedDuration, n: i32) -> SignedDuration {
        length * n
    }

    #[inline]
    fn later(self, length: SignedDuration) -> Option<Self> {
        self.checked_add(length).ok()
    }

    #[inline]
    fn earlier(self, length: SignedDuration) -> Option<Self> {
        self.checked_sub(length).ok()
    }
}

/// A half-open interval of instants, `[start, end)`.
pub(crate) type Block = Span<Timestamp>;

impl Block {
    /// The part of `[start, end)` inside `[lo, hi)`, if any.
    pub(crate) fn clipped(
        start: Timestamp,
        end: Timestamp,
        lo: Timestamp,
        hi: Timestamp,
    ) -> Option<Self> {
        let block = Block {
            start: start.max(lo),
            end: end.min(hi),
        };
        (block.start < block.end).then_some(block)
    }
}

/// Converts a wall-clock time to an instant with the compatible strategy:
/// times in a gap move forward by the gap's length, and repeated times take
/// the earlier occurrence.
///
/// Times beyond either end of jiff's range saturate to that end, so a block
/// that runs past the range keeps the part inside it.
pub(crate) fn resolve(date: Date, time: Time, tz: &TimeZone) -> Timestamp {
    let beyond = if date.year() < 0 {
        Timestamp::MIN
    } else {
        Timestamp::MAX
    };
    tz.to_ambiguous_zoned_datetime(date.to_datetime(time))
        .compatible()
        .map_or(beyond, |zoned| zoned.timestamp())
}

/// The instants from `start` on `date` to `end`, which falls on the next date
/// if `end <= start`.
pub(crate) fn shift(date: Date, start: Time, end: Time, tz: &TimeZone) -> (Timestamp, Timestamp) {
    let from = resolve(date, start, tz);
    let to = match (end <= start, date.tomorrow()) {
        (false, _) => resolve(date, end, tz),
        (true, Ok(next)) => resolve(next, end, tz),
        (true, Err(_)) => Timestamp::MAX,
    };
    (from, to)
}

/// Local dates whose blocks can overlap `[lo, hi)`.
///
/// A block that starts on a date ends before 00:00 two dates later, so the
/// dates from the day before `lo`'s date to `hi`'s date cover every block.
/// DST resolution can move either end by a few hours, so one more date on
/// each side is enough.
pub(crate) fn local_dates(lo: Timestamp, hi: Timestamp, tz: &TimeZone) -> RangeInclusive<Date> {
    let first = tz.to_datetime(lo).date();
    let first = first.yesterday().unwrap_or(first);
    let first = first.yesterday().unwrap_or(first);
    let last = tz.to_datetime(hi).date();
    let last = last.tomorrow().unwrap_or(last);
    first..=last
}

/// Every date in `dates`, in order.
pub(crate) fn each_date(dates: RangeInclusive<Date>) -> impl Iterator<Item = Date> {
    let last = *dates.end();
    std::iter::successors(Some(*dates.start()), |d| d.tomorrow().ok())
        .take_while(move |d| *d <= last)
}

/// Sorts `blocks` and merges the ones that overlap or touch.
pub(crate) fn union(blocks: &mut Vec<Block>) {
    blocks.sort_unstable_by_key(|b| b.start);
    blocks.dedup_by(|block, last| {
        let joins = block.start <= last.end;
        if joins {
            last.end = last.end.max(block.end);
        }
        joins
    });
}

#[cfg(test)]
mod tests {
    use jiff::{SignedDuration, Timestamp};
    use proptest::prelude::*;

    use super::{subtract, union, Block, Instant};
    use crate::kernel::total_length;

    fn block(start: i64, end: i64) -> Block {
        Block {
            start: Timestamp::from_second(start).unwrap(),
            end: Timestamp::from_second(end).unwrap(),
        }
    }

    fn blocks(pairs: &[(i64, i64)]) -> Vec<Block> {
        pairs.iter().map(|&(s, e)| block(s, e)).collect()
    }

    fn contains(blocks: &[Block], second: i64) -> bool {
        let t = Timestamp::from_second(second).unwrap();
        blocks.iter().any(|b| b.start <= t && t < b.end)
    }

    #[test]
    fn union_merges_overlapping_touching_and_nested_blocks() {
        let mut got = blocks(&[(50, 60), (0, 10), (10, 20), (15, 18), (30, 40), (35, 45)]);
        union(&mut got);
        assert_eq!(got, blocks(&[(0, 20), (30, 45), (50, 60)]));
    }

    #[test]
    fn subtract_cuts_holes_and_edges() {
        let on = blocks(&[(0, 100), (200, 300)]);
        let off = blocks(&[(-10, 5), (20, 30), (40, 50), (90, 210), (250, 400)]);
        assert_eq!(
            subtract(&on, &off),
            blocks(&[(5, 20), (30, 40), (50, 90), (210, 250)])
        );
    }

    #[test]
    fn subtract_keeps_blocks_without_time_off() {
        let on = blocks(&[(0, 10), (20, 30)]);
        assert_eq!(subtract(&on, &[]), on);
        assert_eq!(subtract(&on, &blocks(&[(10, 20)])), on);
    }

    /// Two instants, often a few nanoseconds apart or near zero, where the
    /// seconds and nanoseconds change sign.
    fn arb_instants() -> impl Strategy<Value = (Timestamp, Timestamp)> {
        let (min, max) = (
            Timestamp::MIN.as_nanosecond(),
            Timestamp::MAX.as_nanosecond(),
        );
        let nanos = || prop_oneof![min..=max, -2_000_000_000..=2_000_000_000i128];
        (nanos(), nanos(), -2..=2i128, any::<bool>()).prop_map(move |(a, b, step, near)| {
            let b = if near { (a + step).clamp(min, max) } else { b };
            let instant = |nanos| Timestamp::from_nanosecond(nanos).unwrap();
            (instant(a), instant(b))
        })
    }

    fn arb_blocks() -> impl Strategy<Value = Vec<Block>> {
        prop::collection::vec((0i64..60, 1i64..20), 0..8).prop_map(|pairs| {
            pairs
                .into_iter()
                .map(|(s, len)| block(s, s + len))
                .collect()
        })
    }

    proptest! {
        /// The proofs trust this (`ordered` in verification/src/spec.rs).
        #[test]
        fn timestamps_compare_as_their_nanoseconds((a, b) in arb_instants()) {
            let (x, y) = (a.as_nanosecond(), b.as_nanosecond());
            prop_assert_eq!(a.partial_cmp(&b), Some(x.cmp(&y)));
            prop_assert_eq!([a < b, a <= b, a > b, a >= b], [x < y, x <= y, x > y, x >= y]);
        }

        /// The proofs trust this (`measured` in verification/src/spec.rs).
        #[test]
        fn lengths_of_time_add_up_as_their_nanoseconds((a, b) in arb_instants()) {
            let (x, y) = (a.as_nanosecond(), b.as_nanosecond());
            let (first, second) = (a.length_since(b), Timestamp::MAX.length_since(a));
            prop_assert_eq!(Timestamp::zero().as_nanos(), 0);
            prop_assert_eq!(first.as_nanos(), x - y);
            prop_assert_eq!(
                Timestamp::plus(first, second).as_nanos(),
                first.as_nanos() + second.as_nanos()
            );
            prop_assert_eq!(
                Timestamp::minus(first, second).as_nanos(),
                first.as_nanos() - second.as_nanos()
            );
        }

        /// The proofs trust this (`measured` in verification/src/spec.rs).
        #[test]
        fn lengths_of_time_compare_as_their_nanoseconds((a, b) in arb_instants(), n in -2..=2i64) {
            let first = a.length_since(b);
            for second in [b.length_since(a), first + SignedDuration::from_nanos(n)] {
                let (x, y) = (first.as_nanos(), second.as_nanos());
                prop_assert_eq!(first.partial_cmp(&second), Some(x.cmp(&y)));
                prop_assert_eq!(
                    [first < second, first <= second, first > second, first >= second],
                    [x < y, x <= y, x > y, x >= y]
                );
                prop_assert_eq!(first == second, x == y);
            }
        }

        /// The proofs trust this (`measured` in verification/src/spec.rs).
        #[test]
        fn lengths_of_time_multiply_as_their_nanoseconds(
            (a, b) in arb_instants(),
            part in prop_oneof![1..=i64::MAX, 1..=1_000i64],
            n in -1_000..=1_000i32,
        ) {
            let whole = a.max(b).length_since(a.min(b));
            let part = SignedDuration::from_nanos(part);
            let shorter = Timestamp::shorter(whole, part);
            prop_assert_eq!(shorter.as_nanos(), whole.as_nanos().min(part.as_nanos()));
            let fits = whole.as_nanos() / part.as_nanos();
            prop_assert_eq!(
                i128::from(Timestamp::times(whole, part)),
                fits.min(i128::from(i32::MAX))
            );
            let product = Timestamp::multiplied(part, n);
            prop_assert_eq!(product.as_nanos(), i128::from(n) * part.as_nanos());
            let later = a.as_nanosecond() + part.as_nanos();
            prop_assert_eq!(a.later(part), Timestamp::from_nanosecond(later).ok());
            prop_assert_eq!(a.min(b).later(whole), Some(a.max(b)));
            let earlier = a.as_nanosecond() - part.as_nanos();
            prop_assert_eq!(a.earlier(part), Timestamp::from_nanosecond(earlier).ok());
            prop_assert_eq!(a.max(b).earlier(whole), Some(a.min(b)));
        }

        #[test]
        fn combination_matches_pointwise_definition(on in arb_blocks(), off in arb_blocks()) {
            let (mut merged_on, mut merged_off) = (on.clone(), off.clone());
            union(&mut merged_on);
            union(&mut merged_off);
            let working = subtract(&merged_on, &merged_off);
            for second in -1..90 {
                prop_assert_eq!(
                    contains(&working, second),
                    contains(&on, second) && !contains(&off, second),
                    "at second {}", second
                );
            }
            prop_assert!(working.windows(2).all(|w| w[0].end < w[1].start));
            let seconds = (-1..90).filter(|&second| contains(&working, second)).count();
            prop_assert_eq!(total_length(&working).as_secs(), i64::try_from(seconds).unwrap());
        }
    }
}
