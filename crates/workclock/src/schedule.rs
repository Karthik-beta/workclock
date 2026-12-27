// SPDX-FileCopyrightText: 2026 Karthik P
// SPDX-License-Identifier: MIT

use std::collections::BTreeSet;
use std::ops::Range;

use jiff::civil::{Date, Time};
use jiff::tz::TimeZone;
use jiff::{SignedDuration, Timestamp, ToSpan};

use crate::engine::{each_date, resolve, subtract, union, Block};
use crate::holiday::HolidayDates;
use crate::metered::Budget;
use crate::search::{Periods, Search, Source, CHUNK};
use crate::special::SpecialShifts;
use crate::workday::Shifts;
use crate::{Break, CombinedSchedule, Error, Roll, Rule, Status, WorkDay};

/// How far blocks resolved for a chunk can reach beyond it: two local dates
/// before it, two after it, and up to a day of UTC offset.
const REACH: SignedDuration = SignedDuration::from_hours(4 * 24);

/// The years in which the time zone database lists offset changes one by one.
/// Before them a zone keeps its first offset, and after them its yearly rule
/// holds, so offsets repeat every 400 years. The first listed change is in the
/// 1830s and the last, Morocco's, in 2087.
const LISTED_CHANGES: Range<Timestamp> =
    Timestamp::constant(-5_364_662_400, 0)..Timestamp::constant(4_102_444_800, 0);

/// Monday 2001-01-01T00:00:00Z, where `build` starts looking for working time.
const BUILD_CHECK_START: Timestamp = Timestamp::constant(978_307_200, 0);

/// Working time defined by rules, evaluated in IANA time zones.
///
/// Working time is the union of every [`WorkDay`] and
/// [`SpecialDay`](crate::SpecialDay) minus every [`Break`] and
/// [`Holidays`](crate::Holidays) date, so the order of rules never matters. A
/// special day replaces the `WorkDay` shifts that start on its dates.
///
/// # Examples
///
/// ```
/// use jiff::civil::{date, time};
/// use workclock::{Break, Holidays, Schedule, Weekdays, WorkDay};
///
/// let schedule = Schedule::builder()
///     .time_zone("America/New_York")
///     .rule(WorkDay::new(time(9, 0, 0, 0), time(17, 0, 0, 0), Weekdays::MON_TO_FRI))
///     .rule(Break::new(time(12, 0, 0, 0), time(13, 0, 0, 0), Weekdays::MON_TO_FRI))
///     .rule(Holidays::new([date(2026, 12, 25)]))
///     .build()?;
/// # Ok::<(), workclock::Error>(())
/// ```
#[derive(Clone, Debug)]
pub struct Schedule {
    /// The builder's time zone, in which dates are read from instants.
    zone: TimeZone,
    work: Vec<Shifts>,
    breaks: Vec<Shifts>,
    holidays: Vec<HolidayDates>,
    special_days: Vec<SpecialShifts>,
    /// The dates of every special day, on which no `WorkDay` shift starts.
    /// They are compared as calendar dates in each `WorkDay`'s own time zone.
    special_dates: BTreeSet<Date>,
    /// The longest stretch without working time that a search crosses before
    /// giving up, and the longest period that `next_period` and
    /// `previous_period` return.
    search_limit: SignedDuration,
    /// The span of the listed offset changes, holidays and special dates.
    irregular: Range<Timestamp>,
}

impl Schedule {
    /// The search bound of a schedule without holidays and special days.
    pub(crate) const BASE_SEARCH_LIMIT: SignedDuration = SignedDuration::from_hours(366 * 24);

    /// Returns a builder for a schedule.
    ///
    /// # Examples
    ///
    /// ```
    /// use jiff::civil::time;
    /// use workclock::{Schedule, Weekdays, WorkDay};
    ///
    /// let schedule = Schedule::builder()
    ///     .rule(WorkDay::new(time(22, 0, 0, 0), time(6, 0, 0, 0), Weekdays::MON_TO_FRI))
    ///     .build()?;
    /// # Ok::<(), workclock::Error>(())
    /// ```
    #[must_use]
    pub fn builder() -> ScheduleBuilder {
        ScheduleBuilder::default()
    }

    /// Returns the working time between `a` and `b`.
    ///
    /// The result is negative when `b` is before `a`, like subtracting two
    /// instants, so `between(a, b) == -between(b, a)`.
    ///
    /// # Examples
    ///
    /// ```
    /// use jiff::civil::time;
    /// use jiff::{SignedDuration, Timestamp};
    /// use workclock::{Schedule, Weekdays, WorkDay};
    ///
    /// let schedule = Schedule::builder()
    ///     .rule(WorkDay::new(time(9, 0, 0, 0), time(17, 0, 0, 0), Weekdays::MON_TO_FRI))
    ///     .build()?;
    /// let friday: Timestamp = "2026-01-09T16:00:00Z".parse()?;
    /// let monday: Timestamp = "2026-01-12T10:00:00Z".parse()?;
    /// assert_eq!(schedule.between(friday, monday), SignedDuration::from_hours(2));
    /// assert_eq!(schedule.between(monday, friday), SignedDuration::from_hours(-2));
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    #[must_use]
    pub fn between(&self, a: impl Into<Timestamp>, b: impl Into<Timestamp>) -> SignedDuration {
        Search::between(self, a.into(), b.into())
    }

    /// Returns the earliest instant `x` such that the working time between `t`
    /// and `x` is `d`.
    ///
    /// The result is `t` itself when `d` is zero, even outside working time.
    /// A result that uses up a period of working time lands on the period's
    /// end, not on the start of the next one. A negative `d` is the same as
    /// [`sub`](Self::sub) with `-d`.
    ///
    /// # Errors
    ///
    /// - [`Error::NoWorkingTime`] if the search crosses 366 days, plus seven
    ///   days per holiday date and per special date, without finding working
    ///   time.
    /// - [`Error::OutOfRange`] if the result is outside the range of
    ///   [`Timestamp`].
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
    /// let monday_night: Timestamp = "2026-01-05T22:00:00Z".parse()?;
    /// let due = schedule.add(monday_night, SignedDuration::from_hours(4))?;
    /// assert_eq!(due.to_string(), "2026-01-06T02:00:00Z");
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    pub fn add(&self, t: impl Into<Timestamp>, d: SignedDuration) -> Result<Timestamp, Error> {
        Search::add(self, t.into(), d)
    }

    /// Returns the latest instant `x` such that the working time between `x`
    /// and `t` is `d`.
    ///
    /// The result is `t` itself when `d` is zero, even outside working time.
    /// A result that uses up a period of working time lands on the period's
    /// start. A negative `d` is the same as [`add`](Self::add) with `-d`.
    ///
    /// # Errors
    ///
    /// - [`Error::NoWorkingTime`] if the search crosses 366 days, plus seven
    ///   days per holiday date and per special date, without finding working
    ///   time.
    /// - [`Error::OutOfRange`] if the result is outside the range of
    ///   [`Timestamp`].
    ///
    /// # Examples
    ///
    /// ```
    /// use jiff::civil::time;
    /// use jiff::{SignedDuration, Timestamp};
    /// use workclock::{Schedule, Weekdays, WorkDay};
    ///
    /// let schedule = Schedule::builder()
    ///     .rule(WorkDay::new(time(9, 0, 0, 0), time(17, 0, 0, 0), Weekdays::MON_TO_FRI))
    ///     .build()?;
    /// let tuesday: Timestamp = "2026-01-06T09:00:00Z".parse()?;
    /// let start = schedule.sub(tuesday, SignedDuration::from_hours(1))?;
    /// assert_eq!(start.to_string(), "2026-01-05T16:00:00Z");
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    pub fn sub(&self, t: impl Into<Timestamp>, d: SignedDuration) -> Result<Timestamp, Error> {
        Search::sub(self, t.into(), d)
    }

    /// Returns the period of working time that contains `t`, or the first one
    /// after it.
    ///
    /// A period is a maximal stretch of working time. If `t` is inside one,
    /// the returned range starts at `t`. A period never runs longer than the
    /// search bound, so round-the-clock schedules end it there.
    ///
    /// # Errors
    ///
    /// The same as [`add`](Self::add): [`Error::NoWorkingTime`] after the
    /// search bound, and [`Error::OutOfRange`] at the end of the range of
    /// [`Timestamp`].
    ///
    /// # Examples
    ///
    /// ```
    /// use jiff::civil::time;
    /// use jiff::Timestamp;
    /// use workclock::{Schedule, Weekdays, WorkDay};
    ///
    /// let schedule = Schedule::builder()
    ///     .rule(WorkDay::new(time(9, 0, 0, 0), time(17, 0, 0, 0), Weekdays::MON_TO_FRI))
    ///     .build()?;
    /// let saturday: Timestamp = "2026-01-10T10:00:00Z".parse()?;
    /// let period = schedule.next_period(saturday)?;
    /// assert_eq!(period.start.to_string(), "2026-01-12T09:00:00Z");
    /// assert_eq!(period.end.to_string(), "2026-01-12T17:00:00Z");
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    pub fn next_period(&self, t: impl Into<Timestamp>) -> Result<Range<Timestamp>, Error> {
        Search::next_period(self, t.into())
    }

    /// Returns the period of working time that contains the instant just
    /// before `t`, or the last one before it.
    ///
    /// A period is a maximal stretch of working time. If `t` is inside one,
    /// the returned range ends at `t`. A period never runs longer than the
    /// search bound, so round-the-clock schedules start it there.
    ///
    /// # Errors
    ///
    /// The same as [`sub`](Self::sub): [`Error::NoWorkingTime`] after the
    /// search bound, and [`Error::OutOfRange`] at the start of the range of
    /// [`Timestamp`].
    ///
    /// # Examples
    ///
    /// ```
    /// use jiff::civil::time;
    /// use jiff::Timestamp;
    /// use workclock::{Schedule, Weekdays, WorkDay};
    ///
    /// let schedule = Schedule::builder()
    ///     .rule(WorkDay::new(time(9, 0, 0, 0), time(17, 0, 0, 0), Weekdays::MON_TO_FRI))
    ///     .build()?;
    /// let saturday: Timestamp = "2026-01-10T10:00:00Z".parse()?;
    /// let period = schedule.previous_period(saturday)?;
    /// assert_eq!(period.start.to_string(), "2026-01-09T09:00:00Z");
    /// assert_eq!(period.end.to_string(), "2026-01-09T17:00:00Z");
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    pub fn previous_period(&self, t: impl Into<Timestamp>) -> Result<Range<Timestamp>, Error> {
        Search::previous_period(self, t.into())
    }

    /// Returns whether `t` is working time.
    ///
    /// Periods are half-open, so a period's start is working time and its end
    /// is not. `is_working(t)` is true exactly when
    /// [`next_period`](Self::next_period) of `t` starts at `t`.
    ///
    /// # Examples
    ///
    /// ```
    /// use jiff::civil::time;
    /// use jiff::Timestamp;
    /// use workclock::{Schedule, Weekdays, WorkDay};
    ///
    /// let schedule = Schedule::builder()
    ///     .rule(WorkDay::new(time(9, 0, 0, 0), time(17, 0, 0, 0), Weekdays::MON_TO_FRI))
    ///     .build()?;
    /// assert!(schedule.is_working("2026-01-05T09:00:00Z".parse::<Timestamp>()?));
    /// assert!(!schedule.is_working("2026-01-05T17:00:00Z".parse::<Timestamp>()?));
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    #[must_use]
    pub fn is_working(&self, t: impl Into<Timestamp>) -> bool {
        Search::is_working(self, t.into())
    }

