// SPDX-FileCopyrightText: 2026 Karthik P
// SPDX-License-Identifier: MIT

//! Brute-force reference implementation of DESIGN.md.
//!
//! It decides for every minute separately whether that minute is working time,
//! and never builds or merges intervals. That makes it slow but easy to check
//! against the spec by reading. Most operations assume whole minutes.
//! `between` uses whole seconds or milliseconds for finer inputs, and `add` and
//! `sub` use milliseconds for amounts that are not whole minutes. Change searches
//! allow sub-minute queries on minute-aligned rules.

use std::collections::BTreeSet;
use std::ops::Range;

use jiff::civil::{Date, Time, Weekday};
use jiff::tz::TimeZone;
use jiff::{SignedDuration, Timestamp};

use super::spec::{HolidaySpec, RuleSpec, ScheduleSpec, SpecialDaySpec};

const MINUTE: SignedDuration = SignedDuration::from_mins(1);
const MILLISECOND: SignedDuration = SignedDuration::from_millis(1);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OracleError {
    NoWorkingTime,
    OutOfRange,
    UnknownZone,
}

pub struct Oracle {
    /// The schedule's zone, in which dates are read from instants.
    zone: TimeZone,
    workdays: Vec<Rule>,
    breaks: Vec<Rule>,
    special_days: Vec<SpecialDay>,
    /// The dates of every special day, on which no workday shift starts.
    special_dates: BTreeSet<Date>,
    holidays: Vec<Holidays>,
    search_limit: SignedDuration,
}

impl Oracle {
    pub fn build(spec: &ScheduleSpec) -> Result<Self, OracleError> {
        let zone = |name: Option<&String>| {
            TimeZone::get(name.unwrap_or(&spec.zone)).map_err(|_| OracleError::UnknownZone)
        };
        let rule = |r: &RuleSpec| {
            Ok(Rule {
                start: r.start_time(),
                end: r.end_time(),
                days: r.weekdays(),
                tz: zone(r.zone.as_ref())?,
            })
        };
        let holidays = |h: &HolidaySpec| {
            Ok(Holidays {
                dates: h.all_dates(),
                tz: zone(h.zone.as_ref())?,
            })
        };
        let special_day = |s: &SpecialDaySpec| {
            Ok(SpecialDay {
                start: s.start_time(),
                end: s.end_time(),
                dates: s.all_dates(),
                tz: zone(s.zone.as_ref())?,
            })
        };

        let default = zone(None)?;
        let workdays = spec.workdays.iter().map(rule).collect::<Result<_, _>>()?;
        let breaks = spec.breaks.iter().map(rule).collect::<Result<_, _>>()?;
        let holidays: Vec<Holidays> = spec
            .holidays
            .iter()
            .map(holidays)
            .collect::<Result<_, _>>()?;
        let special_days: Vec<SpecialDay> = spec
            .specialdays
            .iter()
            .map(special_day)
            .collect::<Result<_, _>>()?;
        let special_dates: BTreeSet<Date> = special_days
            .iter()
            .flat_map(|s| s.dates.iter().copied())
            .collect();
        let dates = holidays.iter().map(|h| h.dates.len()).sum::<usize>() + special_dates.len();
        let dates = i64::try_from(dates).expect("date count fits in i64");

        // Special days join after the check: like holidays, they take no part
        // in it.
        let mut oracle = Oracle {
            zone: default,
            workdays,
            breaks,
            special_days: Vec::new(),
            special_dates: BTreeSet::new(),
            holidays,
            search_limit: SignedDuration::from_hours(24 * (366 + 7 * dates)),
        };

        let window_start: Timestamp = "2001-01-01T00:00:00Z".parse().unwrap();
        let window_end = window_start + SignedDuration::from_hours(14 * 24);
        let mut m = window_start;
        while m < window_end {
            if oracle.available(m) && !oracle.on_break(m) {
                oracle.special_days = special_days;
                oracle.special_dates = special_dates;
                return Ok(oracle);
            }
            m += MINUTE;
        }
        Err(OracleError::NoWorkingTime)
    }

    /// Whether `t` is working time.
    pub fn is_working(&self, t: Timestamp) -> bool {
        self.available(t) && !self.on_break(t) && !self.holidays.iter().any(|h| h.contains(t))
    }

