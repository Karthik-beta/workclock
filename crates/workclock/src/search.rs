// SPDX-FileCopyrightText: 2026 Karthik P
// SPDX-License-Identifier: MIT

//! Searches along working time, shared by `Schedule` and `CombinedSchedule`.

use std::ops::Range;

use jiff::{SignedDuration, Timestamp};

use crate::engine::Block;
use crate::{CombinedSchedule, Error, Schedule, Status};

/// How much time is evaluated at once when walking along a schedule.
pub(crate) const CHUNK: SignedDuration = SignedDuration::from_hours(7 * 24);

/// How much time a search for a period evaluates first. Most periods start and
/// end within a day. Each window is twice as long as the one before, up to
/// `CHUNK`.
const FIRST_WINDOW: SignedDuration = SignedDuration::from_hours(24);

/// The Gregorian calendar repeats after 400 years, a whole number of weeks.
pub(crate) const CYCLE: SignedDuration = SignedDuration::from_hours(146_097 * 24);

/// Where cycles start to repeat. A shift from the day before the first
/// representable date is missing, so the first days hold different work.
fn first_cyclic() -> Timestamp {
    Timestamp::MIN + CHUNK
}

/// How often a duration of `part` fits into `whole`.
fn times(whole: SignedDuration, part: SignedDuration) -> i32 {
    i32::try_from(whole.as_nanos() / part.as_nanos()).unwrap_or(i32::MAX)
}

/// Where a walk stood when it entered a cycle.
#[derive(Clone, Copy)]
struct Cycle {
    at: Timestamp,
    left: SignedDuration,
    /// The time since the last work found.
    gap: SignedDuration,
}

