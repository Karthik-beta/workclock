// SPDX-FileCopyrightText: 2026 Karthik P
// SPDX-License-Identifier: MIT

//! Python bindings for workclock, built by maturin as `workclock._workclock`.
//!
//! Instants cross the boundary as microseconds since the Unix epoch,
//! durations as microseconds, and business-day dates as days since
//! 1970-01-01, which is also how `NumPy` stores `datetime64[D]`. The
//! `workclock` Python package converts them to and from `datetime` and `date`
//! objects.

use std::fmt::Display;
use std::ops::Range;
use std::sync::Arc;

use jiff::civil::{Date, Time, Weekday};
use jiff::tz::TimeZone;
use jiff::{SignedDuration, Span, Timestamp};
use pyo3::exceptions::{PyException, PyValueError};
use pyo3::prelude::*;
use workclock::{
    Break, CombinedSchedule, Error, HolidayRules, Holidays, Observed, RecurringHoliday, Roll,
    Schedule as CoreSchedule, SpecialDay, Status, Weekdays, WorkDay,
};

pyo3::create_exception!(
    _workclock,
    EngineError,
    PyException,
    "An engine error. `args` is `(kind, message)`."
);

/// `(hour, minute, second, microsecond)`, as the fields of `datetime.time`.
type TimeTuple = (i8, i8, i8, i32);
/// `(year, month, day)`, as the fields of `datetime.date`.
type DateTuple = (i16, i8, i8);
/// `(start, end, days, zone)` of a working-day or break rule.
type HoursTuple = (TimeTuple, TimeTuple, Vec<i8>, Option<String>);
/// `(dates, zone)` of a holiday rule.
type HolidaysTuple = (Vec<DateTuple>, Option<String>);
/// `(start, end, dates, zone)` of a special-day rule.
type SpecialDayTuple = (TimeTuple, TimeTuple, Vec<DateTuple>, Option<String>);

/// `(kind, numbers, first_year, last_year)` of a recurring holiday.
type RecurringTuple = (String, Vec<i16>, Option<i16>, Option<i16>);

/// The `(kind, message)` arguments of an `EngineError`.
fn describe(error: &Error) -> (&'static str, String) {
    let kind = match error {
        Error::NoWorkingTime => "no_working_time",
        Error::OutOfRange => "out_of_range",
        Error::UnknownZone { .. } => "unknown_zone",
        _ => "unknown",
    };
    (kind, error.to_string())
}

/// As `describe`, for operations on dates, whose range is not that of
/// instants.
fn describe_date(error: &Error) -> (&'static str, String) {
    match error {
        Error::OutOfRange => (
            "out_of_range",
            "date is outside the supported range -9999-01-01 to 9999-12-31".to_owned(),
        ),
        _ => describe(error),
    }
}

/// Raises engine errors as `EngineError`.
fn engine<T>(result: Result<T, Error>) -> PyResult<T> {
    result.map_err(|error| EngineError::new_err(describe(&error)))
}

/// Raises engine errors of date operations as `EngineError`.
fn date_engine<T>(result: Result<T, Error>) -> PyResult<T> {
    result.map_err(|error| EngineError::new_err(describe_date(&error)))
}

fn value_error(error: impl Display) -> PyErr {
    PyValueError::new_err(error.to_string())
}

fn time((hour, minute, second, micro): TimeTuple) -> PyResult<Time> {
    Time::new(hour, minute, second, micro.saturating_mul(1000)).map_err(value_error)
}

fn date((year, month, day): DateTuple) -> PyResult<Date> {
    Date::new(year, month, day).map_err(value_error)
}

fn dates(tuples: Vec<DateTuple>) -> PyResult<Vec<Date>> {
    tuples.into_iter().map(date).collect()
}

fn weekdays(days: Vec<i8>) -> PyResult<Weekdays> {
    days.into_iter()
        .map(|day| Weekday::from_monday_zero_offset(day).map_err(value_error))
        .collect()
}