    /// Returns whether `t` is working time, and when that next changes.
    ///
    /// The status is open when [`is_working`](Self::is_working) is true, and
    /// the instant it carries is [`next_change`](Self::next_change).
    ///
    /// # Examples
    ///
    /// ```
    /// use jiff::civil::time;
    /// use jiff::Timestamp;
    /// use workclock::{Schedule, Status, Weekdays, WorkDay};
    ///
    /// let schedule = Schedule::builder()
    ///     .rule(WorkDay::new(time(9, 0, 0, 0), time(17, 0, 0, 0), Weekdays::MON_TO_FRI))
    ///     .build()?;
    /// let friday_evening: Timestamp = "2026-01-09T17:00:00Z".parse()?;
    /// let monday_morning: Timestamp = "2026-01-12T09:00:00Z".parse()?;
    /// assert_eq!(
    ///     schedule.status(friday_evening),
    ///     Status::Closed { opens_at: Some(monday_morning) }
    /// );
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    #[must_use]
    pub fn status(&self, t: impl Into<Timestamp>) -> Status {
        Search::status(self, t.into())
    }

    /// Returns the first instant after `t` at which working time starts or
    /// ends.
    ///
    /// Returns `None` if there is none within the search bound: 366 days,
    /// plus seven days per holiday date and per special date. The end of the
    /// range of [`Timestamp`] is not a change.
    ///
    /// # Examples
    ///
    /// ```
    /// use jiff::civil::time;
    /// use jiff::Timestamp;
    /// use workclock::{Schedule, Weekdays, WorkDay};
    ///
    /// let schedule = Schedule::builder()
    ///     .rule(WorkDay::new(time(9, 0, 0, 0), time(17, 0, 0, 0), Weekdays::MON_TO_FRI))
    ///     .build()?;
    /// let opening: Timestamp = "2026-01-05T09:00:00Z".parse()?;
    /// let closing: Timestamp = "2026-01-05T17:00:00Z".parse()?;
    /// assert_eq!(schedule.next_change(opening), Some(closing));
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    #[must_use]
    pub fn next_change(&self, t: impl Into<Timestamp>) -> Option<Timestamp> {
        Search::next_change(self, t.into())
    }

    /// Returns the last instant at or before `t` at which working time
    /// started or ended.
    ///
    /// That is `t` itself if a period starts or ends there. Returns `None` if
    /// there is none within the search bound, as for
    /// [`next_change`](Self::next_change). The ends of the range of
    /// [`Timestamp`] are not changes.
    ///
    /// # Examples
    ///
    /// ```
    /// use jiff::civil::time;
    /// use jiff::Timestamp;
    /// use workclock::{Schedule, Weekdays, WorkDay};
    ///
    /// let schedule = Schedule::builder()
    ///     .rule(WorkDay::new(time(9, 0, 0, 0), time(17, 0, 0, 0), Weekdays::MON_TO_FRI))
    ///     .build()?;
    /// let saturday: Timestamp = "2026-01-10T10:00:00Z".parse()?;
    /// let friday_evening: Timestamp = "2026-01-09T17:00:00Z".parse()?;
    /// assert_eq!(schedule.previous_change(saturday), Some(friday_evening));
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    #[must_use]
    pub fn previous_change(&self, t: impl Into<Timestamp>) -> Option<Timestamp> {
        Search::previous_change(self, t.into())
    }

