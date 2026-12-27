// SPDX-FileCopyrightText: 2026 Karthik P
// SPDX-License-Identifier: MIT

use std::cmp::Reverse;
use std::collections::BTreeSet;
use std::iter::successors;

use jiff::civil::{Date, Weekday};
use jiff::ToSpan;

use crate::{Error, Holidays, Weekdays};

/// The furthest a holiday can be from Easter, in days.
const MAX_EASTER_OFFSET: i16 = 100;

/// A holiday that comes back every year, such as 25 December or the fourth
/// Thursday of November.
///
/// Collect them in [`HolidayRules`] and
/// [`expand`](HolidayRules::expand) those into [`Holidays`].
///
/// # Examples
///
/// ```
/// use jiff::civil::Weekday;
/// use workclock::RecurringHoliday;
///
/// let christmas = RecurringHoliday::fixed(12, 25)?;
/// let thanksgiving = RecurringHoliday::nth_weekday(11, 4, Weekday::Thursday)?;
/// let good_friday = RecurringHoliday::easter(-2)?;
/// let juneteenth = RecurringHoliday::fixed(6, 19)?.first_year(2021);
/// # Ok::<(), workclock::Error>(())
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct RecurringHoliday {
    day: YearDay,
    first_year: i16,
    last_year: i16,
}

/// How to find the holiday in a year.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum YearDay {
    Fixed {
        month: i8,
        day: i8,
    },
    /// `n` counts from the start of the month, or back from its end.
    InMonth {
        month: i8,
        n: i8,
        weekday: Weekday,
    },
    /// `n` is 1 for the weekday after the date and -1 for the one before.
    Near {
        month: i8,
        day: i8,
        n: i8,
        weekday: Weekday,
    },
    Easter {
        offset: i16,
    },
    OrthodoxEaster {
        offset: i16,
    },
}

impl RecurringHoliday {
    /// The same month and day every year. 29 February is a holiday in leap
    /// years only.
    ///
    /// # Errors
    ///
    /// [`Error::InvalidHolidayRule`] if no year has that month and day.
    ///
    /// # Examples
    ///
    /// ```
    /// use workclock::RecurringHoliday;
    ///
    /// assert!(RecurringHoliday::fixed(12, 25).is_ok());
    /// assert!(RecurringHoliday::fixed(2, 30).is_err());
    /// ```
    pub fn fixed(month: i8, day: i8) -> Result<Self, Error> {
        check_month_day(month, day)?;
        Ok(Self::every_year(YearDay::Fixed { month, day }))
    }

    /// The `n`th `weekday` of a month, with `n` from 1 to 5. A month without a
    /// fifth one has no holiday.
    ///
    /// # Errors
    ///
    /// [`Error::InvalidHolidayRule`] if `month` is not 1 to 12 or `n` is not 1
    /// to 5.
    ///
    /// # Examples
    ///
    /// ```
    /// use jiff::civil::Weekday;
    /// use workclock::RecurringHoliday;
    ///
    /// let labor_day = RecurringHoliday::nth_weekday(9, 1, Weekday::Monday)?;
    /// # Ok::<(), workclock::Error>(())
    /// ```
    pub fn nth_weekday(month: i8, n: i8, weekday: Weekday) -> Result<Self, Error> {
        check_month(month)?;
        if !(1..=5).contains(&n) {
            return Err(invalid("n must be from 1 to 5"));
        }
        Ok(Self::every_year(YearDay::InMonth { month, n, weekday }))
    }

    /// The last `weekday` of a month.
    ///
    /// # Errors
    ///
    /// [`Error::InvalidHolidayRule`] if `month` is not 1 to 12.
    ///
    /// # Examples
    ///
    /// ```
    /// use jiff::civil::Weekday;
    /// use workclock::RecurringHoliday;
    ///
    /// let memorial_day = RecurringHoliday::last_weekday(5, Weekday::Monday)?;
    /// # Ok::<(), workclock::Error>(())
    /// ```
    pub fn last_weekday(month: i8, weekday: Weekday) -> Result<Self, Error> {
        check_month(month)?;
        let n = -1;
        Ok(Self::every_year(YearDay::InMonth { month, n, weekday }))
    }

