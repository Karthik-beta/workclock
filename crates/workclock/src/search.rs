// SPDX-FileCopyrightText: 2026 Karthik P
// SPDX-License-Identifier: MIT

//! Searches along working time, shared by `Schedule` and `CombinedSchedule`.

use std::ops::Range;

use jiff::{SignedDuration, Timestamp};

use crate::engine::Block;
use crate::{CombinedSchedule, Error, Schedule, Status};

/// How much time is evaluated at once when walking along a schedule.
pub(crate) const CHUNK: SignedDuration = SignedDuration::from_hours(7 * 24);

/// A whole chunk's working time, kept to skip the next chunk if it repeats.
#[derive(Clone, Copy)]
struct Week {
    time: SignedDuration,
    /// From the chunk's end back to the end of its last block, or from its
    /// start to the start of its first block, depending on the direction.
    edge: SignedDuration,
}

/// A source of working time, and the operations that follow from it.
pub(crate) trait Search {
    /// Working time inside `[lo, hi)`, sorted and merged.
    fn working_time(&self, lo: Timestamp, hi: Timestamp) -> Vec<Block>;

    /// Whether the chunks either side of `at` hold the same working time, a
    /// week apart. A false answer is always safe.
    fn repeats(&self, at: Timestamp) -> bool;

    /// The longest stretch without working time that a search crosses before
    /// giving up, and the longest period that `next_period` and
    /// `previous_period` return.
    fn search_limit(&self) -> SignedDuration;

    /// The working time between `a` and `b`, negative when `b` is before `a`.
    fn between(&self, a: Timestamp, b: Timestamp) -> SignedDuration {
        if b < a {
            return -self.between(b, a);
        }
        let mut total = SignedDuration::ZERO;
        let mut previous: Option<SignedDuration> = None;
        let mut lo = a;
        while lo < b {
            let hi = lo.checked_add(CHUNK).unwrap_or(Timestamp::MAX).min(b);
            let whole = hi.duration_since(lo) == CHUNK;
            let time = match previous {
                Some(time) if whole && self.repeats(lo) => time,
                _ => self
                    .working_time(lo, hi)
                    .iter()
                    .map(|block| block.end.duration_since(block.start))
                    .sum(),
            };
            total += time;
            previous = whole.then_some(time);
            lo = hi;
        }
        total
    }

    /// The earliest instant with working time `d` after `t`.
    fn add(&self, t: Timestamp, d: SignedDuration) -> Result<Timestamp, Error> {
        if d.is_negative() {
            return self.backward(t, d.checked_neg().ok_or(Error::OutOfRange)?);
        }
        self.forward(t, d)
    }

    /// The latest instant with working time `d` before `t`.
    fn sub(&self, t: Timestamp, d: SignedDuration) -> Result<Timestamp, Error> {
        if d.is_negative() {
            return self.forward(t, d.checked_neg().ok_or(Error::OutOfRange)?);
        }
        self.backward(t, d)
    }

    /// The period that contains `t`, or the first one after it.
    fn next_period(&self, t: Timestamp) -> Result<Range<Timestamp>, Error> {
        let mut found: Option<Block> = None;
        let mut lo = t;
        while lo < Timestamp::MAX {
            let hi = lo.checked_add(CHUNK).unwrap_or(Timestamp::MAX);
            for block in self.working_time(lo, hi) {
                match &mut found {
                    None if block.start.duration_since(t) > self.search_limit() => {
                        return Err(Error::NoWorkingTime);
                    }
                    None => found = Some(block),
                    // Chunks split periods at their edges; join the pieces.
                    Some(period) if block.start == period.end => period.end = block.end,
                    Some(period) => return Ok(self.cap_after_start(*period)),
                }
            }
            match found {
                Some(period)
                    if period.end < hi
                        || period.end.duration_since(period.start) >= self.search_limit() =>
                {
                    return Ok(self.cap_after_start(period));
                }
                None if hi.duration_since(t) > self.search_limit() => {
                    return Err(Error::NoWorkingTime);
                }
                _ => lo = hi,
            }
        }
        found
            .map(|period| self.cap_after_start(period))
            .ok_or(Error::OutOfRange)
    }

    /// The period that contains the instant before `t`, or the last before it.
    fn previous_period(&self, t: Timestamp) -> Result<Range<Timestamp>, Error> {
        let mut found: Option<Block> = None;
        let mut hi = t;
        while hi > Timestamp::MIN {
            let lo = hi.checked_sub(CHUNK).unwrap_or(Timestamp::MIN);
            for block in self.working_time(lo, hi).into_iter().rev() {
                match &mut found {
                    None if t.duration_since(block.end) > self.search_limit() => {
                        return Err(Error::NoWorkingTime);
                    }
                    None => found = Some(block),
                    Some(period) if block.end == period.start => period.start = block.start,
                    Some(period) => return Ok(self.cap_before_end(*period)),
                }
            }
            match found {
                Some(period)
                    if period.start > lo
                        || period.end.duration_since(period.start) >= self.search_limit() =>
                {
                    return Ok(self.cap_before_end(period));
                }
                None if t.duration_since(lo) > self.search_limit() => {
                    return Err(Error::NoWorkingTime);
                }
                _ => hi = lo,
            }
        }
        found
            .map(|period| self.cap_before_end(period))
            .ok_or(Error::OutOfRange)
    }

