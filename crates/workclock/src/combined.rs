// SPDX-FileCopyrightText: 2026 Karthik P
// SPDX-License-Identifier: MIT

use std::ops::Range;
use std::sync::Arc;

use jiff::{SignedDuration, Timestamp};

use crate::engine::{subtract, union, Block};
use crate::search::{Periods, Search, Source};
use crate::{Error, Schedule, Status};

#[derive(Clone, Copy, Debug)]
enum Operator {
    Intersect,
    Union,
    Minus,
}

#[derive(Clone, Debug)]
enum Step {
    Operand(Arc<Schedule>),
    /// Combines the last two results.
    Combine(Operator),
}

/// Two or more schedules combined by [`Schedule::intersect`],
/// [`Schedule::union`] or [`Schedule::minus`].
///
/// Schedules are combined by instants, so each keeps its own time zones. A
/// combined schedule has the operations of a [`Schedule`] on instants and can
/// be combined again. It has none on dates, such as
/// [`business_days`](Schedule::business_days), because no single schedule's
/// shifts decide its dates. It can have no working time at all, which is not
/// an error: [`between`](Self::between) is then zero.
///
/// # Examples
///
/// ```
/// use jiff::civil::time;
/// use jiff::{SignedDuration, Timestamp};
/// use workclock::{Schedule, Weekdays, WorkDay};
///
/// let office = |zone: &str| {
///     let hours = WorkDay::new(time(9, 0, 0, 0), time(17, 0, 0, 0), Weekdays::MON_TO_FRI);
///     Schedule::builder().time_zone(zone).rule(hours).build()
/// };
/// let both = office("Europe/London")?.intersect(&office("America/New_York")?);
///
/// let friday: Timestamp = "2026-01-09T16:00:00Z".parse()?;
/// let due = both.add(friday, SignedDuration::from_hours(2))?;
/// assert_eq!(due.to_string(), "2026-01-12T15:00:00Z");
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Clone, Debug)]
pub struct CombinedSchedule {
    /// The expression in postfix order. It is flat because evaluating or
    /// dropping a long chain of nested values could overflow the stack.
    steps: Vec<Step>,
    search_limit: SignedDuration,
}

impl CombinedSchedule {
    /// Returns the working time that this combination and `other` share.
    ///
    /// # Examples
    ///
    /// ```
    /// use jiff::{SignedDuration, Timestamp};
    ///
    /// # use jiff::civil::time;
    /// # use workclock::{Schedule, Weekdays, WorkDay};
    /// # let office = |zone: &str| {
    /// #     let hours = WorkDay::new(time(9, 0, 0, 0), time(17, 0, 0, 0), Weekdays::MON_TO_FRI);
    /// #     Schedule::builder().time_zone(zone).rule(hours).build()
    /// # };
    /// // Both open from 14:00 to 17:00 UTC in winter.
    /// let both = office("Europe/London")?.intersect(&office("America/New_York")?);
    /// let all = both.intersect(&office("America/Chicago")?);
    /// let monday: Timestamp = "2026-01-05T00:00:00Z".parse()?;
    /// let tuesday: Timestamp = "2026-01-06T00:00:00Z".parse()?;
    /// assert_eq!(all.between(monday, tuesday), SignedDuration::from_hours(2));
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    #[must_use]
    pub fn intersect(&self, other: impl Into<CombinedSchedule>) -> Self {
        self.combine(&other.into(), Operator::Intersect)
    }

    /// Returns the working time of this combination, of `other` or of both.
    ///
    /// # Examples
    ///
    /// ```
    /// use jiff::{SignedDuration, Timestamp};
    ///
    /// # use jiff::civil::time;
    /// # use workclock::{Schedule, Weekdays, WorkDay};
    /// # let office = |zone: &str| {
    /// #     let hours = WorkDay::new(time(9, 0, 0, 0), time(17, 0, 0, 0), Weekdays::MON_TO_FRI);
    /// #     Schedule::builder().time_zone(zone).rule(hours).build()
    /// # };
    /// // Both open from 14:00 to 17:00 UTC in winter.
    /// let both = office("Europe/London")?.intersect(&office("America/New_York")?);
    /// let covered = both.union(&office("Asia/Kolkata")?);
    /// let monday: Timestamp = "2026-01-05T00:00:00Z".parse()?;
    /// let tuesday: Timestamp = "2026-01-06T00:00:00Z".parse()?;
    /// assert_eq!(covered.between(monday, tuesday), SignedDuration::from_hours(11));
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    #[must_use]
    pub fn union(&self, other: impl Into<CombinedSchedule>) -> Self {
        self.combine(&other.into(), Operator::Union)
    }