    /// The last `weekday` before a month and day, never that day itself.
    ///
    /// # Errors
    ///
    /// [`Error::InvalidHolidayRule`] if no year has that month and day.
    ///
    /// # Examples
    ///
    /// ```
    /// use jiff::civil::Weekday;
    /// use workclock::RecurringHoliday;
    ///
    /// // Victoria Day in Canada, the Monday before 25 May.
    /// let victoria_day = RecurringHoliday::weekday_before(5, 25, Weekday::Monday)?;
    /// # Ok::<(), workclock::Error>(())
    /// ```
    pub fn weekday_before(month: i8, day: i8, weekday: Weekday) -> Result<Self, Error> {
        Self::near(month, day, -1, weekday)
    }

    /// The first `weekday` after a month and day, never that day itself.
    ///
    /// # Errors
    ///
    /// [`Error::InvalidHolidayRule`] if no year has that month and day.
    ///
    /// # Examples
    ///
    /// ```
    /// use jiff::civil::Weekday;
    /// use workclock::RecurringHoliday;
    ///
    /// // Midsummer Day in Sweden, the Saturday from 20 to 26 June.
    /// let midsummer = RecurringHoliday::weekday_after(6, 19, Weekday::Saturday)?;
    /// # Ok::<(), workclock::Error>(())
    /// ```
    pub fn weekday_after(month: i8, day: i8, weekday: Weekday) -> Result<Self, Error> {
        Self::near(month, day, 1, weekday)
    }

    fn near(month: i8, day: i8, n: i8, weekday: Weekday) -> Result<Self, Error> {
        check_month_day(month, day)?;
        Ok(Self::every_year(YearDay::Near {
            month,
            day,
            n,
            weekday,
        }))
    }

    /// A number of days after Western Easter Sunday, or before it if negative:
    /// Good Friday is -2 and Easter Monday is 1.
    ///
    /// # Errors
    ///
    /// [`Error::InvalidHolidayRule`] if `offset` is not -100 to 100.
    ///
    /// # Examples
    ///
    /// ```
    /// use workclock::RecurringHoliday;
    ///
    /// let good_friday = RecurringHoliday::easter(-2)?;
    /// # Ok::<(), workclock::Error>(())
    /// ```
    pub fn easter(offset: i16) -> Result<Self, Error> {
        check_offset(offset)?;
        Ok(Self::every_year(YearDay::Easter { offset }))
    }

    /// A number of days after Orthodox Easter Sunday, or before it if
    /// negative.
    ///
    /// # Errors
    ///
    /// [`Error::InvalidHolidayRule`] if `offset` is not -100 to 100.
    ///
    /// # Examples
    ///
    /// ```
    /// use workclock::RecurringHoliday;
    ///
    /// let easter_monday_in_greece = RecurringHoliday::orthodox_easter(1)?;
    /// # Ok::<(), workclock::Error>(())
    /// ```
    pub fn orthodox_easter(offset: i16) -> Result<Self, Error> {
        check_offset(offset)?;
        Ok(Self::every_year(YearDay::OrthodoxEaster { offset }))
    }

    fn every_year(day: YearDay) -> Self {
        Self {
            day,
            first_year: i16::MIN,
            last_year: i16::MAX,
        }
    }

    /// Sets the first year that has the holiday.
    ///
    /// # Examples
    ///
    /// ```
    /// use workclock::{HolidayRules, Holidays, RecurringHoliday};
    ///
    /// let juneteenth = RecurringHoliday::fixed(6, 19)?.first_year(2021);
    /// assert_eq!(HolidayRules::new([juneteenth]).expand([2020]), Holidays::new([]));
    /// # Ok::<(), workclock::Error>(())
    /// ```
    #[must_use]
    pub fn first_year(mut self, year: i16) -> Self {
        self.first_year = year;
        self
    }