/// Sets the rule's zone if it names one; otherwise it uses the schedule's.
fn in_zone<R>(rule: R, zone: Option<String>, time_zone: impl FnOnce(R, String) -> R) -> R {
    match zone {
        Some(zone) => time_zone(rule, zone),
        None => rule,
    }
}

/// Builds a working-day or break rule from its tuple.
fn hours<R>(
    (start, end, days, zone): HoursTuple,
    new: impl FnOnce(Time, Time, Weekdays) -> R,
    time_zone: impl FnOnce(R, String) -> R,
) -> PyResult<R> {
    let rule = new(time(start)?, time(end)?, weekdays(days)?);
    Ok(in_zone(rule, zone, time_zone))
}

fn instant(micros: i64) -> Result<Timestamp, Error> {
    Timestamp::from_microsecond(micros).map_err(|_| Error::OutOfRange)
}

fn micros(duration: SignedDuration) -> Result<i64, Error> {
    i64::try_from(duration.as_micros()).map_err(|_| Error::OutOfRange)
}

fn period(period: Range<Timestamp>) -> (i64, i64) {
    (period.start.as_microsecond(), period.end.as_microsecond())
}

const EPOCH: Date = Date::constant(1970, 1, 1);

fn civil(days: i64) -> Result<Date, Error> {
    Span::new()
        .try_days(days)
        .and_then(|span| EPOCH.checked_add(span))
        .map_err(|_| Error::OutOfRange)
}

fn epoch_days(date: Date) -> i64 {
    date.duration_since(EPOCH).as_hours() / 24
}

fn roll(name: &str) -> PyResult<Roll> {
    match name {
        "following" => Ok(Roll::Following),
        "preceding" => Ok(Roll::Preceding),
        "modified_following" => Ok(Roll::ModifiedFollowing),
        "modified_preceding" => Ok(Roll::ModifiedPreceding),
        _ => Err(PyValueError::new_err(format!(
            "roll must be 'following', 'preceding', 'modified_following' or \
             'modified_preceding', got '{name}'"
        ))),
    }
}

/// What answers a query on instants.
enum Engine {
    Schedule(Arc<CoreSchedule>),
    Combined(CombinedSchedule),
}

/// Calls the same method on either kind of schedule.
macro_rules! on {
    ($working_time:expr, $schedule:ident => $result:expr) => {
        match &$working_time.0 {
            Engine::Schedule($schedule) => $result,
            Engine::Combined($schedule) => $result,
        }
    };
}

/// The operations on instants, which a combined schedule has too.
#[pyclass(frozen, subclass, module = "workclock._workclock")]
struct WorkingTime(Engine);

impl WorkingTime {
    fn between_micros(&self, a: i64, b: i64) -> Result<i64, Error> {
        let (a, b) = (instant(a)?, instant(b)?);
        micros(on!(self, s => s.between(a, b)))
    }

    fn add_micros(&self, t: i64, d: i64) -> Result<i64, Error> {
        let (t, d) = (instant(t)?, SignedDuration::from_micros(d));
        let result = on!(self, s => s.add(t, d))?;
        Ok(result.as_microsecond())
    }

    fn sub_micros(&self, t: i64, d: i64) -> Result<i64, Error> {
        let (t, d) = (instant(t)?, SignedDuration::from_micros(d));
        let result = on!(self, s => s.sub(t, d))?;
        Ok(result.as_microsecond())
    }

    /// Whether `t` is working time, and the next change.
    fn status_micros(&self, t: i64) -> Result<(bool, Option<i64>), Error> {
        let t = instant(t)?;
        Ok(match on!(self, s => s.status(t)) {
            Status::Open { closes_at } => (true, closes_at.map(Timestamp::as_microsecond)),
            Status::Closed { opens_at } => (false, opens_at.map(Timestamp::as_microsecond)),
        })
    }

    fn next_change_micros(&self, t: i64) -> Result<Option<i64>, Error> {
        let t = instant(t)?;
        let change = on!(self, s => s.next_change(t));
        Ok(change.map(Timestamp::as_microsecond))
    }

    fn previous_change_micros(&self, t: i64) -> Result<Option<i64>, Error> {
        let t = instant(t)?;
        let change = on!(self, s => s.previous_change(t));
        Ok(change.map(Timestamp::as_microsecond))
    }
}