    /// Returns the working time of this combination outside that of `other`.
    ///
    /// # Examples
    ///
    /// ```
    /// use jiff::{SignedDuration, Timestamp};
    ///
    /// # use jiff::civil::time;
    /// # use workclock::{Schedule, Weekdays, WorkDay};
    /// # let office = |zone: &str| {
    /// #     let hours = WorkDay::new(time(9, 0, 0, 0), time(17, 0, 0, 0), Weekdays::MON_TO_FRI);
    /// #     Schedule::builder().time_zone(zone).rule(hours).build()
    /// # };
    /// // Both open from 14:00 to 17:00 UTC in winter.
    /// let both = office("Europe/London")?.intersect(&office("America/New_York")?);
    /// let rest = both.minus(&office("America/Chicago")?);
    /// let monday: Timestamp = "2026-01-05T00:00:00Z".parse()?;
    /// let tuesday: Timestamp = "2026-01-06T00:00:00Z".parse()?;
    /// assert_eq!(rest.between(monday, tuesday), SignedDuration::from_hours(1));
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    #[must_use]
    pub fn minus(&self, other: impl Into<CombinedSchedule>) -> Self {
        self.combine(&other.into(), Operator::Minus)
    }

    /// Returns the working time between `a` and `b`, as
    /// [`Schedule::between`] does.
    ///
    /// # Examples
    ///
    /// ```
    /// use jiff::{SignedDuration, Timestamp};
    ///
    /// # use jiff::civil::time;
    /// # use workclock::{Schedule, Weekdays, WorkDay};
    /// # let office = |zone: &str| {
    /// #     let hours = WorkDay::new(time(9, 0, 0, 0), time(17, 0, 0, 0), Weekdays::MON_TO_FRI);
    /// #     Schedule::builder().time_zone(zone).rule(hours).build()
    /// # };
    /// // Both open from 14:00 to 17:00 UTC in winter.
    /// let both = office("Europe/London")?.intersect(&office("America/New_York")?);
    /// let monday: Timestamp = "2026-01-05T00:00:00Z".parse()?;
    /// let tuesday: Timestamp = "2026-01-06T00:00:00Z".parse()?;
    /// assert_eq!(both.between(monday, tuesday), SignedDuration::from_hours(3));
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    #[must_use]
    pub fn between(&self, a: impl Into<Timestamp>, b: impl Into<Timestamp>) -> SignedDuration {
        Search::between(self, a.into(), b.into())
    }

    /// Returns the earliest instant `x` such that the working time between `t`
    /// and `x` is `d`, as [`Schedule::add`] does.
    ///
    /// # Errors
    ///
    /// - [`Error::NoWorkingTime`] if the search crosses 366 days, plus seven
    ///   days per holiday date and per special date of every schedule in the
    ///   combination, without finding working time. An empty combination
    ///   always gives this error, unless `d` is zero.
    /// - [`Error::OutOfRange`] if the result is outside the range of
    ///   [`Timestamp`].
    ///
    /// # Examples
    ///
    /// ```
    /// use jiff::{SignedDuration, Timestamp};
    ///
    /// # use jiff::civil::time;
    /// # use workclock::{Schedule, Weekdays, WorkDay};
    /// # let office = |zone: &str| {
    /// #     let hours = WorkDay::new(time(9, 0, 0, 0), time(17, 0, 0, 0), Weekdays::MON_TO_FRI);
    /// #     Schedule::builder().time_zone(zone).rule(hours).build()
    /// # };
    /// // Both open from 14:00 to 17:00 UTC in winter.
    /// let both = office("Europe/London")?.intersect(&office("America/New_York")?);
    /// let friday: Timestamp = "2026-01-09T16:00:00Z".parse()?;
    /// let due = both.add(friday, SignedDuration::from_hours(2))?;
    /// assert_eq!(due.to_string(), "2026-01-12T15:00:00Z");
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    pub fn add(&self, t: impl Into<Timestamp>, d: SignedDuration) -> Result<Timestamp, Error> {
        Search::add(self, t.into(), d)
    }