    /// Returns the periods of working time inside `[a, b)`, in order, each
    /// clipped to it.
    ///
    /// A period is a maximal stretch of working time, as in
    /// [`next_period`](Self::next_period), so an overnight shift is one period
    /// across midnight and breaks and holidays split periods. A period that
    /// contains `a` starts at `a`, and one that runs past `b` ends at `b`.
    /// There are no periods when `b` is at or before `a`.
    ///
    /// The periods are produced lazily, a week of the range at a time. Unlike
    /// `next_period`, this never fails: the range bounds the search, so a
    /// range without working time has no periods, and a period is never cut
    /// at the search bound.
    ///
    /// # Examples
    ///
    /// ```
    /// use jiff::civil::time;
    /// use jiff::Timestamp;
    /// use workclock::{Break, Schedule, Weekdays, WorkDay};
    ///
    /// let schedule = Schedule::builder()
    ///     .rule(WorkDay::new(time(9, 0, 0, 0), time(17, 0, 0, 0), Weekdays::MON_TO_FRI))
    ///     .rule(Break::new(time(12, 0, 0, 0), time(13, 0, 0, 0), Weekdays::MON_TO_FRI))
    ///     .build()?;
    /// let monday: Timestamp = "2026-01-05T00:00:00Z".parse()?;
    /// let tuesday: Timestamp = "2026-01-06T00:00:00Z".parse()?;
    /// let periods: Vec<String> = schedule
    ///     .periods(monday, tuesday)
    ///     .map(|p| format!("{}/{}", p.start, p.end))
    ///     .collect();
    /// assert_eq!(
    ///     periods,
    ///     [
    ///         "2026-01-05T09:00:00Z/2026-01-05T12:00:00Z",
    ///         "2026-01-05T13:00:00Z/2026-01-05T17:00:00Z",
    ///     ]
    /// );
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    pub fn periods(&self, a: impl Into<Timestamp>, b: impl Into<Timestamp>) -> Periods<'_> {
        Periods::new(Source::Schedule(self), a.into(), b.into())
    }

    /// Returns the working time that this schedule and `other` share.
    ///
    /// They are combined by instants, so each keeps its own time zones. A
    /// [`CombinedSchedule`] has the operations on instants, and not those on
    /// dates.
    ///
    /// # Examples
    ///
    /// ```
    /// use jiff::civil::time;
    /// use jiff::{SignedDuration, Timestamp};
    /// use workclock::{Schedule, Weekdays, WorkDay};
    ///
    /// let london = Schedule::builder()
    ///     .time_zone("Europe/London")
    ///     .rule(WorkDay::new(time(9, 0, 0, 0), time(17, 0, 0, 0), Weekdays::MON_TO_FRI))
    ///     .build()?;
    /// let new_york = Schedule::builder()
    ///     .time_zone("America/New_York")
    ///     .rule(WorkDay::new(time(9, 0, 0, 0), time(17, 0, 0, 0), Weekdays::MON_TO_FRI))
    ///     .build()?;
    /// let monday: Timestamp = "2026-01-05T00:00:00Z".parse()?;
    /// let tuesday: Timestamp = "2026-01-06T00:00:00Z".parse()?;
    /// let both = london.intersect(&new_york);
    /// assert_eq!(both.between(monday, tuesday), SignedDuration::from_hours(3));
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    #[must_use]
    pub fn intersect(&self, other: impl Into<CombinedSchedule>) -> CombinedSchedule {
        CombinedSchedule::from(self).intersect(other)
    }

    /// Returns the working time of this schedule, of `other` or of both, as
    /// [`intersect`](Self::intersect) does for the time they share.
    ///
    /// # Examples
    ///
    /// ```
    /// use jiff::civil::time;
    /// use jiff::{SignedDuration, Timestamp};
    /// use workclock::{Schedule, Weekdays, WorkDay};
    ///
    /// let london = Schedule::builder()
    ///     .time_zone("Europe/London")
    ///     .rule(WorkDay::new(time(9, 0, 0, 0), time(17, 0, 0, 0), Weekdays::MON_TO_FRI))
    ///     .build()?;
    /// let new_york = Schedule::builder()
    ///     .time_zone("America/New_York")
    ///     .rule(WorkDay::new(time(9, 0, 0, 0), time(17, 0, 0, 0), Weekdays::MON_TO_FRI))
    ///     .build()?;
    /// let monday: Timestamp = "2026-01-05T00:00:00Z".parse()?;
    /// let tuesday: Timestamp = "2026-01-06T00:00:00Z".parse()?;
    /// let either = london.union(&new_york);
    /// assert_eq!(either.between(monday, tuesday), SignedDuration::from_hours(13));
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    #[must_use]
    pub fn union(&self, other: impl Into<CombinedSchedule>) -> CombinedSchedule {
        CombinedSchedule::from(self).union(other)
    }

    /// Returns the working time of this schedule outside that of `other`, as
    /// [`intersect`](Self::intersect) does for the time they share.
    ///
    /// # Examples
    ///
    /// ```
    /// use jiff::civil::time;
    /// use jiff::{SignedDuration, Timestamp};
    /// use workclock::{Schedule, Weekdays, WorkDay};
    ///
    /// let service = Schedule::builder()
    ///     .rule(WorkDay::new(time(0, 0, 0, 0), time(0, 0, 0, 0), Weekdays::ALL))
    ///     .build()?;
    /// let maintenance = Schedule::builder()
    ///     .rule(WorkDay::new(time(2, 0, 0, 0), time(4, 0, 0, 0), Weekdays::ALL))
    ///     .build()?;
    /// let monday: Timestamp = "2026-01-05T00:00:00Z".parse()?;
    /// let tuesday: Timestamp = "2026-01-06T00:00:00Z".parse()?;
    /// let available = service.minus(&maintenance);
    /// assert_eq!(available.between(monday, tuesday), SignedDuration::from_hours(22));
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    #[must_use]
    pub fn minus(&self, other: impl Into<CombinedSchedule>) -> CombinedSchedule {
        CombinedSchedule::from(self).minus(other)
    }

    /// Returns the working time of the shifts whose date is `date`, minus
    /// breaks and holidays, as periods in order.
    ///
    /// A [`WorkDay`] shift's date is the local date it starts on in its own
    /// rule's time zone, unless that date is a special date; a
    /// [`SpecialDay`](crate::SpecialDay) block's date is its special date.
    /// The periods are not clipped to `date`, so an overnight shift runs into
    /// the next date, and time worked by shifts of two dates belongs to both.
    /// Periods that overlap or touch are merged.
    ///
    /// # Examples
    ///
    /// ```
    /// use jiff::civil::{date, time};
    /// use workclock::{Schedule, Weekdays, WorkDay};
    ///
    /// let schedule = Schedule::builder()
    ///     .rule(WorkDay::new(time(22, 0, 0, 0), time(6, 0, 0, 0), Weekdays::MON_TO_FRI))
    ///     .build()?;
    /// let friday = schedule.hours_on(date(2026, 1, 9));
    /// assert_eq!(friday.len(), 1);
    /// assert_eq!(friday[0].start.to_string(), "2026-01-09T22:00:00Z");
    /// assert_eq!(friday[0].end.to_string(), "2026-01-10T06:00:00Z");
    /// assert!(schedule.hours_on(date(2026, 1, 10)).is_empty());
    /// # Ok::<(), workclock::Error>(())
    /// ```
    #[must_use]
    pub fn hours_on(&self, date: Date) -> Vec<Range<Timestamp>> {
        self.date_time(date)
            .into_iter()
            .map(|block| block.start..block.end)
            .collect()
    }

    /// Returns whether `date` is a business day: whether
    /// [`hours_on`](Self::hours_on) has any working time for it.
    ///
    /// # Examples
    ///
    /// ```
    /// use jiff::civil::{date, time};
    /// use workclock::{Holidays, Schedule, Weekdays, WorkDay};
    ///
    /// let schedule = Schedule::builder()
    ///     .rule(WorkDay::new(time(9, 0, 0, 0), time(17, 0, 0, 0), Weekdays::MON_TO_FRI))
    ///     .rule(Holidays::new([date(2026, 1, 7)]))
    ///     .build()?;
    /// assert!(schedule.is_business_day(date(2026, 1, 6)));
    /// assert!(!schedule.is_business_day(date(2026, 1, 7)));
    /// assert!(!schedule.is_business_day(date(2026, 1, 10)));
    /// # Ok::<(), workclock::Error>(())
    /// ```
    #[must_use]
    pub fn is_business_day(&self, date: Date) -> bool {
        !self.date_time(date).is_empty()
    }

    /// Returns the number of business days from `a` up to but not including
    /// `b`.
    ///
    /// The result is negative when `b` is before `a`, so
    /// `business_days(a, b) == -business_days(b, a)` and counts over
    /// consecutive ranges add up. The range bounds the work, so this never
    /// fails.
    ///
    /// # Examples
    ///
    /// ```
    /// use jiff::civil::{date, time};
    /// use workclock::{Schedule, Weekdays, WorkDay};
    ///
    /// let schedule = Schedule::builder()
    ///     .rule(WorkDay::new(time(9, 0, 0, 0), time(17, 0, 0, 0), Weekdays::MON_TO_FRI))
    ///     .build()?;
    /// let (thursday, sunday) = (date(2026, 1, 8), date(2026, 1, 11));
    /// assert_eq!(schedule.business_days(thursday, sunday), 2);
    /// assert_eq!(schedule.business_days(sunday, thursday), -2);
    /// # Ok::<(), workclock::Error>(())
    /// ```
    #[must_use]
    pub fn business_days(&self, a: Date, b: Date) -> i64 {
        self.business_days_within(a, b, None)
    }

    /// `business_days`, which means nothing if it spends the budget.
    pub(crate) fn business_days_within(&self, a: Date, b: Date, budget: Option<&Budget>) -> i64 {
        if b < a {
            return -self.business_days_within(b, a, budget);
        }
        let mut total = 0;
        let mut previous: Option<i64> = None;
        let mut start = a;
        while start < b && !budget.is_some_and(Budget::is_spent) {
            let week_end = start.checked_add(7.days()).ok().filter(|end| *end <= b);
            let end = week_end.unwrap_or(b);
            let count = match previous {
                Some(count) if week_end.is_some() && self.dates_repeat(start, budget) => count,
                _ => self.count_business_days(start, end, budget),
            };
            total += count;
            previous = week_end.map(|_| count);
            start = end;
        }
        total
    }

    /// Returns the `n`th business day after `date`, or before it when `n` is
    /// negative; with `n == 0`, returns `date` adjusted by `roll`.
    ///
    /// `date` itself is never counted when `n != 0`, so starting on a weekend
    /// gives the same result as starting on the Friday before it. `roll`
    /// applies only when `n == 0`. For a business day `a`,
    /// `business_days(a, add_business_days(a, n, roll)?) == n`.
    ///
    /// # Errors
    ///
    /// - [`Error::NoWorkingTime`] if the search crosses more dates than the
    ///   search bound (366, plus seven per holiday date and per special date)
    ///   without finding a business day.
    /// - [`Error::OutOfRange`] if the result is outside the range of
    ///   [`Date`].
    ///
    /// # Examples
    ///
    /// ```
    /// use jiff::civil::{date, time};
    /// use workclock::{Roll, Schedule, Weekdays, WorkDay};
    ///
    /// let schedule = Schedule::builder()
    ///     .rule(WorkDay::new(time(9, 0, 0, 0), time(17, 0, 0, 0), Weekdays::MON_TO_FRI))
    ///     .build()?;
    /// let friday = date(2026, 1, 9);
    /// assert_eq!(schedule.add_business_days(friday, 1, Roll::Following)?, date(2026, 1, 12));
    /// assert_eq!(schedule.add_business_days(friday, -5, Roll::Following)?, date(2026, 1, 2));
    /// let saturday = date(2026, 1, 10);
    /// assert_eq!(schedule.add_business_days(saturday, 0, Roll::Preceding)?, friday);
    /// # Ok::<(), workclock::Error>(())
    /// ```
    pub fn add_business_days(&self, date: Date, n: i64, roll: Roll) -> Result<Date, Error> {
        self.add_business_days_within(date, n, roll, None)
    }

    /// `add_business_days`, which means nothing if it spends the budget.
    pub(crate) fn add_business_days_within(
        &self,
        date: Date,
        n: i64,
        roll: Roll,
        budget: Option<&Budget>,
    ) -> Result<Date, Error> {
        if n != 0 {
            return self.advance(date, n, budget);
        }
        let following = || {
            if self.is_business_day_within(date, budget) {
                Ok(date)
            } else {
                self.advance(date, 1, budget)
            }
        };
        let preceding = || {
            if self.is_business_day_within(date, budget) {
                Ok(date)
            } else {
                self.advance(date, -1, budget)
            }
        };
        // A modified roll tries the other side when the first fails or leaves
        // the month, and keeps the first result if the other side has none.
        let same_month = |d: &Date| (d.year(), d.month()) == (date.year(), date.month());
        let modified =
            |first: Result<Date, Error>, other: &dyn Fn() -> Result<Date, Error>| match first {
                Ok(d) if same_month(&d) => Ok(d),
                _ => other().or_else(|e| first.or(Err(e))),
            };
        match roll {
            Roll::Following => following(),
            Roll::Preceding => preceding(),
            Roll::ModifiedFollowing => modified(following(), &preceding),
            Roll::ModifiedPreceding => modified(preceding(), &following),
        }
    }

    /// Returns the business day that `t` counts towards.
    ///
    /// This reads `t`'s local date and time in the schedule's time zone, the
    /// one set with [`ScheduleBuilder::time_zone`]. With a `cutoff`, an
    /// instant at or after that time counts towards the next date. The date
    /// is then rolled forward to a business day, as
    /// [`add_business_days`](Self::add_business_days) does with `n == 0` and
    /// [`Roll::Following`].
    ///
    /// # Errors
    ///
    /// The same as [`add_business_days`](Self::add_business_days):
    /// [`Error::NoWorkingTime`] after the search bound, and
    /// [`Error::OutOfRange`] after the last date of [`Date`].
    ///
    /// # Examples
    ///
    /// ```
    /// use jiff::civil::{date, time};
    /// use jiff::Timestamp;
    /// use workclock::{Schedule, Weekdays, WorkDay};
    ///
    /// let schedule = Schedule::builder()
    ///     .time_zone("America/New_York")
    ///     .rule(WorkDay::new(time(9, 0, 0, 0), time(17, 0, 0, 0), Weekdays::MON_TO_FRI))
    ///     .build()?;
    /// let friday_evening: Timestamp = "2026-01-09T21:00:00Z".parse()?;
    /// let cutoff = Some(time(15, 0, 0, 0));
    /// assert_eq!(schedule.business_date_of(friday_evening, None)?, date(2026, 1, 9));
    /// assert_eq!(schedule.business_date_of(friday_evening, cutoff)?, date(2026, 1, 12));
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    pub fn business_date_of(
        &self,
        t: impl Into<Timestamp>,
        cutoff: Option<Time>,
    ) -> Result<Date, Error> {
        self.business_date_of_within(t.into(), cutoff, None)
    }

    /// `business_date_of`, which means nothing if it spends the budget.
    pub(crate) fn business_date_of_within(
        &self,
        t: Timestamp,
        cutoff: Option<Time>,
        budget: Option<&Budget>,
    ) -> Result<Date, Error> {
        let local = self.zone.to_datetime(t);
        let date = match cutoff {
            Some(cutoff) if local.time() >= cutoff => {
                local.date().tomorrow().map_err(|_| Error::OutOfRange)?
            }
            _ => local.date(),
        };
        self.add_business_days_within(date, 0, Roll::Following, budget)
    }

    /// The work of reading `dates` local dates, in the units of `Budget`. The
    /// shifts and breaks are read on each date. Holidays and special days are
    /// looked up at once, and a document holds few of their dates.
    pub(crate) fn work(&self, dates: u64) -> u64 {
        let daily = (self.work.len() + self.breaks.len()) as u64;
        let looked_up = (self.holidays.len() + self.special_days.len()) as u64;
        daily * dates + looked_up
    }

    /// Whether `date` is a business day, or false once the budget is spent.
    fn is_business_day_within(&self, date: Date, budget: Option<&Budget>) -> bool {
        // Breaks are read on about five dates around the shifts of `date`.
        let work = || self.work(1) + 4 * self.breaks.len() as u64;
        budget.is_none_or(|budget| budget.charge(work())) && self.is_business_day(date)
    }

    /// Whether no special date falls near `[lo, hi)` in the zone of its rule.
    /// The window is wider than any difference between time zones, so this
    /// also covers the `WorkDay` shifts that those dates replace.
    fn no_special_date_near(&self, lo: Timestamp, hi: Timestamp) -> bool {
        self.special_days.iter().all(|rule| rule.none_near(lo, hi))
    }

    /// `add_business_days` for `n != 0`. Whole weeks that repeat the week
    /// before are skipped, as in `Search::forward`.
    fn advance(&self, date: Date, n: i64, budget: Option<&Budget>) -> Result<Date, Error> {
        let back = n < 0;
        let step = |d: Date| if back { d.yesterday() } else { d.tomorrow() };
        let week = (if back { -7 } else { 7 }).days();
        let limit = self.search_limit.as_hours() / 24;
        let mut left = n.unsigned_abs();
        // Consecutive dates without a business day, up to `current`.
        let mut idle = 0;
        // The last whole week walked: its business days, and its idle dates
        // at the end.
        let mut previous: Option<(u64, i64)> = None;
        let mut current = date;
        loop {
            if let Some((count, edge)) = previous {
                if left > count && self.dates_repeat(current, budget) {
                    if let Ok(next) = current.checked_add(week) {
                        left -= count;
                        idle = edge;
                        current = next;
                        continue;
                    }
                }
            }
            let mut count = 0;
            for _ in 0..7 {
                current = step(current).map_err(|_| Error::OutOfRange)?;
                if self.is_business_day_within(current, budget) {
                    left -= 1;
                    if left == 0 {
                        return Ok(current);
                    }
                    count += 1;
                    idle = 0;
                } else {
                    idle += 1;
                    if idle > limit {
                        return Err(Error::NoWorkingTime);
                    }
                }
            }
            previous = (count > 0).then_some((count, idle));
        }
    }

    /// The number of business days in `[a, b)`, one date at a time.
    fn count_business_days(&self, a: Date, b: Date, budget: Option<&Budget>) -> i64 {
        let Ok(last) = b.yesterday() else { return 0 };
        let days = each_date(a..=last).filter(|&d| self.is_business_day_within(d, budget));
        days.fold(0, |count, _| count + 1)
    }

    /// Whether the dates of the weeks either side of `date` are business days
    /// alike, a week apart. Their shifts all lie within `repeats`'s window
    /// around 00:00 UTC on `date`.
    fn dates_repeat(&self, date: Date, budget: Option<&Budget>) -> bool {
        budget.is_none_or(|budget| budget.charge(self.work(1)))
            && self.repeats(resolve(date, Time::midnight(), &TimeZone::UTC))
    }

    /// The working time of the shifts whose date is `date`, sorted and merged.
    fn date_time(&self, date: Date) -> Vec<Block> {
        let mut on: Vec<Block> = self
            .work
            .iter()
            .filter_map(|rule| rule.shift_on(date, &self.special_dates))
            .chain(
                self.special_days
                    .iter()
                    .filter_map(|rule| rule.block_on(date)),
            )
            .collect();
        union(&mut on);
        let (Some(first), Some(last)) = (on.first(), on.last()) else {
            return on;
        };
        let (lo, hi) = (first.start, last.end);
        let mut off = Vec::new();
        for rule in &self.breaks {
            rule.blocks(lo, hi, &mut off);
        }
        for rule in &self.holidays {
            rule.blocks(lo, hi, &mut off);
        }
        union(&mut off);
        subtract(&on, &off)
    }
}