    pub fn between(&self, a: Timestamp, b: Timestamp) -> SignedDuration {
        if b < a {
            return -self.between(b, a);
        }
        let mut boundaries = self
            .workdays
            .iter()
            .chain(&self.breaks)
            .flat_map(|r| [r.start, r.end])
            .chain(self.special_days.iter().flat_map(|s| [s.start, s.end]));
        let tick = if a.subsec_nanosecond() != 0 || b.subsec_nanosecond() != 0 {
            MILLISECOND
        } else if a.as_second() % 60 != 0
            || b.as_second() % 60 != 0
            || boundaries.any(|time| time.second() != 0)
        {
            SignedDuration::from_secs(1)
        } else {
            MINUTE
        };
        let mut total = SignedDuration::ZERO;
        let mut m = a;
        while m < b {
            if self.is_working(m) {
                total += tick;
            }
            m += tick;
        }
        total
    }

    pub fn add(&self, t: Timestamp, d: SignedDuration) -> Result<Timestamp, OracleError> {
        if d.is_negative() {
            return self.sub(t, -d);
        }
        let tick = tick(d);
        let mut left = d;
        let mut idle = SignedDuration::ZERO;
        let mut x = t;
        while left.is_positive() {
            let next = x.checked_add(tick).map_err(|_| OracleError::OutOfRange)?;
            if self.is_working(x) {
                left -= tick;
                idle = SignedDuration::ZERO;
            } else {
                idle += tick;
                if idle > self.search_limit {
                    return Err(OracleError::NoWorkingTime);
                }
            }
            x = next;
        }
        Ok(x)
    }

    pub fn sub(&self, t: Timestamp, d: SignedDuration) -> Result<Timestamp, OracleError> {
        if d.is_negative() {
            return self.add(t, -d);
        }
        let tick = tick(d);
        let mut left = d;
        let mut idle = SignedDuration::ZERO;
        let mut x = t;
        while left.is_positive() {
            let prev = x.checked_sub(tick).map_err(|_| OracleError::OutOfRange)?;
            if self.is_working(prev) {
                left -= tick;
                idle = SignedDuration::ZERO;
            } else {
                idle += tick;
                if idle > self.search_limit {
                    return Err(OracleError::NoWorkingTime);
                }
            }
            x = prev;
        }
        Ok(x)
    }

    #[allow(dead_code, reason = "only the fixture test searches for periods")]
    pub fn next_period(&self, t: Timestamp) -> Result<Range<Timestamp>, OracleError> {
        let mut start = t;
        while !self.is_working(start) {
            start = start
                .checked_add(MINUTE)
                .map_err(|_| OracleError::OutOfRange)?;
            if start.duration_since(t) > self.search_limit {
                return Err(OracleError::NoWorkingTime);
            }
        }
        let mut end = start;
        while end.duration_since(start) < self.search_limit && self.is_working(end) {
            let Ok(next) = end.checked_add(MINUTE) else {
                break;
            };
            end = next;
        }
        Ok(start..end)
    }

    #[allow(dead_code, reason = "only the fixture test searches for periods")]
    pub fn previous_period(&self, t: Timestamp) -> Result<Range<Timestamp>, OracleError> {
        let mut end = t;
        loop {
            let prev = end
                .checked_sub(MINUTE)
                .map_err(|_| OracleError::OutOfRange)?;
            if self.is_working(prev) {
                break;
            }
            end = prev;
            if t.duration_since(end) > self.search_limit {
                return Err(OracleError::NoWorkingTime);
            }
        }
        let mut start = end;
        while end.duration_since(start) < self.search_limit {
            match start.checked_sub(MINUTE) {
                Ok(prev) if self.is_working(prev) => start = prev,
                _ => break,
            }
        }
        Ok(start..end)
    }

    /// The first minute after `t` whose status differs from the one before.
    #[allow(dead_code, reason = "only some tests look for changes")]
    pub fn next_change(&self, t: Timestamp) -> Option<Timestamp> {
        let minute = MINUTE.as_nanos();
        let first = (t.as_nanosecond().div_euclid(minute) + 1) * minute;
        let mut x = Timestamp::from_nanosecond(first).ok()?;
        let mut previous = self.is_working(t);
        while x.duration_since(t) <= self.search_limit {
            let working = self.is_working(x);
            if working != previous {
                return Some(x);
            }
            previous = working;
            x = x.checked_add(MINUTE).ok()?;
        }
        None
    }

    /// The last minute up to `t` whose status differs from the one before.
    #[allow(dead_code, reason = "only some tests look for changes")]
    pub fn previous_change(&self, t: Timestamp) -> Option<Timestamp> {
        let minute = MINUTE.as_nanos();
        let last = t.as_nanosecond().div_euclid(minute) * minute;
        let mut x = Timestamp::from_nanosecond(last).ok()?;
        while t.duration_since(x) <= self.search_limit {
            let previous = x.checked_sub(MINUTE).ok()?;
            if self.is_working(previous) != self.is_working(x) {
                return Some(x);
            }
            x = previous;
        }
        None
    }