impl From<&WorkingTime> for CombinedSchedule {
    fn from(working_time: &WorkingTime) -> Self {
        match &working_time.0 {
            Engine::Schedule(schedule) => schedule.as_ref().into(),
            Engine::Combined(combined) => combined.into(),
        }
    }
}

#[pymethods]
impl WorkingTime {
    /// Combines two schedules by set operation.
    fn combine(&self, operator: &str, other: &Self) -> PyResult<Self> {
        let (left, right) = (CombinedSchedule::from(self), CombinedSchedule::from(other));
        let combined = match operator {
            "&" => left.intersect(right),
            "|" => left.union(right),
            "-" => left.minus(right),
            _ => return Err(PyValueError::new_err("unknown operator")),
        };
        Ok(Self(Engine::Combined(combined)))
    }

    fn between(&self, a: i64, b: i64) -> PyResult<i64> {
        engine(self.between_micros(a, b))
    }

    fn add(&self, t: i64, d: i64) -> PyResult<i64> {
        engine(self.add_micros(t, d))
    }

    fn sub(&self, t: i64, d: i64) -> PyResult<i64> {
        engine(self.sub_micros(t, d))
    }

    fn next_period(&self, t: i64) -> PyResult<(i64, i64)> {
        engine(
            instant(t)
                .and_then(|t| on!(self, s => s.next_period(t)))
                .map(period),
        )
    }

    fn previous_period(&self, t: i64) -> PyResult<(i64, i64)> {
        engine(
            instant(t)
                .and_then(|t| on!(self, s => s.previous_period(t)))
                .map(period),
        )
    }

    fn is_working(&self, t: i64) -> PyResult<bool> {
        engine(instant(t).map(|t| on!(self, s => s.is_working(t))))
    }

    fn status(&self, t: i64) -> PyResult<(bool, Option<i64>)> {
        engine(self.status_micros(t))
    }

    fn next_change(&self, t: i64) -> PyResult<Option<i64>> {
        engine(self.next_change_micros(t))
    }

    fn previous_change(&self, t: i64) -> PyResult<Option<i64>> {
        engine(self.previous_change_micros(t))
    }

    fn periods(&self, py: Python<'_>, a: i64, b: i64) -> PyResult<Vec<(i64, i64)>> {
        let (a, b) = (engine(instant(a))?, engine(instant(b))?);
        Ok(py.detach(|| on!(self, s => s.periods(a, b).map(period).collect())))
    }

    fn iter_periods(slf: Py<Self>, a: i64, b: i64) -> PyResult<PeriodIter> {
        let (lo, end) = (engine(instant(a))?, engine(instant(b))?);
        Ok(PeriodIter {
            schedule: slf,
            lo,
            end,
            batch: Vec::new().into_iter(),
        })
    }

    fn between_many(&self, py: Python<'_>, a: Vec<i64>, b: Vec<i64>) -> PyResult<Vec<i64>> {
        batch(py, a, b, |a, b| self.between_micros(a, b))
    }

    fn add_many(&self, py: Python<'_>, t: Vec<i64>, d: Vec<i64>) -> PyResult<Vec<i64>> {
        batch(py, t, d, |t, d| self.add_micros(t, d))
    }

    fn sub_many(&self, py: Python<'_>, t: Vec<i64>, d: Vec<i64>) -> PyResult<Vec<i64>> {
        batch(py, t, d, |t, d| self.sub_micros(t, d))
    }

    fn status_many(&self, py: Python<'_>, t: Vec<i64>) -> PyResult<Vec<(bool, Option<i64>)>> {
        each(py, t, describe, |t| self.status_micros(t))
    }

    fn next_change_many(&self, py: Python<'_>, t: Vec<i64>) -> PyResult<Vec<Option<i64>>> {
        each(py, t, describe, |t| self.next_change_micros(t))
    }

    fn previous_change_many(&self, py: Python<'_>, t: Vec<i64>) -> PyResult<Vec<Option<i64>>> {
        each(py, t, describe, |t| self.previous_change_micros(t))
    }
}