impl Search for Schedule {
    /// Working time inside `[lo, hi)`, sorted and merged.
    fn working_time(&self, lo: Timestamp, hi: Timestamp) -> Vec<Block> {
        let mut on = Vec::new();
        for rule in &self.work {
            rule.blocks_except(lo, hi, &self.special_dates, &mut on);
        }
        for rule in &self.special_days {
            rule.blocks(lo, hi, &mut on);
        }
        union(&mut on);
        if on.is_empty() {
            return on;
        }
        let mut off = Vec::new();
        for rule in &self.breaks {
            rule.blocks(lo, hi, &mut off);
        }
        for rule in &self.holidays {
            rule.blocks(lo, hi, &mut off);
        }
        union(&mut off);
        subtract(&on, &off)
    }

    /// Whether the chunks either side of `at` hold the same working time, a
    /// week apart: no rule's time zone changes offset, and no holiday or
    /// special date falls, anywhere the blocks of either chunk can reach.
    fn repeats(&self, at: Timestamp) -> bool {
        let (Ok(start), Ok(end)) = (at.checked_sub(CHUNK + REACH), at.checked_add(CHUNK + REACH))
        else {
            return false;
        };
        self.work
            .iter()
            .chain(&self.breaks)
            .all(|rule| rule.steady(start, end))
            && self.holidays.iter().all(|rule| rule.none_near(start, end))
            && self.no_special_date_near(start, end)
    }

    fn search_limit(&self) -> SignedDuration {
        self.search_limit
    }

    fn irregular(&self) -> Range<Timestamp> {
        self.irregular.clone()
    }
}

/// Builder for a [`Schedule`].
///
/// # Examples
///
/// ```
/// use jiff::civil::time;
/// use workclock::{Schedule, Weekdays, WorkDay};
///
/// let builder = Schedule::builder()
///     .time_zone("Asia/Kolkata")
///     .rule(WorkDay::new(time(9, 30, 0, 0), time(18, 0, 0, 0), Weekdays::MON_TO_FRI));
/// let schedule = builder.build()?;
/// # Ok::<(), workclock::Error>(())
/// ```
#[derive(Clone, Debug, Default)]
pub struct ScheduleBuilder {
    zone: Option<String>,
    rules: Vec<Rule>,
}

impl ScheduleBuilder {
    /// Sets the IANA time zone for rules that do not set their own. The
    /// default is `UTC`.
    ///
    /// # Examples
    ///
    /// ```
    /// use jiff::civil::time;
    /// use workclock::{Schedule, Weekdays, WorkDay};
    ///
    /// let schedule = Schedule::builder()
    ///     .time_zone("Europe/London")
    ///     .rule(WorkDay::new(time(9, 0, 0, 0), time(17, 0, 0, 0), Weekdays::MON_TO_FRI))
    ///     .build()?;
    /// # Ok::<(), workclock::Error>(())
    /// ```
    #[must_use]
    pub fn time_zone(mut self, name: impl Into<String>) -> Self {
        self.zone = Some(name.into());
        self
    }

    /// Adds a rule.
    ///
    /// # Examples
    ///
    /// ```
    /// use jiff::civil::{date, time};
    /// use workclock::{Holidays, Schedule, Weekdays, WorkDay};
    ///
    /// let schedule = Schedule::builder()
    ///     .rule(WorkDay::new(time(9, 0, 0, 0), time(17, 0, 0, 0), Weekdays::MON_TO_FRI))
    ///     .rule(Holidays::new([date(2026, 1, 1)]))
    ///     .build()?;
    /// # Ok::<(), workclock::Error>(())
    /// ```
    #[must_use]
    pub fn rule(mut self, rule: impl Into<Rule>) -> Self {
        self.rules.push(rule.into());
        self
    }

    /// Builds the schedule.
    ///
    /// # Errors
    ///
    /// - [`Error::UnknownZone`] if a time zone name is not in the IANA time
    ///   zone database.
    /// - [`Error::NoWorkingTime`] if the working hours minus the breaks are
    ///   empty over the two weeks from Monday 2001-01-01, UTC. Holidays and
    ///   special days are not part of this check because there are finitely
    ///   many of them, so special days alone do not make a schedule.
    ///
    /// # Examples
    ///
    /// ```
    /// use jiff::civil::time;
    /// use workclock::{Break, Error, Schedule, Weekdays, WorkDay};
    ///
    /// let all_break = Schedule::builder()
    ///     .rule(WorkDay::new(time(9, 0, 0, 0), time(17, 0, 0, 0), Weekdays::MON_TO_FRI))
    ///     .rule(Break::new(time(9, 0, 0, 0), time(17, 0, 0, 0), Weekdays::MON_TO_FRI))
    ///     .build();
    /// assert_eq!(all_break.unwrap_err(), Error::NoWorkingTime);
    /// ```
    pub fn build(self) -> Result<Schedule, Error> {
        let default = match &self.zone {
            Some(name) => lookup(name)?,
            None => TimeZone::UTC,
        };
        let zone = |name: &Option<String>| match name {
            Some(name) => lookup(name),
            None => Ok(default.clone()),
        };
        let mut schedule = Schedule {
            zone: default.clone(),
            work: Vec::new(),
            breaks: Vec::new(),
            holidays: Vec::new(),
            special_days: Vec::new(),
            special_dates: BTreeSet::new(),
            search_limit: SignedDuration::ZERO,
            irregular: LISTED_CHANGES,
        };
        let mut holidays = Vec::new();
        let mut special_days = Vec::new();
        for rule in self.rules {
            match rule {
                Rule::WorkDay(WorkDay(hours)) => {
                    schedule.work.push(hours.resolve(zone(&hours.zone)?));
                }
                Rule::Break(Break(hours)) => {
                    schedule.breaks.push(hours.resolve(zone(&hours.zone)?));
                }
                Rule::Holidays(rule) => {
                    let tz = zone(&rule.zone)?;
                    holidays.push(rule.resolve(tz));
                }
                Rule::SpecialDay(rule) => {
                    let tz = zone(&rule.zone)?;
                    special_days.push(rule.resolve(tz));
                }
            }
        }

        // Holidays and special days are added after the check so that they
        // do not count.
        let check_end = BUILD_CHECK_START + SignedDuration::from_hours(14 * 24);
        if schedule
            .working_time(BUILD_CHECK_START, check_end)
            .is_empty()
        {
            return Err(Error::NoWorkingTime);
        }
        schedule.holidays = holidays;
        schedule.special_dates = special_days
            .iter()
            .flat_map(|rule| rule.dates().iter().copied())
            .collect();
        schedule.special_days = special_days;

        // Without holidays and special days, a schedule in one zone repeats
        // every week, apart from the odd week whose working time a DST change
        // skips. A holiday removes one day of calendar time, and a special
        // date replaces the shifts of one date with blocks that end within two
        // dates, so each can hide one week's working time and lengthen a gap
        // by a week.
        let holiday_dates: usize = schedule
            .holidays
            .iter()
            .map(|rule| rule.dates().len())
            .sum();
        let dates = holiday_dates + schedule.special_dates.len();
        schedule.search_limit = i32::try_from(dates)
            .ok()
            .and_then(|n| {
                SignedDuration::from_hours(7 * 24)
                    .checked_mul(n)?
                    .checked_add(Schedule::BASE_SEARCH_LIMIT)
            })
            .unwrap_or(SignedDuration::MAX);

        let sets = schedule.holidays.iter().map(HolidayDates::dates);
        for dates in sets.chain([&schedule.special_dates]) {
            let (Some(&first), Some(&last)) = (dates.first(), dates.last()) else {
                continue;
            };
            let utc = |date| resolve(date, Time::midnight(), &TimeZone::UTC);
            let start = utc(first).checked_sub(REACH).unwrap_or(Timestamp::MIN);
            let end = utc(last).checked_add(REACH).unwrap_or(Timestamp::MAX);
            schedule.irregular =
                schedule.irregular.start.min(start)..schedule.irregular.end.max(end);
        }
        Ok(schedule)
    }
}

fn lookup(name: &str) -> Result<TimeZone, Error> {
    TimeZone::get(name).map_err(|_| Error::UnknownZone {
        name: name.to_owned(),
    })
}

#[cfg(test)]
mod tests {
    use jiff::civil::{date, time, Date, Time, Weekday};
    use jiff::tz::TimeZone;
    use jiff::{SignedDuration, Timestamp, ToSpan, ZonedDateTime};

    use super::{lookup, Schedule, BUILD_CHECK_START, LISTED_CHANGES};
    use crate::search::{Search, CHUNK, CYCLE};
    use crate::{Break, Error, Holidays, Roll, Rule, SpecialDay, Status, Weekdays, WorkDay};

    fn office() -> WorkDay {
        WorkDay::new(time(9, 0, 0, 0), time(17, 0, 0, 0), Weekdays::MON_TO_FRI)
    }

    fn night() -> WorkDay {
        WorkDay::new(time(22, 0, 0, 0), time(6, 0, 0, 0), Weekdays::MON_TO_FRI)
    }

    fn working(schedule: &Schedule, lo: &str, hi: &str) -> Vec<String> {
        let (lo, hi): (Timestamp, Timestamp) = (lo.parse().unwrap(), hi.parse().unwrap());
        schedule
            .working_time(lo, hi)
            .into_iter()
            .map(|b| format!("{}/{}", b.start, b.end))
            .collect()
    }

    fn between(schedule: &Schedule, a: &str, b: &str) -> SignedDuration {
        let (a, b): (Timestamp, Timestamp) = (a.parse().unwrap(), b.parse().unwrap());
        schedule.between(a, b)
    }

    fn h(hours: i64) -> SignedDuration {
        SignedDuration::from_hours(hours)
    }

    #[test]
    fn week_reuse_checks_for_offset_changes_beyond_the_chunks() {
        let schedule = Schedule::builder()
            .time_zone("America/New_York")
            .rule(office())
            .build()
            .unwrap();

        // The spring transition is two days before the earlier chunk.
        assert!(!schedule.repeats(at("2026-03-17T07:00:00Z")));
        assert!(schedule.repeats(at("2026-03-29T07:00:00Z")));
    }

    #[test]
    fn offsets_repeat_every_cycle_outside_the_listed_changes() {
        let changes = |tz: &TimeZone, from: Timestamp| {
            tz.following(from)
                .take_while(|change| {
                    change.timestamp() < from + SignedDuration::from_hours(800 * 24)
                })
                .map(|change| (change.timestamp().duration_since(from), change.offset()))
                .collect::<Vec<_>>()
        };
        let end = LISTED_CHANGES.end;
        for name in jiff::tz::db().available() {
            let tz = lookup(name.as_str()).unwrap();
            let first = tz.following(Timestamp::MIN).next();
            assert!(
                first.is_none_or(|change| change.timestamp() >= LISTED_CHANGES.start),
                "{name} changes before 1800"
            );
            assert_eq!(tz.to_offset(end), tz.to_offset(end + CYCLE), "{name}");
            assert_eq!(changes(&tz, end), changes(&tz, end + CYCLE), "{name}");
        }
    }

    #[test]
    fn long_walks_see_dates_outside_the_listed_changes() {
        let mondays = |rule: Rule| {
            Schedule::builder()
                .rule(WorkDay::new(
                    time(9, 0, 0, 0),
                    time(17, 0, 0, 0),
                    [Weekday::Monday].into_iter().collect(),
                ))
                .rule(rule)
                .build()
                .unwrap()
        };
        let weeks = 20_871;
        for (day, a) in [
            (date(2700, 1, 1), "2300-01-01T00:00:00Z"),
            (date(1500, 1, 1), "1100-01-01T00:00:00Z"),
        ] {
            assert_eq!(day.weekday(), Weekday::Monday);
            let a = at(a);
            let b = a + CYCLE * 2;
            for (rule, hours) in [
                (Rule::from(Holidays::new([day])), 0),
                (Rule::from(special(9, 10, [day])), 1),
            ] {
                let schedule = mondays(rule);
                let total = h(2 * weeks * 8 - 8 + hours);
                assert_eq!(schedule.between(a, b), total, "{day}");
                let last = b - h(6 * 24 + 7);
                assert_eq!(schedule.add(a, total).unwrap(), last, "{day}");
                let both = schedule.union(schedule.clone());
                assert_eq!(both.between(a, b), total, "{day} combined");
            }
        }
    }