    /// Whether `t` is working time.
    fn is_working(&self, t: Timestamp) -> bool {
        // No block contains the last representable instant, as no block can
        // end after it.
        t.checked_add(SignedDuration::from_nanos(1))
            .is_ok_and(|next| !self.working_time(t, next).is_empty())
    }

    /// Whether `t` is working time, and the next change.
    fn status(&self, t: Timestamp) -> Status {
        let change = self.next_change(t);
        if self.is_working(t) {
            Status::Open { closes_at: change }
        } else {
            Status::Closed { opens_at: change }
        }
    }

    /// The first change after `t`.
    fn next_change(&self, t: Timestamp) -> Option<Timestamp> {
        let period = self.next_period(t).ok()?;
        if period.start > t {
            return Some(period.start);
        }
        // A period cut at the search bound goes on at its end.
        let ends = period.end < Timestamp::MAX && !self.is_working(period.end);
        ends.then_some(period.end)
    }

    /// The last change at or before `t`.
    fn previous_change(&self, t: Timestamp) -> Option<Timestamp> {
        let before = self.previous_period(t).ok();
        if !self.is_working(t) {
            return before
                .map(|period| period.end)
                .filter(|&end| end < Timestamp::MAX);
        }
        let Some(period) = before.filter(|period| period.end == t) else {
            return (t > Timestamp::MIN).then_some(t);
        };
        // A period cut at the search bound goes on before its start.
        let just_before = period.start.checked_sub(SignedDuration::from_nanos(1));
        let starts = just_before.is_ok_and(|before| !self.is_working(before));
        starts.then_some(period.start)
    }

    /// `period`, ending no later than the search bound after its start.
    fn cap_after_start(&self, period: Block) -> Range<Timestamp> {
        let end = period.start.checked_add(self.search_limit());
        period.start..period.end.min(end.unwrap_or(Timestamp::MAX))
    }

    /// `period`, starting no earlier than the search bound before its end.
    fn cap_before_end(&self, period: Block) -> Range<Timestamp> {
        let start = period.end.checked_sub(self.search_limit());
        period.start.max(start.unwrap_or(Timestamp::MIN))..period.end
    }

    /// `add` for `d >= 0`.
    fn forward(&self, t: Timestamp, d: SignedDuration) -> Result<Timestamp, Error> {
        if d.is_zero() {
            return Ok(t);
        }
        let mut left = d;
        let mut last_work = t;
        let mut previous: Option<Week> = None;
        let mut lo = t;
        while lo < Timestamp::MAX {
            let hi = lo.checked_add(CHUNK).unwrap_or(Timestamp::MAX);
            let whole = hi.duration_since(lo) == CHUNK;
            if let Some(week) = previous {
                if left > week.time && whole && self.repeats(lo) {
                    left -= week.time;
                    last_work = hi - week.edge;
                    lo = hi;
                    continue;
                }
            }
            let mut time = SignedDuration::ZERO;
            for block in self.working_time(lo, hi) {
                if block.start.duration_since(last_work) > self.search_limit() {
                    return Err(Error::NoWorkingTime);
                }
                let length = block.end.duration_since(block.start);
                if left <= length {
                    return block.start.checked_add(left).map_err(|_| Error::OutOfRange);
                }
                left -= length;
                time += length;
                last_work = block.end;
            }
            if hi.duration_since(last_work) > self.search_limit() {
                return Err(Error::NoWorkingTime);
            }
            previous = (whole && time.is_positive()).then(|| Week {
                time,
                edge: hi.duration_since(last_work),
            });
            lo = hi;
        }
        Err(Error::OutOfRange)
    }