    /// Returns the latest instant `x` such that the working time between `x`
    /// and `t` is `d`, as [`Schedule::sub`] does.
    ///
    /// # Errors
    ///
    /// The same as [`add`](Self::add).
    ///
    /// # Examples
    ///
    /// ```
    /// use jiff::{SignedDuration, Timestamp};
    ///
    /// # use jiff::civil::time;
    /// # use workclock::{Schedule, Weekdays, WorkDay};
    /// # let office = |zone: &str| {
    /// #     let hours = WorkDay::new(time(9, 0, 0, 0), time(17, 0, 0, 0), Weekdays::MON_TO_FRI);
    /// #     Schedule::builder().time_zone(zone).rule(hours).build()
    /// # };
    /// // Both open from 14:00 to 17:00 UTC in winter.
    /// let both = office("Europe/London")?.intersect(&office("America/New_York")?);
    /// let monday: Timestamp = "2026-01-12T15:00:00Z".parse()?;
    /// let start = both.sub(monday, SignedDuration::from_hours(2))?;
    /// assert_eq!(start.to_string(), "2026-01-09T16:00:00Z");
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    pub fn sub(&self, t: impl Into<Timestamp>, d: SignedDuration) -> Result<Timestamp, Error> {
        Search::sub(self, t.into(), d)
    }

    /// Returns the period of working time that contains `t`, or the first one
    /// after it, as [`Schedule::next_period`] does.
    ///
    /// # Errors
    ///
    /// The same as [`add`](Self::add).
    ///
    /// # Examples
    ///
    /// ```
    /// use jiff::Timestamp;
    ///
    /// # use jiff::civil::time;
    /// # use workclock::{Schedule, Weekdays, WorkDay};
    /// # let office = |zone: &str| {
    /// #     let hours = WorkDay::new(time(9, 0, 0, 0), time(17, 0, 0, 0), Weekdays::MON_TO_FRI);
    /// #     Schedule::builder().time_zone(zone).rule(hours).build()
    /// # };
    /// // Both open from 14:00 to 17:00 UTC in winter.
    /// let both = office("Europe/London")?.intersect(&office("America/New_York")?);
    /// let saturday: Timestamp = "2026-01-10T00:00:00Z".parse()?;
    /// let period = both.next_period(saturday)?;
    /// assert_eq!(period.start.to_string(), "2026-01-12T14:00:00Z");
    /// assert_eq!(period.end.to_string(), "2026-01-12T17:00:00Z");
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    pub fn next_period(&self, t: impl Into<Timestamp>) -> Result<Range<Timestamp>, Error> {
        Search::next_period(self, t.into())
    }

    /// Returns the period of working time that contains the instant just
    /// before `t`, or the last one before it, as
    /// [`Schedule::previous_period`] does.
    ///
    /// # Errors
    ///
    /// The same as [`add`](Self::add).
    ///
    /// # Examples
    ///
    /// ```
    /// use jiff::Timestamp;
    ///
    /// # use jiff::civil::time;
    /// # use workclock::{Schedule, Weekdays, WorkDay};
    /// # let office = |zone: &str| {
    /// #     let hours = WorkDay::new(time(9, 0, 0, 0), time(17, 0, 0, 0), Weekdays::MON_TO_FRI);
    /// #     Schedule::builder().time_zone(zone).rule(hours).build()
    /// # };
    /// // Both open from 14:00 to 17:00 UTC in winter.
    /// let both = office("Europe/London")?.intersect(&office("America/New_York")?);
    /// let saturday: Timestamp = "2026-01-10T00:00:00Z".parse()?;
    /// let period = both.previous_period(saturday)?;
    /// assert_eq!(period.start.to_string(), "2026-01-09T14:00:00Z");
    /// assert_eq!(period.end.to_string(), "2026-01-09T17:00:00Z");
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    pub fn previous_period(&self, t: impl Into<Timestamp>) -> Result<Range<Timestamp>, Error> {
        Search::previous_period(self, t.into())
    }