    #[test]
    fn between_is_signed_and_zero_on_equal_instants() {
        // B1, B4, B5
        let schedule = Schedule::builder().rule(office()).build().unwrap();
        let (ten, noon) = ("2026-01-05T10:00:00Z", "2026-01-05T12:00:00Z");
        assert_eq!(between(&schedule, ten, noon), h(2));
        assert_eq!(between(&schedule, noon, ten), h(-2));
        assert_eq!(between(&schedule, ten, ten), h(0));
    }

    #[test]
    fn the_ends_of_the_range_are_not_changes() {
        let days = Weekdays::ALL;
        let always = WorkDay::new(Time::midnight(), Time::midnight(), days);
        let always = Schedule::builder().rule(always).build().unwrap();
        for t in [Timestamp::MIN, Timestamp::MIN + h(1), Timestamp::MAX - h(1)] {
            assert_eq!(always.status(t), Status::Open { closes_at: None });
            assert_eq!(always.previous_change(t), None);
        }
        let closed = Status::Closed { opens_at: None };
        assert_eq!(always.status(Timestamp::MAX), closed);
        assert_eq!(always.previous_change(Timestamp::MAX), None);

        let office = Schedule::builder().rule(office()).build().unwrap();
        assert_eq!(office.status(Timestamp::MAX), closed);
        assert_eq!(office.previous_change(Timestamp::MIN), None);
    }

    #[test]
    fn between_counts_overnight_shifts_and_breaks() {
        // O1, K1, K2
        let nights = Schedule::builder().rule(night()).build().unwrap();
        let lunch = Break::new(time(12, 0, 0, 0), time(13, 0, 0, 0), Weekdays::MON_TO_FRI);
        let office = Schedule::builder()
            .rule(office())
            .rule(lunch)
            .build()
            .unwrap();
        assert_eq!(
            between(&nights, "2026-01-05T22:00:00Z", "2026-01-06T06:00:00Z"),
            h(8)
        );
        assert_eq!(
            between(&office, "2026-01-05T09:00:00Z", "2026-01-05T17:00:00Z"),
            h(7)
        );
        assert_eq!(
            between(&office, "2026-01-05T12:30:00Z", "2026-01-05T14:00:00Z"),
            h(1)
        );
    }

    #[test]
    fn between_spans_many_chunks_and_accepts_zoned_instants() {
        let schedule = Schedule::builder()
            .time_zone("Europe/London")
            .rule(office())
            .build()
            .unwrap();
        let a = "2026-01-05T00:00[Europe/London]"
            .parse::<ZonedDateTime>()
            .unwrap();
        let b = "2027-01-04T00:00[Europe/London]"
            .parse::<ZonedDateTime>()
            .unwrap();
        assert_eq!(
            schedule.between(&a, &b),
            SignedDuration::from_hours(52 * 40)
        );
    }

    #[test]
    fn long_walks_reach_the_first_day_where_a_shift_from_the_day_before_is_missing() {
        let overnight = daily("America/New_York", time(22, 0, 0, 0), time(21, 30, 0, 0));
        let gaps = daily("UTC", Time::midnight(), Time::midnight()).minus(overnight.clone());
        let minutes = SignedDuration::from_mins;

        let (a, b) = (Timestamp::MIN, Timestamp::MIN + CYCLE * 2);
        let halves = overnight.between(a, a + CYCLE) + overnight.between(a + CYCLE, b);
        assert_eq!(overnight.between(a, b), halves);

        // Three cycles after the first week of the walk back end inside the
        // stretch that the missing shift would have covered.
        let a = Timestamp::MIN + minutes(20);
        let t = Timestamp::MIN + CYCLE * 3 + CHUNK + minutes(10);
        let d = gaps.between(a, a + CYCLE) + gaps.between(a + CYCLE, t);
        assert_eq!(gaps.sub(t, d).unwrap(), a);
    }

    #[test]
    fn long_walks_reach_the_last_day_where_a_shift_outlasts_the_range() {
        let schedule = daily("Pacific/Kiritimati", time(10, 0, 0, 0), time(9, 30, 0, 0));
        let (a, b) = (Timestamp::MAX - CYCLE * 2, Timestamp::MAX);
        let halves = schedule.between(a, a + CYCLE) + schedule.between(a + CYCLE, b);
        assert_eq!(schedule.between(a, b), halves);
        let last_shift = b - SignedDuration::from_mins(90)..b;
        assert_eq!(
            schedule.between(last_shift.start, b),
            SignedDuration::from_mins(90)
        );
    }

    fn daily(zone: &str, start: Time, end: Time) -> Schedule {
        Schedule::builder()
            .time_zone(zone)
            .rule(WorkDay::new(start, end, Weekdays::ALL))
            .build()
            .unwrap()
    }

    #[test]
    fn between_reaches_the_ends_of_jiff_range() {
        let schedule = Schedule::builder()
            .rule(WorkDay::new(
                Time::midnight(),
                Time::midnight(),
                Weekdays::ALL,
            ))
            .build()
            .unwrap();
        let month = SignedDuration::from_hours(30 * 24);
        let first = Timestamp::MIN.checked_add(month).unwrap();
        let last = Timestamp::MAX.checked_sub(month).unwrap();
        assert_eq!(schedule.between(Timestamp::MIN, first), month);
        assert_eq!(schedule.between(last, Timestamp::MAX), month);
    }

    fn at(s: &str) -> Timestamp {
        s.parse().unwrap()
    }

    #[test]
    fn is_working_and_periods_reach_the_ends_of_jiff_range() {
        let schedule = Schedule::builder()
            .rule(WorkDay::new(
                Time::midnight(),
                Time::midnight(),
                Weekdays::ALL,
            ))
            .build()
            .unwrap();
        assert!(schedule.is_working(Timestamp::MIN));
        assert!(!schedule.is_working(Timestamp::MAX));
        let month = SignedDuration::from_hours(30 * 24);
        let last = Timestamp::MAX.checked_sub(month).unwrap();
        let periods: Vec<_> = schedule.periods(last, Timestamp::MAX).collect();
        assert_eq!(periods, [last..Timestamp::MAX]);
        let first = Timestamp::MIN.checked_add(month).unwrap();
        let periods: Vec<_> = schedule.periods(Timestamp::MIN, first).collect();
        assert_eq!(periods, [Timestamp::MIN..first]);
    }

    #[test]
    fn periods_is_empty_for_reversed_ranges_and_stays_exhausted() {
        let schedule = Schedule::builder().rule(office()).build().unwrap();
        let (mon, wed) = (at("2026-01-05T00:00:00Z"), at("2026-01-07T00:00:00Z"));
        assert_eq!(schedule.periods(wed, mon).count(), 0);
        let mut periods = schedule.periods(mon, wed);
        assert_eq!(periods.by_ref().count(), 2);
        assert_eq!(periods.next(), None);
    }

    #[test]
    fn zero_returns_the_input_even_outside_working_time() {
        // A5, A8, A11
        let lunch = Break::new(time(12, 0, 0, 0), time(13, 0, 0, 0), Weekdays::MON_TO_FRI);
        let schedule = Schedule::builder()
            .rule(office())
            .rule(lunch)
            .build()
            .unwrap();
        for t in ["2026-01-10T10:00:00Z", "2026-01-05T12:30:00Z"] {
            assert_eq!(schedule.add(at(t), h(0)), Ok(at(t)));
            assert_eq!(schedule.sub(at(t), h(0)), Ok(at(t)));
        }
    }

    #[test]
    fn add_and_sub_land_on_block_edges() {
        // A2, A3, A7, A9, O3
        let schedule = Schedule::builder().rule(office()).build().unwrap();
        let nights = Schedule::builder().rule(night()).build().unwrap();
        assert_eq!(
            schedule.add(at("2026-01-05T16:00:00Z"), h(1)),
            Ok(at("2026-01-05T17:00:00Z"))
        );
        assert_eq!(
            schedule.add(at("2026-01-05T17:00:00Z"), h(1)),
            Ok(at("2026-01-06T10:00:00Z"))
        );
        assert_eq!(
            schedule.sub(at("2026-01-06T09:00:00Z"), h(1)),
            Ok(at("2026-01-05T16:00:00Z"))
        );
        assert_eq!(
            schedule.sub(at("2026-01-12T10:00:00Z"), h(1)),
            Ok(at("2026-01-12T09:00:00Z"))
        );
        assert_eq!(
            nights.sub(at("2026-01-06T06:00:00Z"), h(4)),
            Ok(at("2026-01-06T02:00:00Z"))
        );
    }

    #[test]
    fn a_week_that_holds_exactly_the_rest_is_walked_not_skipped() {
        // Chunks start at t, so each holds exactly 40 hours. The third one
        // holds what is left and must end on its last block, not past it.
        let schedule = Schedule::builder().rule(office()).build().unwrap();
        assert_eq!(
            schedule.add(at("2026-01-05T09:00:00Z"), h(120)),
            Ok(at("2026-01-23T17:00:00Z"))
        );
        assert_eq!(
            schedule.sub(at("2026-01-23T17:00:00Z"), h(120)),
            Ok(at("2026-01-05T09:00:00Z"))
        );
    }

    #[test]
    fn negative_durations_go_the_other_way() {
        // A6
        let schedule = Schedule::builder().rule(office()).build().unwrap();
        let t = at("2026-01-05T10:00:00Z");
        assert_eq!(schedule.add(t, h(-2)), Ok(at("2026-01-02T16:00:00Z")));
        assert_eq!(schedule.sub(t, h(-2)), schedule.add(t, h(2)));
        assert_eq!(schedule.add(t, SignedDuration::MIN), Err(Error::OutOfRange));
        assert_eq!(schedule.sub(t, SignedDuration::MIN), Err(Error::OutOfRange));
    }

    #[test]
    fn results_past_the_ends_of_jiff_range_are_errors() {
        let schedule = Schedule::builder()
            .rule(WorkDay::new(
                Time::midnight(),
                Time::midnight(),
                Weekdays::ALL,
            ))
            .build()
            .unwrap();
        let near_start = Timestamp::MIN.checked_add(h(1)).unwrap();
        let near_end = Timestamp::MAX.checked_sub(h(1)).unwrap();
        assert_eq!(schedule.sub(near_start, h(1)), Ok(Timestamp::MIN));
        assert_eq!(schedule.sub(near_start, h(2)), Err(Error::OutOfRange));
        assert_eq!(schedule.add(near_end, h(2)), Err(Error::OutOfRange));
    }

    #[test]
    fn search_gives_up_after_a_year_without_working_time() {
        // In January 2001 Sao Paulo is on summer time (UTC-2), so the break
        // misses the shift by an hour and the schedule builds. Brazil dropped
        // summer time in 2019; since then the break covers the whole shift.
        let schedule = Schedule::builder()
            .rule(
                WorkDay::new(time(9, 0, 0, 0), time(10, 0, 0, 0), Weekdays::ALL)
                    .time_zone("Etc/GMT+3"),
            )
            .rule(
                Break::new(time(9, 0, 0, 0), time(10, 0, 0, 0), Weekdays::ALL)
                    .time_zone("America/Sao_Paulo"),
            )
            .build()
            .unwrap();
        let t = at("2021-01-01T00:00:00Z");
        assert_eq!(schedule.add(t, h(1)), Err(Error::NoWorkingTime));
        assert_eq!(schedule.sub(t, h(1)), Err(Error::NoWorkingTime));
    }