    /// `sub` for `d >= 0`.
    fn backward(&self, t: Timestamp, d: SignedDuration) -> Result<Timestamp, Error> {
        if d.is_zero() {
            return Ok(t);
        }
        let mut left = d;
        let mut last_work = t;
        let mut previous: Option<Week> = None;
        let mut hi = t;
        while hi > Timestamp::MIN {
            let lo = hi.checked_sub(CHUNK).unwrap_or(Timestamp::MIN);
            let whole = hi.duration_since(lo) == CHUNK;
            if let Some(week) = previous {
                if left > week.time && whole && self.repeats(hi) {
                    left -= week.time;
                    last_work = lo + week.edge;
                    hi = lo;
                    continue;
                }
            }
            let mut time = SignedDuration::ZERO;
            for block in self.working_time(lo, hi).into_iter().rev() {
                if last_work.duration_since(block.end) > self.search_limit() {
                    return Err(Error::NoWorkingTime);
                }
                let length = block.end.duration_since(block.start);
                if left <= length {
                    return block.end.checked_sub(left).map_err(|_| Error::OutOfRange);
                }
                left -= length;
                time += length;
                last_work = block.start;
            }
            if last_work.duration_since(lo) > self.search_limit() {
                return Err(Error::NoWorkingTime);
            }
            previous = (whole && time.is_positive()).then(|| Week {
                time,
                edge: last_work.duration_since(lo),
            });
            hi = lo;
        }
        Err(Error::OutOfRange)
    }
}

/// An iterator over the periods of working time in a range, returned by
/// [`Schedule::periods`] and [`CombinedSchedule::periods`].
///
/// # Examples
///
/// ```
/// use jiff::civil::time;
/// use jiff::{SignedDuration, Timestamp};
/// use workclock::{Schedule, Weekdays, WorkDay};
///
/// let schedule = Schedule::builder()
///     .rule(WorkDay::new(time(22, 0, 0, 0), time(6, 0, 0, 0), Weekdays::MON_TO_FRI))
///     .build()?;
/// let monday: Timestamp = "2026-01-05T00:00:00Z".parse()?;
/// let next_monday: Timestamp = "2026-01-12T00:00:00Z".parse()?;
/// let shifts = schedule.periods(monday, next_monday);
/// assert_eq!(shifts.count(), 5);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Clone, Debug)]
pub struct Periods<'a> {
    source: Source<'a>,
    /// Where the next chunk starts.
    lo: Timestamp,
    /// The end of the range.
    end: Timestamp,
    /// The blocks of the current chunk not yet looked at.
    blocks: std::vec::IntoIter<Block>,
    /// A period that the next block may still extend.
    pending: Option<Block>,
}

/// What a [`Periods`] reads.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Source<'a> {
    Schedule(&'a Schedule),
    Combined(&'a CombinedSchedule),
}

impl<'a> Periods<'a> {
    pub(crate) fn new(source: Source<'a>, lo: Timestamp, end: Timestamp) -> Self {
        Self {
            source,
            lo,
            end,
            blocks: Vec::new().into_iter(),
            pending: None,
        }
    }
}

impl Iterator for Periods<'_> {
    type Item = Range<Timestamp>;

    fn next(&mut self) -> Option<Range<Timestamp>> {
        loop {
            if let Some(block) = self.blocks.next() {
                match &mut self.pending {
                    // Chunks split periods at their edges; join the pieces.
                    Some(period) if block.start == period.end => period.end = block.end,
                    Some(period) => {
                        let done = std::mem::replace(period, block);
                        return Some(done.start..done.end);
                    }
                    None => self.pending = Some(block),
                }
                continue;
            }
            if self.lo >= self.end {
                return self.pending.take().map(|period| period.start..period.end);
            }
            let hi = self
                .lo
                .checked_add(CHUNK)
                .unwrap_or(Timestamp::MAX)
                .min(self.end);
            let blocks = match self.source {
                Source::Schedule(schedule) => schedule.working_time(self.lo, hi),
                Source::Combined(combined) => combined.working_time(self.lo, hi),
            };
            self.blocks = blocks.into_iter();
            self.lo = hi;
        }
    }
}

impl std::iter::FusedIterator for Periods<'_> {}

#[cfg(test)]
mod tests {
    use super::{Block, Range, Search, SignedDuration, Timestamp, CHUNK};

    #[test]
    fn period_search_stops_when_the_period_ends_or_reaches_its_limit() {
        struct WorkingPeriod {
            chunk: Range<Timestamp>,
            block: Block,
        }

        impl Search for WorkingPeriod {
            fn working_time(&self, lo: Timestamp, hi: Timestamp) -> Vec<Block> {
                assert_eq!(lo..hi, self.chunk, "period search read another chunk");
                vec![self.block]
            }

            fn repeats(&self, _at: Timestamp) -> bool {
                false
            }

            fn search_limit(&self) -> SignedDuration {
                CHUNK
            }
        }

        let start: Timestamp = "2026-01-05T00:00:00Z".parse().unwrap();
        let end = start + CHUNK;
        let hour = SignedDuration::from_hours(1);
        for period in [start..end, (start + hour)..(end - hour)] {
            let search = WorkingPeriod {
                chunk: start..end,
                block: Block {
                    start: period.start,
                    end: period.end,
                },
            };
            assert_eq!(search.next_period(start), Ok(period.clone()));
            assert_eq!(search.previous_period(end), Ok(period));
        }
    }
}