    /// Sets the last year that has the holiday. If it is before the first
    /// year, no year has it.
    ///
    /// # Examples
    ///
    /// ```
    /// use workclock::{HolidayRules, Holidays, RecurringHoliday};
    ///
    /// let repealed = RecurringHoliday::fixed(6, 1)?.last_year(2025);
    /// assert_eq!(HolidayRules::new([repealed]).expand([2026]), Holidays::new([]));
    /// # Ok::<(), workclock::Error>(())
    /// ```
    #[must_use]
    pub fn last_year(mut self, year: i16) -> Self {
        self.last_year = year;
        self
    }

    /// The holiday of `year`, which can fall in the year before or after.
    fn date_in(self, year: i16) -> Option<Date> {
        if year < self.first_year || year > self.last_year {
            return None;
        }
        match self.day {
            YearDay::Fixed { month, day } => Date::new(year, month, day),
            YearDay::InMonth { month, n, weekday } => {
                Date::new(year, month, 1).and_then(|d| d.nth_weekday_of_month(n, weekday))
            }
            YearDay::Near {
                month,
                day,
                n,
                weekday,
            } => Date::new(year, month, day).and_then(|d| d.nth_weekday(n.into(), weekday)),
            YearDay::Easter { offset } => {
                western_easter(year).and_then(|d| d.checked_add(i64::from(offset).days()))
            }
            YearDay::OrthodoxEaster { offset } => {
                orthodox_easter(year).and_then(|d| d.checked_add(i64::from(offset).days()))
            }
        }
        .ok()
    }
}

fn invalid(reason: &'static str) -> Error {
    Error::InvalidHolidayRule { reason }
}

fn check_month(month: i8) -> Result<(), Error> {
    if (1..=12).contains(&month) {
        Ok(())
    } else {
        Err(invalid("month must be from 1 to 12"))
    }
}

fn check_month_day(month: i8, day: i8) -> Result<(), Error> {
    check_month(month)?;
    // 2000 is a leap year, so it has every month and day.
    Date::new(2000, month, day)
        .map(|_| ())
        .map_err(|_| invalid("the month does not have that day"))
}

fn check_offset(offset: i16) -> Result<(), Error> {
    if (-MAX_EASTER_OFFSET..=MAX_EASTER_OFFSET).contains(&offset) {
        Ok(())
    } else {
        Err(invalid("offset must be from -100 to 100 days"))
    }
}

/// Easter Sunday by the Gregorian rules: the Sunday after the first full moon
/// from 21 March on, where the full moon is that of the church's tables.
fn western_easter(year: i16) -> Result<Date, jiff::Error> {
    let y = i32::from(year);
    let (golden, century) = (y.rem_euclid(19), y.div_euclid(100));
    // Leap days the Gregorian calendar leaves out, and the moon's drift.
    let solar = century - century.div_euclid(4);
    let lunar = (century - (century + 8).div_euclid(25) + 1).div_euclid(3);
    let mut moon = (19 * golden + solar - lunar + 15).rem_euclid(30);
    // The tables move the latest full moons forward by a day.
    if moon == 29 || (moon == 28 && golden > 10) {
        moon -= 1;
    }
    Date::new(year, 3, 21)?
        .checked_add(moon.days())?
        .nth_weekday(1, Weekday::Sunday)
}

/// Easter Sunday by the Julian rules, as a Gregorian date.
fn orthodox_easter(year: i16) -> Result<Date, jiff::Error> {
    let y = i32::from(year);
    let moon = (19 * y.rem_euclid(19) + 15) % 30;
    let julian_lag = y.div_euclid(100) - y.div_euclid(400) - 2;
    Date::new(year, 3, 21)?
        .checked_add((moon + julian_lag).days())?
        .nth_weekday(1, Weekday::Sunday)
}