    #[test]
    fn holidays_extend_the_search_bound() {
        // E4: ten years of holidays push the next working hour to 2035.
        let ten_years = Holidays::new(
            std::iter::successors(Some(date(2026, 1, 1)), |d| d.tomorrow().ok())
                .take_while(|d| *d <= date(2035, 12, 29)),
        );
        let schedule = Schedule::builder()
            .rule(office())
            .rule(ten_years)
            .build()
            .unwrap();
        assert_eq!(
            schedule.add(at("2026-01-01T00:00:00Z"), h(1)),
            Ok(at("2035-12-31T10:00:00Z"))
        );
    }

    #[test]
    fn periods_start_or_end_at_t_inside_working_time() {
        let schedule = Schedule::builder().rule(office()).build().unwrap();
        let t = at("2026-01-05T10:00:00Z");
        assert_eq!(schedule.next_period(t), Ok(t..at("2026-01-05T17:00:00Z")));
        assert_eq!(
            schedule.previous_period(t),
            Ok(at("2026-01-05T09:00:00Z")..t)
        );
    }

    #[test]
    fn periods_skip_the_one_that_ends_or_starts_at_t() {
        let schedule = Schedule::builder().rule(office()).build().unwrap();
        assert_eq!(
            schedule.next_period(at("2026-01-05T17:00:00Z")),
            Ok(at("2026-01-06T09:00:00Z")..at("2026-01-06T17:00:00Z"))
        );
        assert_eq!(
            schedule.previous_period(at("2026-01-06T09:00:00Z")),
            Ok(at("2026-01-05T09:00:00Z")..at("2026-01-05T17:00:00Z"))
        );
    }

    #[test]
    fn periods_span_chunk_edges() {
        // Round-the-clock work with holidays three weeks apart: each period is
        // 20 days long, so it spans several 7-day chunks.
        let all_week = WorkDay::new(Time::midnight(), Time::midnight(), Weekdays::ALL);
        let schedule = Schedule::builder()
            .rule(all_week)
            .rule(Holidays::new([date(2026, 1, 4), date(2026, 1, 25)]))
            .build()
            .unwrap();
        let period = at("2026-01-05T00:00:00Z")..at("2026-01-25T00:00:00Z");
        for hour in [0, 1, 170, 300, 479] {
            let t = period.start + h(hour);
            assert_eq!(schedule.next_period(t), Ok(t..period.end));
            let t = period.end - h(hour);
            assert_eq!(schedule.previous_period(t), Ok(period.start..t));
        }
    }

    #[test]
    fn round_the_clock_periods_stop_at_the_search_bound() {
        let all_day = WorkDay::new(Time::midnight(), Time::midnight(), Weekdays::ALL);
        let always = Schedule::builder().rule(all_day).build().unwrap();
        let t = at("2026-01-05T10:00:00Z");
        let year = h(366 * 24);
        assert_eq!(always.next_period(t), Ok(t..t + year));
        assert_eq!(always.previous_period(t), Ok(t - year..t));
    }

    #[test]
    fn periods_that_end_just_past_the_search_bound_stop_at_it() {
        // One holiday makes the bound 373 days. Each period below runs one to
        // four days past it and ends inside the chunk in which it crosses it.
        let all_day = WorkDay::new(Time::midnight(), Time::midnight(), Weekdays::ALL);
        let bound = h(373 * 24);
        let start = at("2026-01-05T00:00:00Z");
        for days in [374, 375, 377] {
            let holiday = start + h(days * 24);
            let schedule = Schedule::builder()
                .rule(all_day.clone())
                .rule(Holidays::new([holiday
                    .to_zoned_datetime(TimeZone::UTC)
                    .date()]))
                .build()
                .unwrap();
            assert_eq!(
                schedule.next_period(start),
                Ok(start..start + bound),
                "{days}"
            );
            let end = holiday + h((days + 1) * 24);
            assert_eq!(
                schedule.previous_period(end),
                Ok(end - bound..end),
                "{days}"
            );
        }
    }

    #[test]
    fn a_period_exactly_as_long_as_the_search_bound_has_changes_at_both_ends() {
        // One holiday makes the bound 373 days.
        let all_day = WorkDay::new(Time::midnight(), Time::midnight(), Weekdays::ALL);
        let schedule = Schedule::builder()
            .rule(all_day)
            .rule(Holidays::new([date(2026, 1, 5)]))
            .build()
            .unwrap();
        let (bound, tick) = (h(373 * 24), SignedDuration::from_nanos(1));
        let closes = at("2026-01-05T00:00:00Z");
        let opens = at("2026-01-06T00:00:00Z");

        let open = |closes_at| Status::Open { closes_at };
        assert_eq!(schedule.status(closes - bound), open(Some(closes)));
        assert_eq!(schedule.status(closes - bound - tick), open(None));
        assert_eq!(schedule.previous_change(opens + bound), Some(opens));
        assert_eq!(schedule.previous_change(opens + bound + tick), None);
    }

    #[test]
    fn periods_report_the_search_bound_and_range_ends() {
        let all_day = WorkDay::new(Time::midnight(), Time::midnight(), Weekdays::ALL);
        let always = Schedule::builder().rule(all_day).build().unwrap();
        let last = Timestamp::MAX.checked_sub(h(1)).unwrap();
        assert_eq!(always.next_period(last), Ok(last..Timestamp::MAX));
        let first = Timestamp::MIN.checked_add(h(1)).unwrap();
        assert_eq!(always.previous_period(first), Ok(Timestamp::MIN..first));
        assert_eq!(always.next_period(Timestamp::MAX), Err(Error::OutOfRange));
        assert_eq!(
            always.previous_period(Timestamp::MIN),
            Err(Error::OutOfRange)
        );

        let schedule = Schedule::builder()
            .rule(
                WorkDay::new(time(9, 0, 0, 0), time(10, 0, 0, 0), Weekdays::ALL)
                    .time_zone("Etc/GMT+3"),
            )
            .rule(
                Break::new(time(9, 0, 0, 0), time(10, 0, 0, 0), Weekdays::ALL)
                    .time_zone("America/Sao_Paulo"),
            )
            .build()
            .unwrap();
        let t = at("2021-01-01T00:00:00Z");
        assert_eq!(schedule.next_period(t), Err(Error::NoWorkingTime));
        assert_eq!(schedule.previous_period(t), Err(Error::NoWorkingTime));
    }

    #[test]
    fn check_window_starts_on_monday_2001_01_01() {
        assert_eq!(BUILD_CHECK_START.to_string(), "2001-01-01T00:00:00Z");
        assert_eq!(
            BUILD_CHECK_START.to_zoned_datetime(TimeZone::UTC).weekday(),
            Weekday::Monday
        );
    }

    #[test]
    fn needs_working_time_outside_breaks() {
        // E1, E2, E3
        let no_days = WorkDay::new(time(9, 0, 0, 0), time(17, 0, 0, 0), Weekdays::EMPTY);
        let all_day_break = Break::new(time(9, 0, 0, 0), time(17, 0, 0, 0), Weekdays::MON_TO_FRI);
        for builder in [
            Schedule::builder(),
            Schedule::builder().rule(no_days),
            Schedule::builder().rule(office()).rule(all_day_break),
        ] {
            assert_eq!(builder.build().unwrap_err(), Error::NoWorkingTime);
        }
    }

    #[test]
    fn holidays_do_not_count_against_the_build_check() {
        let every_date_in_2001 = Holidays::new(
            std::iter::successors(Some(date(2001, 1, 1)), |d| d.tomorrow().ok())
                .take_while(|d| d.year() == 2001),
        );
        assert!(Schedule::builder()
            .rule(office())
            .rule(every_date_in_2001)
            .build()
            .is_ok());
    }

    #[test]
    fn unknown_zones_are_reported_by_name() {
        // E6
        let in_schedule = Schedule::builder()
            .time_zone("Mars/Olympus_Mons")
            .rule(office())
            .build();
        let in_rule = Schedule::builder()
            .rule(office().time_zone("Mars/Olympus_Mons"))
            .build();
        let in_holidays = Schedule::builder()
            .rule(office())
            .rule(Holidays::new([]).time_zone("Mars/Olympus_Mons"))
            .build();
        let in_special_day = Schedule::builder()
            .rule(office())
            .rule(
                SpecialDay::new(time(8, 0, 0, 0), time(12, 0, 0, 0), [])
                    .time_zone("Mars/Olympus_Mons"),
            )
            .build();
        for result in [in_schedule, in_rule, in_holidays, in_special_day] {
            assert_eq!(
                result.unwrap_err(),
                Error::UnknownZone {
                    name: "Mars/Olympus_Mons".into()
                }
            );
        }
    }

    #[test]
    fn overlapping_rules_count_once() {
        // U1
        let late = WorkDay::new(time(13, 0, 0, 0), time(20, 0, 0, 0), Weekdays::MON_TO_FRI);
        let schedule = Schedule::builder()
            .rule(office())
            .rule(late)
            .build()
            .unwrap();
        assert_eq!(
            working(&schedule, "2026-01-05T00:00:00Z", "2026-01-06T00:00:00Z"),
            ["2026-01-05T09:00:00Z/2026-01-05T20:00:00Z"]
        );
    }

    #[test]
    fn holiday_removes_calendar_time_from_overnight_shifts() {
        // HO1, HO2
        let schedule = Schedule::builder()
            .rule(night())
            .rule(Holidays::new([date(2026, 1, 6)]))
            .build()
            .unwrap();
        assert_eq!(
            working(&schedule, "2026-01-05T00:00:00Z", "2026-01-07T12:00:00Z"),
            [
                "2026-01-05T22:00:00Z/2026-01-06T00:00:00Z",
                "2026-01-07T00:00:00Z/2026-01-07T06:00:00Z",
            ]
        );
    }

    #[test]
    fn rules_default_to_the_schedule_zone() {
        // Z3 and Z4: a Los Angeles office with a holiday in its own zone or in UTC.
        let holiday = || Holidays::new([date(2026, 1, 26)]);
        let local = Schedule::builder()
            .time_zone("America/Los_Angeles")
            .rule(office())
            .rule(holiday())
            .build()
            .unwrap();
        let utc = Schedule::builder()
            .time_zone("America/Los_Angeles")
            .rule(office())
            .rule(holiday().time_zone("UTC"))
            .build()
            .unwrap();
        let monday = ("2026-01-26T17:00:00Z", "2026-01-27T01:00:00Z");
        assert_eq!(working(&local, monday.0, monday.1), Vec::<String>::new());
        assert_eq!(
            working(&utc, monday.0, monday.1),
            ["2026-01-27T00:00:00Z/2026-01-27T01:00:00Z"]
        );
    }

    fn special(start: i8, end: i8, dates: impl IntoIterator<Item = Date>) -> SpecialDay {
        SpecialDay::new(time(start, 0, 0, 0), time(end, 0, 0, 0), dates)
    }

    fn wednesday() -> Date {
        date(2026, 1, 7)
    }