    /// The maximal runs of working minutes inside `[a, b)`.
    #[allow(dead_code, reason = "only some tests list periods")]
    pub fn periods(&self, a: Timestamp, b: Timestamp) -> Vec<Range<Timestamp>> {
        let mut periods: Vec<Range<Timestamp>> = Vec::new();
        let mut m = a;
        while m < b {
            if self.is_working(m) {
                match periods.last_mut() {
                    Some(last) if last.end == m => last.end = m + MINUTE,
                    _ => periods.push(m..m + MINUTE),
                }
            }
            m += MINUTE;
        }
        periods
    }

    /// The runs of working minutes inside the shifts whose date is `date`.
    pub fn hours_on(&self, date: Date) -> Vec<Range<Timestamp>> {
        let shifts: Vec<(Timestamp, Timestamp)> = self
            .workdays
            .iter()
            .filter(|r| r.days.contains(&date.weekday()) && !self.special_dates.contains(&date))
            .map(|r| shift(date, r.start, r.end, &r.tz))
            .chain(
                self.special_days
                    .iter()
                    .filter(|s| s.dates.contains(&date))
                    .map(|s| shift(date, s.start, s.end, &s.tz)),
            )
            .collect();
        let mut periods: Vec<Range<Timestamp>> = Vec::new();
        let (Some(lo), Some(hi)) = (
            shifts.iter().map(|s| s.0).min(),
            shifts.iter().map(|s| s.1).max(),
        ) else {
            return periods;
        };
        let mut m = lo;
        while m < hi {
            let Ok(next) = m.checked_add(MINUTE) else {
                break;
            };
            let in_shift = shifts.iter().any(|&(start, end)| start <= m && m < end);
            if in_shift && !self.on_break(m) && !self.holidays.iter().any(|h| h.contains(m)) {
                match periods.last_mut() {
                    Some(last) if last.end == m => last.end = next,
                    _ => periods.push(m..next),
                }
            }
            m = next;
        }
        periods
    }

    pub fn is_business_day(&self, date: Date) -> bool {
        !self.hours_on(date).is_empty()
    }

    /// Counts the business days in `[a, b)` one date at a time.
    pub fn business_days(&self, a: Date, b: Date) -> i64 {
        if b < a {
            return -self.business_days(b, a);
        }
        let mut count = 0;
        let mut d = a;
        while d < b {
            if self.is_business_day(d) {
                count += 1;
            }
            d = d.tomorrow().expect("d is before b");
        }
        count
    }

    /// Steps one date at a time, giving up after more consecutive dates
    /// without a business day than the search bound has days.
    pub fn add_business_days(&self, date: Date, n: i64, roll: &str) -> Result<Date, OracleError> {
        if n == 0 {
            return self.roll(date, roll);
        }
        let limit = self.search_limit.as_hours() / 24;
        let mut left = n.unsigned_abs();
        let mut idle = 0;
        let mut d = date;
        while left > 0 {
            let next = if n > 0 { d.tomorrow() } else { d.yesterday() };
            d = next.map_err(|_| OracleError::OutOfRange)?;
            if self.is_business_day(d) {
                left -= 1;
                idle = 0;
            } else {
                idle += 1;
                if idle > limit {
                    return Err(OracleError::NoWorkingTime);
                }
            }
        }
        Ok(d)
    }

    fn roll(&self, date: Date, roll: &str) -> Result<Date, OracleError> {
        let following = || {
            if self.is_business_day(date) {
                Ok(date)
            } else {
                self.add_business_days(date, 1, "following")
            }
        };
        let preceding = || {
            if self.is_business_day(date) {
                Ok(date)
            } else {
                self.add_business_days(date, -1, "following")
            }
        };
        let same_month = |d: Date| d.year() == date.year() && d.month() == date.month();
        match roll {
            "following" => following(),
            "preceding" => preceding(),
            "modified_following" => match following() {
                Ok(d) if same_month(d) => Ok(d),
                Ok(d) => preceding().or(Ok(d)),
                Err(_) => preceding(),
            },
            "modified_preceding" => match preceding() {
                Ok(d) if same_month(d) => Ok(d),
                Ok(d) => following().or(Ok(d)),
                Err(_) => following(),
            },
            other => panic!("unknown roll {other:?}"),
        }
    }