/// Where a holiday on a weekend is observed. The default is
/// [`Observed::None`].
///
/// A holiday only moves to a day that is neither on the weekend nor already a
/// holiday. Holidays that fall on other days keep their dates, and those on
/// the weekend then move in date order.
///
/// # Examples
///
/// ```
/// use jiff::civil::date;
/// use workclock::{HolidayRules, Holidays, Observed, RecurringHoliday};
///
/// // In 2021 Christmas Day is a Saturday and Boxing Day a Sunday.
/// let christmas = [RecurringHoliday::fixed(12, 25)?, RecurringHoliday::fixed(12, 26)?];
/// let rules = HolidayRules::new(christmas).observed(Observed::Next);
/// let mondays_off = Holidays::new([date(2021, 12, 27), date(2021, 12, 28)]);
/// assert_eq!(rules.expand([2021]), mondays_off);
/// # Ok::<(), workclock::Error>(())
/// ```
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Observed {
    /// On its own date.
    #[default]
    None,
    /// On the closest free day, and on the later one if two are equally close.
    Nearest,
    /// On the next free day.
    Next,
    /// On the previous free day.
    Previous,
}

/// Recurring holidays, and where those on a weekend are observed.
///
/// [`expand`](Self::expand) turns them into [`Holidays`] for the years a
/// schedule needs.
///
/// # Examples
///
/// The bank holidays of England and Wales:
///
/// ```
/// use jiff::civil::{date, Weekday::Monday};
/// use workclock::{HolidayRules, Holidays, Observed, RecurringHoliday};
///
/// let england = HolidayRules::new([
///     RecurringHoliday::fixed(1, 1)?,
///     RecurringHoliday::easter(-2)?,
///     RecurringHoliday::easter(1)?,
///     RecurringHoliday::nth_weekday(5, 1, Monday)?,
///     RecurringHoliday::last_weekday(5, Monday)?,
///     RecurringHoliday::last_weekday(8, Monday)?,
///     RecurringHoliday::fixed(12, 25)?,
///     RecurringHoliday::fixed(12, 26)?,
/// ])
/// .observed(Observed::Next);
///
/// let in_2026 = Holidays::new([
///     date(2026, 1, 1),
///     date(2026, 4, 3),
///     date(2026, 4, 6),
///     date(2026, 5, 4),
///     date(2026, 5, 25),
///     date(2026, 8, 31),
///     date(2026, 12, 25),
///     date(2026, 12, 28),
/// ]);
/// assert_eq!(england.expand([2026]), in_2026);
/// # Ok::<(), workclock::Error>(())
/// ```
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct HolidayRules {
    holidays: Vec<RecurringHoliday>,
    observed: Observed,
    weekend: Weekdays,
}

impl HolidayRules {
    /// Creates a set of recurring holidays, each on its own date.
    ///
    /// # Examples
    ///
    /// ```
    /// use workclock::{HolidayRules, RecurringHoliday};
    ///
    /// let rules = HolidayRules::new([RecurringHoliday::fixed(12, 25)?]);
    /// # Ok::<(), workclock::Error>(())
    /// ```
    #[must_use]
    pub fn new(holidays: impl IntoIterator<Item = RecurringHoliday>) -> Self {
        Self {
            holidays: holidays.into_iter().collect(),
            observed: Observed::None,
            weekend: [Weekday::Saturday, Weekday::Sunday].into_iter().collect(),
        }
    }

    /// Sets where holidays on a weekend are observed.
    ///
    /// # Examples
    ///
    /// ```
    /// use jiff::civil::date;
    /// use workclock::{HolidayRules, Holidays, Observed, RecurringHoliday};
    ///
    /// // 1 January 2022 is a Saturday, so it is observed the year before.
    /// let rules = HolidayRules::new([RecurringHoliday::fixed(1, 1)?])
    ///     .observed(Observed::Nearest);
    /// let in_2021 = Holidays::new([date(2021, 1, 1), date(2021, 12, 31)]);
    /// assert_eq!(rules.expand([2021]), in_2021);
    /// assert_eq!(rules.expand([2022]), Holidays::new([]));
    /// # Ok::<(), workclock::Error>(())
    /// ```
    #[must_use]
    pub fn observed(mut self, observed: Observed) -> Self {
        self.observed = observed;
        self
    }