    #[test]
    fn special_day_replaces_the_shift_on_its_date() {
        // S1, S2, S3
        let schedule = Schedule::builder()
            .rule(office())
            .rule(special(8, 12, [wednesday()]))
            .build()
            .unwrap();
        assert_eq!(
            working(&schedule, "2026-01-07T00:00:00Z", "2026-01-08T00:00:00Z"),
            ["2026-01-07T08:00:00Z/2026-01-07T12:00:00Z"]
        );
        assert_eq!(
            schedule.add(at("2026-01-06T16:00:00Z"), h(2)),
            Ok(at("2026-01-07T09:00:00Z"))
        );
        assert_eq!(
            schedule.sub(at("2026-01-08T10:00:00Z"), h(2)),
            Ok(at("2026-01-07T11:00:00Z"))
        );
    }

    #[test]
    fn special_day_on_a_weekend_adds_working_time() {
        // S4, S5
        let schedule = Schedule::builder()
            .rule(office())
            .rule(special(10, 14, [date(2026, 1, 10)]))
            .build()
            .unwrap();
        assert_eq!(
            between(&schedule, "2026-01-09T16:00:00Z", "2026-01-12T10:00:00Z"),
            h(6)
        );
        assert_eq!(
            schedule.add(at("2026-01-09T17:00:00Z"), h(2)),
            Ok(at("2026-01-10T12:00:00Z"))
        );
    }

    #[test]
    fn special_night_keeps_the_shift_from_the_night_before() {
        // S6, S7, S8
        let schedule = Schedule::builder()
            .rule(night())
            .rule(special(22, 2, [date(2026, 1, 6)]))
            .build()
            .unwrap();
        assert_eq!(
            working(&schedule, "2026-01-05T12:00:00Z", "2026-01-07T12:00:00Z"),
            [
                "2026-01-05T22:00:00Z/2026-01-06T06:00:00Z",
                "2026-01-06T22:00:00Z/2026-01-07T02:00:00Z",
            ]
        );
        assert_eq!(
            between(&schedule, "2026-01-06T22:00:00Z", "2026-01-07T06:00:00Z"),
            h(4)
        );
        assert_eq!(
            schedule.add(at("2026-01-06T05:00:00Z"), h(2)),
            Ok(at("2026-01-06T23:00:00Z"))
        );
    }

    #[test]
    fn breaks_apply_inside_special_hours() {
        // S9, S10
        let lunch = Break::new(time(12, 0, 0, 0), time(13, 0, 0, 0), Weekdays::MON_TO_FRI);
        let schedule = Schedule::builder()
            .rule(office())
            .rule(lunch)
            .rule(special(8, 14, [wednesday()]))
            .build()
            .unwrap();
        assert_eq!(
            between(&schedule, "2026-01-07T00:00:00Z", "2026-01-08T00:00:00Z"),
            h(5)
        );
        assert_eq!(
            schedule.next_period(at("2026-01-07T12:30:00Z")),
            Ok(at("2026-01-07T13:00:00Z")..at("2026-01-07T14:00:00Z"))
        );
    }

    #[test]
    fn a_holiday_that_is_also_a_special_day_is_not_worked() {
        // S11, S12
        let schedule = Schedule::builder()
            .rule(office())
            .rule(Holidays::new([wednesday()]))
            .rule(special(8, 12, [wednesday()]))
            .build()
            .unwrap();
        assert_eq!(
            between(&schedule, "2026-01-07T00:00:00Z", "2026-01-08T00:00:00Z"),
            h(0)
        );
        assert_eq!(
            schedule.add(at("2026-01-06T16:00:00Z"), h(2)),
            Ok(at("2026-01-08T10:00:00Z"))
        );
    }

    #[test]
    fn special_days_on_one_date_add_up() {
        // S13, S14, S15
        let schedule = Schedule::builder()
            .rule(special(14, 18, [wednesday()]))
            .rule(office())
            .rule(special(8, 12, [wednesday()]))
            .build()
            .unwrap();
        assert_eq!(
            between(&schedule, "2026-01-07T00:00:00Z", "2026-01-08T00:00:00Z"),
            h(8)
        );
        assert_eq!(
            schedule.next_period(at("2026-01-07T12:00:00Z")),
            Ok(at("2026-01-07T14:00:00Z")..at("2026-01-07T18:00:00Z"))
        );
        assert_eq!(
            schedule.previous_period(at("2026-01-07T14:00:00Z")),
            Ok(at("2026-01-07T08:00:00Z")..at("2026-01-07T12:00:00Z"))
        );
    }

    #[test]
    fn special_days_on_dst_changes_are_shorter_or_longer() {
        // S16, S17
        let schedule = Schedule::builder()
            .time_zone("America/New_York")
            .rule(office())
            .rule(special(1, 5, [date(2026, 3, 8), date(2026, 11, 1)]))
            .build()
            .unwrap();
        assert_eq!(
            between(&schedule, "2026-03-08T05:00:00Z", "2026-03-09T04:00:00Z"),
            h(3)
        );
        assert_eq!(
            between(&schedule, "2026-11-01T04:00:00Z", "2026-11-02T05:00:00Z"),
            h(5)
        );
    }

    #[test]
    fn special_dates_are_calendar_dates_in_each_workday_zone() {
        // S18: Kolkata's Wednesday shift starts on Tuesday in New York.
        let schedule = Schedule::builder()
            .time_zone("Asia/Kolkata")
            .rule(office())
            .rule(special(10, 12, [wednesday()]).time_zone("America/New_York"))
            .build()
            .unwrap();
        assert_eq!(
            working(&schedule, "2026-01-06T00:00:00Z", "2026-01-09T00:00:00Z"),
            [
                "2026-01-06T03:30:00Z/2026-01-06T11:30:00Z",
                "2026-01-07T15:00:00Z/2026-01-07T17:00:00Z",
                "2026-01-08T03:30:00Z/2026-01-08T11:30:00Z",
            ]
        );
    }

    #[test]
    fn special_dates_replace_the_shifts_of_every_workday() {
        let schedule = Schedule::builder()
            .rule(office())
            .rule(office().time_zone("Asia/Kolkata"))
            .rule(special(10, 11, [wednesday()]))
            .build()
            .unwrap();
        assert_eq!(
            working(&schedule, "2026-01-07T00:00:00Z", "2026-01-08T00:00:00Z"),
            ["2026-01-07T10:00:00Z/2026-01-07T11:00:00Z"]
        );
    }

    #[test]
    fn special_days_do_not_count_against_the_build_check() {
        // S19, and the shifts special days replace are not missed either.
        let alone = Schedule::builder()
            .rule(special(8, 12, [wednesday()]))
            .build();
        assert_eq!(alone.unwrap_err(), Error::NoWorkingTime);

        let every_day = Weekdays::ALL;
        let lunch_only = special(
            12,
            13,
            std::iter::successors(Some(date(2001, 1, 1)), |d| d.tomorrow().ok())
                .take_while(|d| d.year() == 2001),
        );
        assert!(Schedule::builder()
            .rule(WorkDay::new(time(9, 0, 0, 0), time(17, 0, 0, 0), every_day))
            .rule(Break::new(time(12, 0, 0, 0), time(13, 0, 0, 0), every_day))
            .rule(lunch_only)
            .build()
            .is_ok());
    }

    #[test]
    fn special_dates_extend_the_search_bound() {
        // S20, S21: every special Monday falls inside the break.
        let mondays: Weekdays = [Weekday::Monday].into_iter().collect();
        let special_mondays =
            std::iter::successors(Some(date(2026, 1, 12)), |d| d.checked_add(1.week()).ok())
                .take_while(|d| *d <= date(2027, 3, 15));
        let schedule = Schedule::builder()
            .rule(WorkDay::new(time(9, 0, 0, 0), time(17, 0, 0, 0), mondays))
            .rule(Break::new(time(12, 0, 0, 0), time(13, 0, 0, 0), mondays))
            .rule(special(12, 13, special_mondays))
            .build()
            .unwrap();
        assert_eq!(schedule.search_limit, h((366 + 7 * 62) * 24));
        assert_eq!(
            schedule.add(at("2026-01-06T00:00:00Z"), h(1)),
            Ok(at("2027-03-22T10:00:00Z"))
        );
        assert_eq!(
            schedule.sub(at("2027-03-22T09:00:00Z"), h(1)),
            Ok(at("2026-01-05T16:00:00Z"))
        );
    }

    #[test]
    fn each_special_date_counts_once_towards_the_search_bound() {
        let schedule = Schedule::builder()
            .rule(office())
            .rule(special(8, 12, [wednesday(), date(2026, 1, 8)]))
            .rule(special(14, 18, [wednesday()]).time_zone("Asia/Kolkata"))
            .rule(special(8, 12, []))
            .build()
            .unwrap();
        assert_eq!(schedule.search_limit, h((366 + 7 * 2) * 24));
    }

    #[test]
    fn holidays_and_special_dates_each_extend_the_search_bound() {
        let schedule = Schedule::builder()
            .rule(office())
            .rule(Holidays::new([
                date(2026, 1, 7),
                date(2026, 1, 8),
                date(2026, 1, 9),
            ]))
            .rule(special(8, 12, [date(2026, 1, 8), date(2026, 1, 10)]))
            .rule(special(14, 18, [date(2026, 1, 10), date(2026, 1, 11)]))
            .build()
            .unwrap();
        assert_eq!(schedule.search_limit, h((366 + 7 * 3 + 7 * 3) * 24));
    }

    #[test]
    fn a_special_day_on_the_last_date_runs_to_the_end_of_the_range() {
        // 9999-12-31 is a Friday, so the special hours replace a WorkDay shift.
        let schedule = Schedule::builder()
            .time_zone("Etc/GMT-14")
            .rule(office())
            .rule(special(0, 6, [date(9999, 12, 31)]))
            .build()
            .unwrap();
        let start = at("9999-12-30T10:00:00Z");
        assert_eq!(schedule.between(start, Timestamp::MAX), h(6));
        assert_eq!(schedule.add(start, h(6)), Ok(at("9999-12-30T16:00:00Z")));
        assert_eq!(schedule.add(start, h(7)), Err(Error::OutOfRange));
        assert_eq!(
            schedule.sub(Timestamp::MAX, h(1)),
            Ok(at("9999-12-30T15:00:00Z"))
        );
        // The Thursday shift before it ends at 03:00.
        assert_eq!(
            schedule.sub(Timestamp::MAX, h(7)),
            Ok(at("9999-12-30T02:00:00Z"))
        );
    }

    #[test]
    fn weeks_near_special_dates_are_not_reused() {
        // A year of 9-17 Mon-Fri is 2080 hours. The special days take four
        // hours off one Wednesday, add four on one Saturday, and turn one
        // Wednesday into 17:00-18:00 UTC, an hour in Los Angeles.
        let schedule = Schedule::builder()
            .rule(office())
            .rule(special(8, 12, [date(2026, 3, 11)]))
            .rule(special(10, 14, [date(2026, 6, 13)]))
            .rule(special(10, 11, [date(2026, 9, 16)]).time_zone("America/Los_Angeles"))
            .build()
            .unwrap();
        let (start, end) = (at("2026-01-05T00:00:00Z"), at("2027-01-04T00:00:00Z"));
        let total = h(2080 - 4 + 4 - 7);
        assert_eq!(schedule.between(start, end), total);
        assert_eq!(schedule.add(start, total), Ok(at("2027-01-01T17:00:00Z")));
        assert_eq!(
            schedule.sub(at("2027-01-01T17:00:00Z"), total),
            Ok(at("2026-01-05T09:00:00Z"))
        );
    }

    #[test]
    fn special_day_without_dates_has_no_effect() {
        let plain = Schedule::builder().rule(office()).build().unwrap();
        let schedule = Schedule::builder()
            .rule(office())
            .rule(special(8, 12, []))
            .build()
            .unwrap();
        let (a, b) = ("2026-01-05T00:00:00Z", "2026-02-02T00:00:00Z");
        assert_eq!(between(&schedule, a, b), between(&plain, a, b));
    }