impl Cycle {
    /// How many cycles a walk that is now a whole cycle further can skip, and
    /// the working time in each. `cyclic` is how far the cycles go on. The
    /// walk must still find the last of `left` itself.
    fn skip(
        self,
        left: SignedDuration,
        gap: SignedDuration,
        cyclic: SignedDuration,
    ) -> Option<(i32, SignedDuration)> {
        let time = self.left - left;
        // A longer gap than on the way in could pass the search bound.
        if time.is_zero() || gap > self.gap {
            return None;
        }
        let needed = times(left - SignedDuration::from_nanos(1), time);
        Some((needed.min(times(cyclic, CYCLE)), time))
    }
}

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

    /// The span outside which working time repeats every `CYCLE`: from
    /// `first_cyclic` to its start, and from its end on.
    fn irregular(&self) -> Range<Timestamp>;

    /// How far working time repeats every `CYCLE` from `at` on.
    fn cyclic_after(&self, at: Timestamp) -> SignedDuration {
        if at < first_cyclic() {
            return SignedDuration::ZERO;
        }
        let irregular = self.irregular();
        let end = if at < irregular.end {
            irregular.start.max(at)
        } else {
            Timestamp::MAX
        };
        end.duration_since(at)
    }

    /// How far working time repeats every `CYCLE` back from `at`.
    fn cyclic_before(&self, at: Timestamp) -> SignedDuration {
        let irregular = self.irregular();
        let start = if at > irregular.start {
            irregular.end.min(at)
        } else {
            first_cyclic().min(at)
        };
        at.duration_since(start)
    }

    /// The working time between `a` and `b`, negative when `b` is before `a`.
    fn between(&self, a: Timestamp, b: Timestamp) -> SignedDuration {
        if b < a {
            return -self.between(b, a);
        }
        let mut total = SignedDuration::ZERO;
        let mut previous: Option<SignedDuration> = None;
        let mut lo = a;
        while lo < b {
            let cycles = times(self.cyclic_after(lo).min(b.duration_since(lo)), CYCLE);
            if cycles > 1 {
                total += self.between(lo, lo + CYCLE) * cycles;
                lo += CYCLE * cycles;
                previous = None;
                continue;
            }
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
        let mut window = FIRST_WINDOW;
        while lo < Timestamp::MAX {
            let hi = lo.checked_add(window).unwrap_or(Timestamp::MAX);
            for block in self.working_time(lo, hi) {
                match &mut found {
                    None if block.start.duration_since(t) > self.search_limit() => {
                        return Err(Error::NoWorkingTime);
                    }
                    None => found = Some(block),
                    // Windows split periods at their edges; join the pieces.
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
                _ => {
                    lo = hi;
                    window = CHUNK.min(window * 2);
                }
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
        let mut window = FIRST_WINDOW;
        while hi > Timestamp::MIN {
            let lo = hi.checked_sub(window).unwrap_or(Timestamp::MIN);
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
                _ => {
                    hi = lo;
                    window = CHUNK.min(window * 2);
                }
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
        let Ok(period) = self.next_period(t) else {
            return Status::Closed { opens_at: None };
        };
        if period.start > t {
            return Status::Closed {
                opens_at: Some(period.start),
            };
        }
        // A period cut at the search bound goes on at its end.
        let length = period.end.duration_since(period.start);
        let ends = period.end < Timestamp::MAX
            && (length != self.search_limit() || !self.is_working(period.end));
        Status::Open {
            closes_at: ends.then_some(period.end),
        }
    }

    /// The first change after `t`.
    fn next_change(&self, t: Timestamp) -> Option<Timestamp> {
        match self.status(t) {
            Status::Open { closes_at: change } | Status::Closed { opens_at: change } => change,
        }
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
        let length = period.end.duration_since(period.start);
        let just_before = period.start.checked_sub(SignedDuration::from_nanos(1));
        let starts = just_before
            .is_ok_and(|before| length != self.search_limit() || !self.is_working(before));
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
        let mut cycle: Option<Cycle> = None;
        let mut lo = t;
        while lo < Timestamp::MAX {
            let cyclic = self.cyclic_after(lo);
            let gap = lo.duration_since(last_work);
            match cycle {
                Some(entered) if lo.duration_since(entered.at) == CYCLE => {
                    if let Some((n, time)) = entered.skip(left, gap, cyclic) {
                        left -= time * n;
                        last_work += CYCLE * n;
                        lo += CYCLE * n;
                    }
                    cycle = None;
                }
                None if left < d && cyclic > CYCLE => cycle = Some(Cycle { at: lo, left, gap }),
                _ => {}
            }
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
        let mut cycle: Option<Cycle> = None;
        let mut hi = t;
        while hi > Timestamp::MIN {
            let cyclic = self.cyclic_before(hi);
            let gap = last_work.duration_since(hi);
            match cycle {
                Some(entered) if entered.at.duration_since(hi) == CYCLE => {
                    if let Some((n, time)) = entered.skip(left, gap, cyclic) {
                        left -= time * n;
                        last_work -= CYCLE * n;
                        hi -= CYCLE * n;
                    }
                    cycle = None;
                }
                None if left < d && cyclic > CYCLE => cycle = Some(Cycle { at: hi, left, gap }),
                _ => {}
            }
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

impl Source<'_> {
    /// The work of reading `dates` local dates, in the units of `Budget`.
    pub(crate) fn work(&self, dates: u64) -> u64 {
        match self {
            Source::Schedule(schedule) => schedule.work(dates),
            Source::Combined(combined) => combined.work(dates),
        }
    }
}

impl Search for Source<'_> {
    fn working_time(&self, lo: Timestamp, hi: Timestamp) -> Vec<Block> {
        match self {
            Source::Schedule(schedule) => schedule.working_time(lo, hi),
            Source::Combined(combined) => combined.working_time(lo, hi),
        }
    }

    fn repeats(&self, at: Timestamp) -> bool {
        match self {
            Source::Schedule(schedule) => schedule.repeats(at),
            Source::Combined(combined) => combined.repeats(at),
        }
    }

    fn search_limit(&self) -> SignedDuration {
        match self {
            Source::Schedule(schedule) => schedule.search_limit(),
            Source::Combined(combined) => combined.search_limit(),
        }
    }

    fn irregular(&self) -> Range<Timestamp> {
        match self {
            Source::Schedule(schedule) => schedule.irregular(),
            Source::Combined(combined) => combined.irregular(),
        }
    }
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

    /// The next period, with its working time read from `source`.
    pub(crate) fn next_from(&mut self, source: &impl Search) -> Option<Range<Timestamp>> {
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
            self.blocks = source.working_time(self.lo, hi).into_iter();
            self.lo = hi;
        }
    }
}

impl Iterator for Periods<'_> {
    type Item = Range<Timestamp>;

    fn next(&mut self) -> Option<Range<Timestamp>> {
        let source = self.source;
        self.next_from(&source)
    }
}

impl std::iter::FusedIterator for Periods<'_> {}

#[cfg(test)]
mod tests {
    use std::cell::{Cell, RefCell};

    use super::{
        Block, Cycle, Error, Range, Schedule, Search, SignedDuration, Status, Timestamp, CHUNK,
        CYCLE, FIRST_WINDOW,
    };

    #[test]
    fn period_search_stops_when_the_period_ends_or_reaches_its_limit() {
        struct WorkingPeriod {
            window: Range<Timestamp>,
            block: Block,
        }

        impl Search for WorkingPeriod {
            fn working_time(&self, lo: Timestamp, hi: Timestamp) -> Vec<Block> {
                assert_eq!(lo..hi, self.window, "period search read another window");
                vec![self.block]
            }

            fn repeats(&self, _at: Timestamp) -> bool {
                false
            }

            fn search_limit(&self) -> SignedDuration {
                FIRST_WINDOW
            }

            fn irregular(&self) -> Range<Timestamp> {
                Timestamp::MIN..Timestamp::MAX
            }
        }

        let start: Timestamp = "2026-01-05T00:00:00Z".parse().unwrap();
        let end = start + FIRST_WINDOW;
        let hour = SignedDuration::from_hours(1);
        for period in [start..end, (start + hour)..(end - hour)] {
            let search = WorkingPeriod {
                window: start..end,
                block: Block {
                    start: period.start,
                    end: period.end,
                },
            };
            assert_eq!(search.next_period(start), Ok(period.clone()));
            assert_eq!(search.previous_period(end), Ok(period));
        }
    }

    #[test]
    fn period_searches_widen_their_window_up_to_a_chunk() {
        struct NoWork(RefCell<Vec<Range<Timestamp>>>);

        impl Search for NoWork {
            fn working_time(&self, lo: Timestamp, hi: Timestamp) -> Vec<Block> {
                self.0.borrow_mut().push(lo..hi);
                Vec::new()
            }

            fn repeats(&self, _at: Timestamp) -> bool {
                false
            }

            fn search_limit(&self) -> SignedDuration {
                CHUNK * 2
            }

            fn irregular(&self) -> Range<Timestamp> {
                Timestamp::MIN..Timestamp::MAX
            }
        }

        let t = at("2026-01-05T00:00:00Z");
        let day = SignedDuration::from_hours(24);
        let edges = [0, 1, 3, 7, 14, 21];
        let search = NoWork(RefCell::default());

        assert_eq!(search.next_period(t), Err(Error::NoWorkingTime));
        let after: Vec<_> = edges
            .windows(2)
            .map(|days| t + day * days[0]..t + day * days[1])
            .collect();
        assert_eq!(search.0.take(), after);

        assert_eq!(search.previous_period(t), Err(Error::NoWorkingTime));
        let before: Vec<_> = edges
            .windows(2)
            .map(|days| t - day * days[1]..t - day * days[0])
            .collect();
        assert_eq!(search.0.take(), before);
    }

    /// Weeks from 0001-01-01 whose working time depends on their place in the
    /// cycle, with a gap of 40 weeks, and no work in the first week of 2300.
    struct Cyclic {
        irregular: Range<Timestamp>,
        limit: SignedDuration,
        reads: Cell<u32>,
    }

    impl Cyclic {
        fn new(irregular: Range<Timestamp>) -> Self {
            Self {
                irregular,
                limit: CHUNK * 60,
                reads: Cell::new(0),
            }
        }
    }

    impl Search for Cyclic {
        fn working_time(&self, lo: Timestamp, hi: Timestamp) -> Vec<Block> {
            self.reads.set(self.reads.get() + 1);
            let first = at("0001-01-01T00:00:00Z");
            let week = |t: Timestamp| t.duration_since(first).as_hours().div_euclid(7 * 24);
            (week(lo)..=week(hi))
                .filter_map(|n| {
                    let place = n.rem_euclid(20_871);
                    let start = first + SignedDuration::from_hours(n * 7 * 24);
                    let idle =
                        (9_000..9_040).contains(&place) || start == at("2300-01-01T00:00:00Z");
                    let hours = if idle { 0 } else { 1 + place % 5 };
                    Block::clipped(start, start + SignedDuration::from_hours(hours), lo, hi)
                })
                .collect()
        }

        fn repeats(&self, _at: Timestamp) -> bool {
            false
        }

        fn search_limit(&self) -> SignedDuration {
            self.limit
        }

        fn irregular(&self) -> Range<Timestamp> {
            self.irregular.clone()
        }
    }

    /// The same working time, never skipped.
    struct Walked(Cyclic);

    impl Search for Walked {
        fn working_time(&self, lo: Timestamp, hi: Timestamp) -> Vec<Block> {
            self.0.working_time(lo, hi)
        }

        fn repeats(&self, _at: Timestamp) -> bool {
            false
        }

        fn search_limit(&self) -> SignedDuration {
            self.0.limit
        }

        fn irregular(&self) -> Range<Timestamp> {
            Timestamp::MIN..Timestamp::MAX
        }

        fn cyclic_after(&self, _at: Timestamp) -> SignedDuration {
            SignedDuration::ZERO
        }

        fn cyclic_before(&self, _at: Timestamp) -> SignedDuration {
            SignedDuration::ZERO
        }
    }

    fn at(s: &str) -> Timestamp {
        s.parse().unwrap()
    }

    #[test]
    fn a_gap_longer_than_on_the_way_in_stops_a_skip() {
        let h = SignedDuration::from_hours;
        let entered = Cycle {
            at: at("2400-01-01T00:00:00Z"),
            left: h(10),
            gap: h(1),
        };
        assert_eq!(entered.skip(h(6), h(1), CYCLE * 3), Some((1, h(4))));
        assert_eq!(entered.skip(h(6), h(2), CYCLE * 3), None);
    }

    #[test]
    fn long_walks_skip_whole_cycles() {
        let early = at("1000-01-01T00:00:00Z");
        let late = at("3400-01-01T00:00:00Z");
        // Shorter than a cycle, so that a walk can cross it within one.
        let cyclic = Cyclic::new(at("2200-01-01T00:00:00Z")..at("2301-01-01T00:00:00Z"));
        let walked = Walked(Cyclic::new(Timestamp::MIN..Timestamp::MAX));

        for (a, b) in [
            (early, late),
            (early, at("2200-01-01T00:00:00Z")),
            (at("2400-01-01T00:00:00Z"), late),
            (
                at("2400-01-01T00:00:00Z"),
                at("2400-01-01T00:00:00Z") + CYCLE * 2,
            ),
        ] {
            let time = walked.between(a, b);
            let hour = SignedDuration::from_hours(1);
            assert_eq!(cyclic.between(a, b), time);
            for d in [time - hour, time, time + hour] {
                assert_eq!(cyclic.add(a, d), walked.add(a, d), "{a} + {d:?}");
                assert_eq!(cyclic.sub(b, d), walked.sub(b, d), "{b} - {d:?}");
            }
        }

        let years = |n: u32| n * 53;
        let d = walked.between(early, late);
        for walk in [
            &(|| cyclic.add(early, d).is_ok()) as &dyn Fn() -> bool,
            &|| cyclic.sub(late, d).is_ok(),
            &|| cyclic.between(early, late) == d,
        ] {
            cyclic.reads.set(0);
            assert!(walk());
            assert!(cyclic.reads.get() < years(1_900), "{}", cyclic.reads.get());
        }
    }

    #[test]
    fn a_gap_past_the_search_bound_ends_a_long_walk() {
        let mut cyclic = Cyclic::new(at("1800-01-01T00:00:00Z")..at("2301-01-01T00:00:00Z"));
        cyclic.limit = CHUNK * 39;
        let d = SignedDuration::from_hours(3 * 20_871 * 5);
        for t in ["-005000-01-01T00:00:00Z", "2400-01-01T00:00:00Z"] {
            assert_eq!(cyclic.add(at(t), d), Err(Error::NoWorkingTime));
        }
        for t in ["1700-01-01T00:00:00Z", "9000-01-01T00:00:00Z"] {
            assert_eq!(cyclic.sub(at(t), d), Err(Error::NoWorkingTime));
        }
    }

    /// No working time at all, counting the chunks read.
    struct Idle {
        limit: SignedDuration,
        reads: Cell<i32>,
    }

    impl Search for Idle {
        fn working_time(&self, _lo: Timestamp, _hi: Timestamp) -> Vec<Block> {
            self.reads.set(self.reads.get() + 1);
            Vec::new()
        }

        fn repeats(&self, _at: Timestamp) -> bool {
            false
        }

        fn search_limit(&self) -> SignedDuration {
            self.limit
        }

        fn irregular(&self) -> Range<Timestamp> {
            Timestamp::MIN..Timestamp::MAX
        }
    }

    #[test]
    fn searches_without_working_time_read_no_chunk_past_their_bound() {
        // The bound with the 8,192 dates that a schedule document may hold.
        let idle = Idle {
            limit: Schedule::BASE_SEARCH_LIMIT + CHUNK * 8_192,
            reads: Cell::new(0),
        };
        let t = at("2026-01-05T00:00:00Z");
        let hour = SignedDuration::from_hours(1);
        let searches: [(&str, &dyn Fn()); 6] = [
            ("add", &|| {
                assert_eq!(idle.add(t, hour), Err(Error::NoWorkingTime));
            }),
            ("sub", &|| {
                assert_eq!(idle.sub(t, hour), Err(Error::NoWorkingTime));
            }),
            ("next_period", &|| {
                assert_eq!(idle.next_period(t), Err(Error::NoWorkingTime));
            }),
            ("previous_period", &|| {
                assert_eq!(idle.previous_period(t), Err(Error::NoWorkingTime));
            }),
            ("status", &|| {
                assert_eq!(idle.status(t), Status::Closed { opens_at: None });
            }),
            ("previous_change", &|| {
                assert_eq!(idle.previous_change(t), None);
            }),
        ];
        for (name, search) in searches {
            idle.reads.set(0);
            search();
            // The bound is 8,244 chunks and two days. A few reads are spare for
            // the edges.
            assert!(idle.reads.get() <= 8_250, "{name}: {}", idle.reads.get());
        }
    }
}