/// A built schedule; see `workclock.Schedule` for the public API. It holds the
/// engine schedule and its default zone, which `hours_on` reads offsets from.
#[pyclass(frozen, extends = WorkingTime, module = "workclock._workclock")]
struct Schedule(Arc<CoreSchedule>, TimeZone);

impl Schedule {
    fn is_business_day_days(&self, d: i64) -> Result<bool, Error> {
        Ok(self.0.is_business_day(civil(d)?))
    }

    fn business_days_days(&self, a: i64, b: i64) -> Result<i64, Error> {
        Ok(self.0.business_days(civil(a)?, civil(b)?))
    }

    fn add_business_days_days(&self, d: i64, n: i64, roll: Roll) -> Result<i64, Error> {
        Ok(epoch_days(self.0.add_business_days(civil(d)?, n, roll)?))
    }
}

#[pymethods]
impl Schedule {
    #[new]
    #[pyo3(signature = (zone, workdays, breaks, holidays, special_days))]
    fn new(
        zone: Option<String>,
        workdays: Vec<HoursTuple>,
        breaks: Vec<HoursTuple>,
        holidays: Vec<HolidaysTuple>,
        special_days: Vec<SpecialDayTuple>,
    ) -> PyResult<PyClassInitializer<Self>> {
        let mut builder = CoreSchedule::builder();
        if let Some(zone) = &zone {
            builder = builder.time_zone(zone);
        }
        for spec in workdays {
            builder = builder.rule(hours(spec, WorkDay::new, WorkDay::time_zone)?);
        }
        for spec in breaks {
            builder = builder.rule(hours(spec, Break::new, Break::time_zone)?);
        }
        for (holiday_dates, zone) in holidays {
            let rule = Holidays::new(dates(holiday_dates)?);
            builder = builder.rule(in_zone(rule, zone, Holidays::time_zone));
        }
        for (start, end, special_dates, zone) in special_days {
            let rule = SpecialDay::new(time(start)?, time(end)?, dates(special_dates)?);
            builder = builder.rule(in_zone(rule, zone, SpecialDay::time_zone));
        }
        let schedule = Arc::new(engine(builder.build())?);
        // The build has already resolved this name, so the lookup succeeds.
        let tz = zone.map_or(Ok(TimeZone::UTC), |zone| TimeZone::get(&zone));
        let working_time = WorkingTime(Engine::Schedule(Arc::clone(&schedule)));
        let schedule = Self(schedule, tz.unwrap_or(TimeZone::UTC));
        Ok(PyClassInitializer::from(working_time).add_subclass(schedule))
    }

    /// Each period as `(start, start offset, end, end offset)`, offsets in
    /// seconds east of UTC in the schedule's zone.
    fn hours_on(&self, d: i64) -> PyResult<Vec<(i64, i32, i64, i32)>> {
        let d = date_engine(civil(d))?;
        let offset = |t: Timestamp| self.1.to_offset(t).seconds();
        Ok(self
            .0
            .hours_on(d)
            .into_iter()
            .map(|p| {
                (
                    p.start.as_microsecond(),
                    offset(p.start),
                    p.end.as_microsecond(),
                    offset(p.end),
                )
            })
            .collect())
    }

    fn is_business_day(&self, d: i64) -> PyResult<bool> {
        date_engine(self.is_business_day_days(d))
    }

    fn business_days(&self, py: Python<'_>, a: i64, b: i64) -> PyResult<i64> {
        date_engine(py.detach(|| self.business_days_days(a, b)))
    }

    fn add_business_days(&self, d: i64, n: i64, roll: &str) -> PyResult<i64> {
        let roll = self::roll(roll)?;
        date_engine(self.add_business_days_days(d, n, roll))
    }

    fn business_date_of(&self, t: i64, cutoff: Option<TimeTuple>) -> PyResult<i64> {
        let cutoff = cutoff.map(time).transpose()?;
        let t = engine(instant(t))?;
        date_engine(self.0.business_date_of(t, cutoff).map(epoch_days))
    }