    /// Returns whether `t` is working time, as [`Schedule::is_working`] does.
    ///
    /// # Examples
    ///
    /// ```
    /// use jiff::Timestamp;
    ///
    /// # use jiff::civil::time;
    /// # use workclock::{Schedule, Weekdays, WorkDay};
    /// # let office = |zone: &str| {
    /// #     let hours = WorkDay::new(time(9, 0, 0, 0), time(17, 0, 0, 0), Weekdays::MON_TO_FRI);
    /// #     Schedule::builder().time_zone(zone).rule(hours).build()
    /// # };
    /// // Both open from 14:00 to 17:00 UTC in winter.
    /// let both = office("Europe/London")?.intersect(&office("America/New_York")?);
    /// assert!(both.is_working("2026-01-05T14:00:00Z".parse::<Timestamp>()?));
    /// assert!(!both.is_working("2026-01-05T17:00:00Z".parse::<Timestamp>()?));
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    #[must_use]
    pub fn is_working(&self, t: impl Into<Timestamp>) -> bool {
        Search::is_working(self, t.into())
    }

    /// Returns whether `t` is working time, and when that next changes, as
    /// [`Schedule::status`] does.
    ///
    /// # Examples
    ///
    /// ```
    /// use jiff::Timestamp;
    ///
    /// # use jiff::civil::time;
    /// # use workclock::{Schedule, Weekdays, WorkDay};
    /// # let office = |zone: &str| {
    /// #     let hours = WorkDay::new(time(9, 0, 0, 0), time(17, 0, 0, 0), Weekdays::MON_TO_FRI);
    /// #     Schedule::builder().time_zone(zone).rule(hours).build()
    /// # };
    /// // Both open from 14:00 to 17:00 UTC in winter.
    /// let both = office("Europe/London")?.intersect(&office("America/New_York")?);
    /// use workclock::Status;
    ///
    /// let noon: Timestamp = "2026-01-05T12:00:00Z".parse()?;
    /// let opening: Timestamp = "2026-01-05T14:00:00Z".parse()?;
    /// assert_eq!(both.status(noon), Status::Closed { opens_at: Some(opening) });
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    #[must_use]
    pub fn status(&self, t: impl Into<Timestamp>) -> Status {
        Search::status(self, t.into())
    }

    /// Returns the first instant after `t` at which working time starts or
    /// ends, as [`Schedule::next_change`] does. It is `None` if there is none
    /// within the search bound of [`add`](Self::add).
    ///
    /// # Examples
    ///
    /// ```
    /// use jiff::Timestamp;
    ///
    /// # use jiff::civil::time;
    /// # use workclock::{Schedule, Weekdays, WorkDay};
    /// # let office = |zone: &str| {
    /// #     let hours = WorkDay::new(time(9, 0, 0, 0), time(17, 0, 0, 0), Weekdays::MON_TO_FRI);
    /// #     Schedule::builder().time_zone(zone).rule(hours).build()
    /// # };
    /// // Both open from 14:00 to 17:00 UTC in winter.
    /// let both = office("Europe/London")?.intersect(&office("America/New_York")?);
    /// let noon: Timestamp = "2026-01-05T12:00:00Z".parse()?;
    /// let opening: Timestamp = "2026-01-05T14:00:00Z".parse()?;
    /// assert_eq!(both.next_change(noon), Some(opening));
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    #[must_use]
    pub fn next_change(&self, t: impl Into<Timestamp>) -> Option<Timestamp> {
        Search::next_change(self, t.into())
    }

    /// Returns the last instant at or before `t` at which working time started
    /// or ended, as [`Schedule::previous_change`] does.
    ///
    /// # Examples
    ///
    /// ```
    /// use jiff::Timestamp;
    ///
    /// # use jiff::civil::time;
    /// # use workclock::{Schedule, Weekdays, WorkDay};
    /// # let office = |zone: &str| {
    /// #     let hours = WorkDay::new(time(9, 0, 0, 0), time(17, 0, 0, 0), Weekdays::MON_TO_FRI);
    /// #     Schedule::builder().time_zone(zone).rule(hours).build()
    /// # };
    /// // Both open from 14:00 to 17:00 UTC in winter.
    /// let both = office("Europe/London")?.intersect(&office("America/New_York")?);
    /// let saturday: Timestamp = "2026-01-10T00:00:00Z".parse()?;
    /// let closing: Timestamp = "2026-01-09T17:00:00Z".parse()?;
    /// assert_eq!(both.previous_change(saturday), Some(closing));
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    #[must_use]
    pub fn previous_change(&self, t: impl Into<Timestamp>) -> Option<Timestamp> {
        Search::previous_change(self, t.into())
    }