    #[test]
    fn business_day_searches_give_up_after_the_search_bound() {
        // The schedule of `search_gives_up_after_a_year_without_working_time`.
        let schedule = Schedule::builder()
            .rule(
                WorkDay::new(time(9, 0, 0, 0), time(10, 0, 0, 0), Weekdays::ALL)
                    .time_zone("Etc/GMT+3"),
            )
            .rule(
                Break::new(time(9, 0, 0, 0), time(10, 0, 0, 0), Weekdays::ALL)
                    .time_zone("America/Sao_Paulo"),
            )
            .build()
            .unwrap();
        let d = date(2021, 1, 1);
        assert!(!schedule.is_business_day(d));
        for n in [-1, 1] {
            assert_eq!(
                schedule.add_business_days(d, n, Roll::Following),
                Err(Error::NoWorkingTime)
            );
        }
        for roll in [
            Roll::Following,
            Roll::Preceding,
            Roll::ModifiedFollowing,
            Roll::ModifiedPreceding,
        ] {
            assert_eq!(
                schedule.add_business_days(d, 0, roll),
                Err(Error::NoWorkingTime)
            );
        }
        assert_eq!(
            schedule.business_date_of(at("2021-01-01T12:00:00Z"), None),
            Err(Error::NoWorkingTime)
        );
        assert_eq!(schedule.business_days(d, date(2022, 1, 1)), 0);
    }

    #[test]
    fn modified_rolls_keep_the_first_result_when_the_other_side_has_none() {
        // No working time after early 2019, except one special day.
        let schedule = Schedule::builder()
            .rule(
                WorkDay::new(time(9, 0, 0, 0), time(10, 0, 0, 0), Weekdays::ALL)
                    .time_zone("Etc/GMT+3"),
            )
            .rule(
                Break::new(time(9, 0, 0, 0), time(10, 0, 0, 0), Weekdays::ALL)
                    .time_zone("America/Sao_Paulo"),
            )
            .rule(SpecialDay::new(
                time(10, 0, 0, 0),
                time(11, 0, 0, 0),
                [date(2026, 2, 2)],
            ))
            .build()
            .unwrap();
        assert_eq!(
            schedule.add_business_days(date(2026, 1, 31), 0, Roll::ModifiedFollowing),
            Ok(date(2026, 2, 2))
        );
        assert_eq!(
            schedule.add_business_days(date(2026, 3, 1), 0, Roll::ModifiedPreceding),
            Ok(date(2026, 2, 2))
        );
    }

    #[test]
    fn business_days_past_the_ends_of_the_date_range_are_errors() {
        let schedule = Schedule::builder().rule(office()).build().unwrap();
        let first = date(-9999, 1, 1);
        let last = date(9999, 12, 31);
        let roll = Roll::Following;
        assert_eq!(
            schedule.add_business_days(last, 1, roll),
            Err(Error::OutOfRange)
        );
        assert_eq!(
            schedule.add_business_days(first, -1, roll),
            Err(Error::OutOfRange)
        );
        // Both end dates have no time inside jiff's range, so the rolls run
        // off it too.
        assert_eq!(schedule.hours_on(first), []);
        assert_eq!(schedule.hours_on(last), []);
        assert_eq!(
            schedule.add_business_days(last, 0, roll),
            Err(Error::OutOfRange)
        );
        assert_eq!(
            schedule.add_business_days(first, 0, Roll::Preceding),
            Err(Error::OutOfRange)
        );
        assert_eq!(
            schedule.add_business_days(last, 0, Roll::ModifiedFollowing),
            Ok(date(9999, 12, 30))
        );
        assert_eq!(
            schedule.add_business_days(last, -1, roll),
            Ok(date(9999, 12, 30))
        );
        assert_eq!(
            schedule.add_business_days(date(-9999, 1, 2), 0, roll),
            Ok(date(-9999, 1, 2))
        );
    }

    #[test]
    fn round_the_clock_dates_at_the_ends_keep_the_time_inside_the_range() {
        let schedule = Schedule::builder()
            .rule(WorkDay::new(
                Time::midnight(),
                Time::midnight(),
                Weekdays::ALL,
            ))
            .build()
            .unwrap();
        assert!(!schedule.is_business_day(date(-9999, 1, 1)));
        assert_eq!(
            schedule.hours_on(date(-9999, 1, 2)),
            [Timestamp::MIN..at("-009999-01-03T00:00:00Z")]
        );
        assert_eq!(
            schedule.hours_on(date(9999, 12, 30)),
            [at("9999-12-30T00:00:00Z")..Timestamp::MAX]
        );
        assert!(!schedule.is_business_day(date(9999, 12, 31)));
    }

    #[test]
    fn business_days_over_the_whole_date_range() {
        let schedule = Schedule::builder().rule(office()).build().unwrap();
        let (first, last) = (date(-9999, 1, 1), date(9999, 12, 31));
        let monday = |mut d: Date| {
            while d.weekday() != Weekday::Monday {
                d = d.tomorrow().unwrap();
            }
            d
        };
        let a = monday(date(-9999, 1, 8));
        let b = monday(date(9999, 12, 20));
        let weeks = a.until(b).unwrap().get_days() / 7;
        assert_eq!(schedule.business_days(a, b), i64::from(weeks) * 5);
        let by_date = |a: Date, b: Date| {
            std::iter::successors(Some(a), |d| d.tomorrow().ok())
                .take_while(|d| *d < b)
                .filter(|&d| schedule.is_business_day(d))
                .count()
        };
        let edges = by_date(first, a) + by_date(b, last);
        assert_eq!(
            schedule.business_days(first, last),
            i64::from(weeks) * 5 + i64::try_from(edges).unwrap()
        );
        assert_eq!(
            schedule.business_days(last, first),
            -schedule.business_days(first, last)
        );
    }

    #[test]
    fn add_business_days_skips_repeating_weeks() {
        let schedule = Schedule::builder().rule(office()).build().unwrap();
        let monday = date(2026, 1, 5);
        let n = 5 * 52 * 1000;
        let later = schedule
            .add_business_days(monday, n, Roll::Following)
            .unwrap();
        assert_eq!(later, monday.checked_add((7 * 52 * 1000).days()).unwrap());
        assert_eq!(
            schedule.add_business_days(later, -n, Roll::Following),
            Ok(monday)
        );
    }

    #[test]
    fn a_cutoff_moves_instants_from_it_on_to_the_next_date() {
        let schedule = Schedule::builder()
            .time_zone("America/New_York")
            .rule(office())
            .build()
            .unwrap();
        let cutoff = Some(time(15, 0, 0, 0));
        let just_before = at("2026-01-05T19:59:59.999999999Z");
        assert_eq!(
            schedule.business_date_of(just_before, cutoff),
            Ok(date(2026, 1, 5))
        );
        assert_eq!(
            schedule.business_date_of(at("2026-01-05T20:00:00Z"), cutoff),
            Ok(date(2026, 1, 6))
        );
        assert_eq!(
            schedule.business_date_of(at("2026-01-06T04:59:59Z"), Some(Time::midnight())),
            Ok(date(2026, 1, 6))
        );
    }

    #[test]
    fn a_cutoff_on_the_last_date_is_out_of_range() {
        let schedule = Schedule::builder()
            .time_zone("Etc/GMT-14")
            .rule(office())
            .build()
            .unwrap();
        assert_eq!(
            schedule.business_date_of(Timestamp::MAX, Some(Time::midnight())),
            Err(Error::OutOfRange)
        );
        // Tuesday's shift starts before the range and keeps the part inside.
        assert_eq!(
            schedule.business_date_of(Timestamp::MIN, None),
            Ok(date(-9999, 1, 2))
        );
    }

    /// The schedule of `search_gives_up_after_a_year_without_working_time`
    /// with work on `days` only, plus special days in UTC-3. Brazil's summer
    /// time, which leaves an hour of work free of the break, ran from
    /// 1985-11-02 to 1986-03-15 and last from 2018-11-04 to 2019-02-17.
    fn stopped(days: Weekdays, specials: &[(Date, i8)]) -> Schedule {
        let mut builder = Schedule::builder()
            .rule(WorkDay::new(time(9, 0, 0, 0), time(10, 0, 0, 0), days).time_zone("Etc/GMT+3"))
            .rule(
                Break::new(time(9, 0, 0, 0), time(10, 0, 0, 0), Weekdays::ALL)
                    .time_zone("America/Sao_Paulo"),
            );
        for &(d, hour) in specials {
            builder = builder.rule(special(hour, hour + 1, [d]).time_zone("Etc/GMT+3"));
        }
        builder.build().unwrap()
    }

    #[test]
    fn work_exactly_the_search_bound_away_is_found() {
        // Two special dates make the bound 380 days, the gap between them.
        // Both walks cross a chunk edge exactly 380 days after the first
        // period's end.
        let schedule = stopped(
            Weekdays::ALL,
            &[(date(2025, 1, 6), 14), (date(2026, 1, 21), 15)],
        );
        let first = at("2025-01-06T17:00:00Z")..at("2025-01-06T18:00:00Z");
        let second = at("2026-01-21T18:00:00Z")..at("2026-01-21T19:00:00Z");
        assert_eq!(schedule.search_limit, h(380 * 24));
        assert_eq!(second.start - first.end, schedule.search_limit);
        assert_eq!(schedule.next_period(first.end), Ok(second.clone()));
        assert_eq!(schedule.next_change(first.end), Some(second.start));
        assert_eq!(schedule.previous_period(second.start), Ok(first.clone()));
        assert_eq!(
            schedule.add(first.end - h(5 * 24), h(2)),
            Ok(second.start + h(1))
        );
        assert_eq!(
            schedule.sub(second.start + h(5 * 24), h(2)),
            Ok(first.end - h(1))
        );
        let (a, b) = (date(2025, 1, 6), date(2026, 1, 22));
        let wide = stopped(Weekdays::ALL, &[(a, 14), (b, 14)]);
        assert_eq!(wide.add_business_days(a, 1, Roll::Following), Ok(b));
        assert_eq!(wide.add_business_days(b, -1, Roll::Following), Ok(a));
    }

    #[test]
    fn work_just_past_the_search_bound_is_not_found() {
        let schedule = stopped(Weekdays::ALL, &[(date(2025, 1, 6), 14)]);
        let period = at("2025-01-06T17:00:00Z")..at("2025-01-06T18:00:00Z");
        let past = schedule.search_limit + SignedDuration::from_secs(1);
        assert_eq!(
            schedule.next_period(period.start - past),
            Err(Error::NoWorkingTime)
        );
        assert_eq!(
            schedule.previous_period(period.end + past),
            Err(Error::NoWorkingTime)
        );
    }

    #[test]
    fn gaps_after_a_skipped_week_count_from_its_last_work() {
        // Sundays until 2019-02-10 at 13:00 UTC, then a special day 374 days
        // later, past the 373-day bound. The weeks up to 2019-02-12 repeat
        // and are skipped; the week after has no work.
        let schedule = stopped(
            [Weekday::Sunday].into_iter().collect(),
            &[(date(2020, 2, 19), 14)],
        );
        assert_eq!(
            schedule.add(at("2019-01-01T00:00:00Z"), h(7)),
            Err(Error::NoWorkingTime)
        );
        // Mirrored: Thursdays from 1985-11-07 at 12:00 UTC, and a special day
        // 373 days and 3 hours before.
        let schedule = stopped(
            [Weekday::Thursday].into_iter().collect(),
            &[(date(1984, 10, 30), 5)],
        );
        assert_eq!(
            schedule.sub(at("1985-12-05T00:00:00Z"), h(5)),
            Err(Error::NoWorkingTime)
        );
    }
}