    fn is_business_day_many(&self, py: Python<'_>, dates: Vec<i64>) -> PyResult<Vec<bool>> {
        each(py, dates, describe_date, |d| self.is_business_day_days(d))
    }

    fn business_days_many(&self, py: Python<'_>, a: Vec<i64>, b: Vec<i64>) -> PyResult<Vec<i64>> {
        let pairs = pairs(a, b)?;
        each(py, pairs, describe_date, |(a, b)| {
            self.business_days_days(a, b)
        })
    }

    fn add_business_days_many(
        &self,
        py: Python<'_>,
        dates: Vec<i64>,
        n: Vec<i64>,
        roll: &str,
    ) -> PyResult<Vec<i64>> {
        let roll = self::roll(roll)?;
        let pairs = pairs(dates, n)?;
        each(py, pairs, describe_date, |(d, n)| {
            self.add_business_days_days(d, n, roll)
        })
    }
}

/// Applies `op` to each pair of instants or durations.
fn batch(
    py: Python<'_>,
    left: Vec<i64>,
    right: Vec<i64>,
    op: impl Fn(i64, i64) -> Result<i64, Error> + Sync,
) -> PyResult<Vec<i64>> {
    each(py, pairs(left, right)?, describe, |(l, r)| op(l, r))
}

fn pairs(left: Vec<i64>, right: Vec<i64>) -> PyResult<Vec<(i64, i64)>> {
    if left.len() != right.len() {
        return Err(PyValueError::new_err(format!(
            "batch inputs differ in length: {} and {}",
            left.len(),
            right.len()
        )));
    }
    Ok(left.into_iter().zip(right).collect())
}