    /// Returns the periods of working time inside `[a, b)`, in order, each
    /// clipped to it, as [`Schedule::periods`] does.
    ///
    /// # Examples
    ///
    /// ```
    /// use jiff::Timestamp;
    ///
    /// # use jiff::civil::time;
    /// # use workclock::{Schedule, Weekdays, WorkDay};
    /// # let office = |zone: &str| {
    /// #     let hours = WorkDay::new(time(9, 0, 0, 0), time(17, 0, 0, 0), Weekdays::MON_TO_FRI);
    /// #     Schedule::builder().time_zone(zone).rule(hours).build()
    /// # };
    /// // Both open from 14:00 to 17:00 UTC in winter.
    /// let both = office("Europe/London")?.intersect(&office("America/New_York")?);
    /// let monday: Timestamp = "2026-01-05T00:00:00Z".parse()?;
    /// let next_monday: Timestamp = "2026-01-12T00:00:00Z".parse()?;
    /// assert_eq!(both.periods(monday, next_monday).count(), 5);
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    pub fn periods(&self, a: impl Into<Timestamp>, b: impl Into<Timestamp>) -> Periods<'_> {
        Periods::new(Source::Combined(self), a.into(), b.into())
    }

    /// The work of reading `dates` local dates, in the units of `Budget`.
    pub(crate) fn work(&self, dates: u64) -> u64 {
        self.steps
            .iter()
            .map(|step| match step {
                Step::Operand(schedule) => schedule.work(dates),
                Step::Combine(_) => 0,
            })
            .sum()
    }

    fn combine(&self, other: &Self, operator: Operator) -> Self {
        let mut steps = Vec::with_capacity(self.steps.len() + other.steps.len() + 1);
        steps.extend_from_slice(&self.steps);
        steps.extend_from_slice(&other.steps);
        steps.push(Step::Combine(operator));
        // Holidays and special dates of either side can hide a week each, so
        // those add up. The 366 days that every bound starts from do not.
        let dates = other.search_limit - Schedule::BASE_SEARCH_LIMIT;
        Self {
            steps,
            search_limit: self.search_limit.saturating_add(dates),
        }
    }
}

impl Search for CombinedSchedule {
    fn working_time(&self, lo: Timestamp, hi: Timestamp) -> Vec<Block> {
        let mut results: Vec<Vec<Block>> = Vec::new();
        for step in &self.steps {
            let result = match step {
                Step::Operand(schedule) => schedule.working_time(lo, hi),
                Step::Combine(operator) => {
                    let right = results.pop().unwrap_or_default();
                    let mut left = results.pop().unwrap_or_default();
                    match operator {
                        Operator::Intersect => subtract(&left, &subtract(&left, &right)),
                        Operator::Union => {
                            left.extend(right);
                            union(&mut left);
                            left
                        }
                        Operator::Minus => subtract(&left, &right),
                    }
                }
            };
            results.push(result);
        }
        results.pop().unwrap_or_default()
    }

    fn repeats(&self, at: Timestamp) -> bool {
        self.steps.iter().all(|step| match step {
            Step::Operand(schedule) => schedule.repeats(at),
            Step::Combine(_) => true,
        })
    }

    fn search_limit(&self) -> SignedDuration {
        self.search_limit
    }

    fn irregular(&self) -> Range<Timestamp> {
        self.steps
            .iter()
            .filter_map(|step| match step {
                Step::Operand(schedule) => Some(schedule.irregular()),
                Step::Combine(_) => None,
            })
            .reduce(|a, b| a.start.min(b.start)..a.end.max(b.end))
            .unwrap_or(Timestamp::MIN..Timestamp::MAX)
    }
}

impl From<Schedule> for CombinedSchedule {
    fn from(schedule: Schedule) -> Self {
        Self {
            search_limit: schedule.search_limit(),
            steps: vec![Step::Operand(Arc::new(schedule))],
        }
    }
}

impl From<&Schedule> for CombinedSchedule {
    fn from(schedule: &Schedule) -> Self {
        schedule.clone().into()
    }
}

impl From<&CombinedSchedule> for CombinedSchedule {
    fn from(schedule: &CombinedSchedule) -> Self {
        schedule.clone()
    }
}