    /// Sets the days that count as the weekend, which are Saturday and Sunday
    /// by default.
    ///
    /// # Errors
    ///
    /// [`Error::InvalidHolidayRule`] if `days` is every day of the week, which
    /// leaves no day to move a holiday to.
    ///
    /// # Examples
    ///
    /// ```
    /// use jiff::civil::Weekday::{Friday, Saturday};
    /// use workclock::{HolidayRules, Observed, RecurringHoliday};
    ///
    /// let rules = HolidayRules::new([RecurringHoliday::fixed(1, 1)?])
    ///     .observed(Observed::Next)
    ///     .weekend([Friday, Saturday].into_iter().collect())?;
    /// # Ok::<(), workclock::Error>(())
    /// ```
    pub fn weekend(mut self, days: Weekdays) -> Result<Self, Error> {
        if days == Weekdays::ALL {
            return Err(invalid("the weekend must leave a day of the week free"));
        }
        self.weekend = days;
        Ok(self)
    }

    /// Returns the holidays whose dates, once observed, fall in `years`.
    ///
    /// `years` holds every year to include, so `[2026, 2030]` means only those
    /// two; pass `2026..=2030` for all five. The `years` of a schedule document
    /// is a `[first, last]` pair instead.
    ///
    /// The years next to each one are worked out too, so a holiday observed
    /// across New Year is included in the year it is observed in. Years outside
    /// -9999 to 9999 have no dates. Each date extends the search bound of a
    /// schedule by seven days, so expand only the years it needs.
    ///
    /// # Examples
    ///
    /// ```
    /// use jiff::civil::{date, time};
    /// use workclock::{HolidayRules, RecurringHoliday, Schedule, Weekdays, WorkDay};
    ///
    /// let christmas = HolidayRules::new([RecurringHoliday::fixed(12, 25)?]);
    /// let office = Schedule::builder()
    ///     .rule(WorkDay::new(time(9, 0, 0, 0), time(17, 0, 0, 0), Weekdays::MON_TO_FRI))
    ///     .rule(christmas.expand(2026..=2030))
    ///     .build()?;
    /// assert!(!office.is_business_day(date(2028, 12, 25)));
    /// # Ok::<(), workclock::Error>(())
    /// ```
    #[must_use]
    pub fn expand(&self, years: impl IntoIterator<Item = i16>) -> Holidays {
        let years: BTreeSet<i16> = years.into_iter().collect();
        let nearby: BTreeSet<i16> = years
            .iter()
            .flat_map(|y| y.saturating_sub(1)..=y.saturating_add(1))
            .collect();
        let dates: BTreeSet<Date> = nearby
            .into_iter()
            .flat_map(|year| self.holidays.iter().filter_map(move |h| h.date_in(year)))
            .collect();
        Holidays::new(
            self.observe(dates)
                .into_iter()
                .filter(|date| years.contains(&date.year())),
        )
    }

    fn observe(&self, dates: BTreeSet<Date>) -> BTreeSet<Date> {
        if self.observed == Observed::None {
            return dates;
        }
        let (weekend, mut taken): (BTreeSet<Date>, BTreeSet<Date>) = dates
            .into_iter()
            .partition(|date| self.weekend.contains(date.weekday()));
        // No day becomes free again and the dates are in order, so a search
        // jumps over the days that the one before found taken.
        let (mut after, mut before) = (Some(Date::MIN), (Date::MIN, None));
        for date in weekend {
            let free = |d: &Date| !self.weekend.contains(d.weekday()) && !taken.contains(d);
            let next = || {
                let start = after.map(|found| date.max(found));
                successors(start, |d| d.tomorrow().ok()).find(free)
            };
            let previous = || {
                let (last, found) = before;
                let step = |&d: &Date| if d == last { found } else { d.yesterday().ok() };
                (date, successors(Some(date), step).find(free))
            };
            let observed = match self.observed {
                Observed::None => Some(date),
                Observed::Next => {
                    after = next();
                    after
                }
                Observed::Previous => {
                    before = previous();
                    before.1
                }
                Observed::Nearest => {
                    after = next();
                    before = previous();
                    before
                        .1
                        .into_iter()
                        .chain(after)
                        .min_by_key(|&d| (date.duration_until(d).abs(), Reverse(d)))
                }
            };
            taken.extend(observed);
        }
        taken
    }
}