    #[allow(dead_code, reason = "only the fixture test reads dates of instants")]
    pub fn business_date_of(
        &self,
        t: Timestamp,
        cutoff: Option<Time>,
    ) -> Result<Date, OracleError> {
        let local = t.to_zoned_datetime(self.zone.clone()).datetime();
        let mut date = local.date();
        if cutoff.is_some_and(|c| local.time() >= c) {
            date = date.tomorrow().map_err(|_| OracleError::OutOfRange)?;
        }
        self.roll(date, "following")
    }

    /// Workday shifts that do not start on a special date, and special days.
    fn available(&self, t: Timestamp) -> bool {
        self.workdays
            .iter()
            .any(|r| r.contains(t, &self.special_dates))
            || self.special_days.iter().any(|s| s.contains(t))
    }

    fn on_break(&self, t: Timestamp) -> bool {
        self.breaks.iter().any(|r| r.contains(t, &BTreeSet::new()))
    }
}

/// How finely `add` and `sub` walk to work off `d` exactly.
fn tick(d: SignedDuration) -> SignedDuration {
    if d.as_nanos() % MINUTE.as_nanos() == 0 {
        MINUTE
    } else {
        MILLISECOND
    }
}

struct Rule {
    start: Time,
    end: Time,
    days: Vec<Weekday>,
    tz: TimeZone,
}

impl Rule {
    /// Whether `t` falls in a shift that does not start on one of `except`.
    fn contains(&self, t: Timestamp, except: &BTreeSet<Date>) -> bool {
        in_shift(t, self.start, self.end, &self.tz, |d| {
            self.days.contains(&d.weekday()) && !except.contains(&d)
        })
    }
}

struct SpecialDay {
    start: Time,
    end: Time,
    dates: BTreeSet<Date>,
    tz: TimeZone,
}

impl SpecialDay {
    fn contains(&self, t: Timestamp) -> bool {
        in_shift(t, self.start, self.end, &self.tz, |d| {
            self.dates.contains(&d)
        })
    }
}

/// Whether `t` falls in the shift from `start` to `end` on a local date for
/// which `on` holds. A shift belongs to the date it starts on and nominally
/// ends on the next date. A zone gap of up to 24 hours (Pacific/Apia skipped
/// 2011-12-30) can move that end one date later, so `t` can fall in the shift
/// of its own local date or of either of the two days before.
fn in_shift(
    t: Timestamp,
    start: Time,
    end: Time,
    tz: &TimeZone,
    on: impl Fn(Date) -> bool,
) -> bool {
    let today = t.to_zoned_datetime(tz.clone()).date();
    let yesterday = today.yesterday().ok();
    let before = yesterday.and_then(|d| d.yesterday().ok());
    [before, yesterday, Some(today)]
        .into_iter()
        .flatten()
        .filter(|&d| on(d))
        .any(|d| {
            let (from, until) = shift(d, start, end, tz);
            from <= t && t < until
        })
}

/// The shift from `start` on `date` to `end`, on the next date if
/// `end <= start`.
fn shift(date: Date, start: Time, end: Time, tz: &TimeZone) -> (Timestamp, Timestamp) {
    let until = match (end <= start, date.tomorrow()) {
        (false, _) => resolve(date, end, tz),
        (true, Ok(next)) => resolve(next, end, tz),
        (true, Err(_)) => Timestamp::MAX,
    };
    (resolve(date, start, tz), until)
}

struct Holidays {
    dates: BTreeSet<Date>,
    tz: TimeZone,
}

impl Holidays {
    /// A holiday is `[00:00 on its date, 00:00 on the next date)`. Around DST
    /// transitions that block can reach into a neighbouring local date, so the
    /// dates either side are checked too.
    fn contains(&self, t: Timestamp) -> bool {
        let today = t.to_zoned_datetime(self.tz.clone()).date();
        [today.yesterday().ok(), Some(today), today.tomorrow().ok()]
            .into_iter()
            .flatten()
            .filter(|d| self.dates.contains(d))
            .any(|d| {
                let end = d.tomorrow().map_or(Timestamp::MAX, |next| {
                    resolve(next, Time::midnight(), &self.tz)
                });
                resolve(d, Time::midnight(), &self.tz) <= t && t < end
            })
    }
}

/// Wall-clock time to instant with the "compatible" policy from DESIGN.md.
/// Times past either end of jiff's range saturate to that end.
fn resolve(date: Date, time: Time, tz: &TimeZone) -> Timestamp {
    let beyond = if date.year() < 0 {
        Timestamp::MIN
    } else {
        Timestamp::MAX
    };
    tz.to_ambiguous_zoned_datetime(date.to_datetime(time))
        .compatible()
        .map_or(beyond, |z| z.timestamp())
}