/// Applies `op` to each item without holding the GIL. The first error stops
/// the batch and names the index it occurred at.
fn each<I: Send, T: Send>(
    py: Python<'_>,
    items: Vec<I>,
    describe: fn(&Error) -> (&'static str, String),
    op: impl Fn(I) -> Result<T, Error> + Sync,
) -> PyResult<Vec<T>> {
    py.detach(|| {
        items
            .into_iter()
            .enumerate()
            .map(|(i, item)| op(item).map_err(|e| (i, e)))
            .collect::<Result<Vec<T>, (usize, Error)>>()
    })
    .map_err(|(i, error)| {
        let (kind, message) = describe(&error);
        EngineError::new_err((kind, format!("item {i}: {message}")))
    })
}

fn zone(name: &str) -> PyResult<TimeZone> {
    TimeZone::get(name)
        .map_err(|_| EngineError::new_err(("unknown_zone", format!("unknown time zone `{name}`"))))
}

/// The local date of an instant in a zone, as `(year, month, day)`.
#[pyfunction]
fn local_date(zone_name: &str, t: i64) -> PyResult<DateTuple> {
    let date = engine(instant(t))?
        .to_zoned_datetime(zone(zone_name)?)
        .date();
    Ok((date.year(), date.month(), date.day()))
}

/// `[00:00, next 00:00)` of a local date, resolved as the engine resolves
/// holidays.
#[pyfunction]
fn day_bounds(zone_name: &str, date: DateTuple) -> PyResult<(i64, i64)> {
    let tz = zone(zone_name)?;
    let date = self::date(date)?;
    let midnight = |date: Date| {
        tz.to_ambiguous_zoned_datetime(date.to_datetime(Time::midnight()))
            .compatible()
            .map(|zoned| zoned.timestamp().as_microsecond())
            .map_err(|_| Error::OutOfRange)
    };
    let next = date.tomorrow().map_err(|_| Error::OutOfRange);
    engine(next.and_then(|next| Ok((midnight(date)?, midnight(next)?))))
}

/// A month, day or count, or one that no rule accepts if it is too large.
fn small(number: i16) -> i8 {
    i8::try_from(number).unwrap_or(i8::MAX)
}

fn recurring((kind, numbers, first, last): RecurringTuple) -> PyResult<RecurringHoliday> {
    let weekday = |day| Weekday::from_monday_zero_offset(small(day)).map_err(value_error);
    let holiday = match (kind.as_str(), numbers.as_slice()) {
        ("fixed", &[month, day]) => RecurringHoliday::fixed(small(month), small(day)),
        ("nth_weekday", &[month, n, day]) => {
            RecurringHoliday::nth_weekday(small(month), small(n), weekday(day)?)
        }
        ("last_weekday", &[month, day]) => {
            RecurringHoliday::last_weekday(small(month), weekday(day)?)
        }
        ("weekday_before", &[month, date, day]) => {
            RecurringHoliday::weekday_before(small(month), small(date), weekday(day)?)
        }
        ("weekday_after", &[month, date, day]) => {
            RecurringHoliday::weekday_after(small(month), small(date), weekday(day)?)
        }
        ("easter", &[offset]) => RecurringHoliday::easter(offset),
        ("orthodox_easter", &[offset]) => RecurringHoliday::orthodox_easter(offset),
        _ => return Err(PyValueError::new_err("unknown recurring holiday")),
    };
    let mut holiday = holiday.map_err(value_error)?;
    if let Some(year) = first {
        holiday = holiday.first_year(year);
    }
    if let Some(year) = last {
        holiday = holiday.last_year(year);
    }
    Ok(holiday)
}

/// The dates of recurring holidays in some years.
#[pyfunction]
fn expand_holidays(
    holidays: Vec<RecurringTuple>,
    observed: &str,
    weekend: Vec<i8>,
    years: Vec<i16>,
) -> PyResult<Vec<DateTuple>> {
    let observed = match observed {
        "none" => Observed::None,
        "nearest" => Observed::Nearest,
        "next" => Observed::Next,
        "previous" => Observed::Previous,
        _ => return Err(PyValueError::new_err("unknown observed policy")),
    };
    let holidays = holidays
        .into_iter()
        .map(recurring)
        .collect::<PyResult<Vec<_>>>()?;
    let rules = HolidayRules::new(holidays)
        .observed(observed)
        .weekend(weekdays(weekend)?)
        .map_err(value_error)?;
    let dates = rules.expand(years);
    Ok(dates
        .dates()
        .map(|date| (date.year(), date.month(), date.day()))
        .collect())
}

/// How many periods `PeriodIter` computes at a time.
const PERIOD_BATCH: usize = 1024;

/// The periods of `iter_periods`, a batch at a time, so memory stays
/// bounded however long the range is.
#[pyclass(module = "workclock._workclock")]
struct PeriodIter {
    schedule: Py<WorkingTime>,
    /// Where the next batch starts.
    lo: Timestamp,
    end: Timestamp,
    batch: std::vec::IntoIter<(i64, i64)>,
}

#[pymethods]
impl PeriodIter {
    fn __iter__(slf: PyRef<'_, Self>) -> PyRef<'_, Self> {
        slf
    }

    fn __next__(&mut self, py: Python<'_>) -> Option<(i64, i64)> {
        if let Some(next) = self.batch.next() {
            return Some(next);
        }
        let (schedule, lo, end) = (self.schedule.get(), self.lo, self.end);
        let batch: Vec<_> =
            py.detach(|| on!(schedule, s => s.periods(lo, end).take(PERIOD_BATCH).collect()));
        // Periods are maximal, so the next one starts after the last one ends.
        self.lo = match batch.last() {
            Some(last) if batch.len() == PERIOD_BATCH => last.end,
            _ => end,
        };
        self.batch = batch
            .into_iter()
            .map(period)
            .collect::<Vec<_>>()
            .into_iter();
        self.batch.next()
    }
}

#[pymodule]
mod _workclock {
    use pyo3::prelude::*;

    #[pymodule_export]
    use super::{
        day_bounds, expand_holidays, local_date, EngineError, PeriodIter, Schedule, WorkingTime,
    };

    #[pymodule_init]
    fn init(m: &Bound<'_, PyModule>) -> PyResult<()> {
        // Match the PEP 440 spelling maturin writes to the wheel metadata.
        let version = env!("CARGO_PKG_VERSION").replace("-rc.", "rc");
        m.add("__version__", version)
    }
}
