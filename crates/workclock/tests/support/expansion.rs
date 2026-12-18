// SPDX-FileCopyrightText: 2026 Karthik P
// SPDX-License-Identifier: MIT

//! Build recurring holiday rules from the shared fixture format.

use jiff::civil::Weekday;
use serde::Deserialize;
use workclock::{Error, HolidayRules, Observed, RecurringHoliday, Weekdays};

#[derive(Clone, Debug, Deserialize)]
pub struct RulesSpec {
    pub holidays: Vec<HolidaySpec>,
    #[serde(default)]
    pub observed: ObservedSpec,
    #[serde(default = "saturday_and_sunday")]
    pub weekend: Vec<DaySpec>,
}

#[derive(Clone, Copy, Debug, Default, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ObservedSpec {
    #[default]
    None,
    Nearest,
    Next,
    Previous,
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DaySpec {
    Mon,
    Tue,
    Wed,
    Thu,
    Fri,
    Sat,
    Sun,
}

#[derive(Clone, Debug, Deserialize)]
pub struct HolidaySpec {
    #[serde(flatten)]
    pub kind: Kind,
    pub first_year: Option<i16>,
    pub last_year: Option<i16>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Kind {
    Fixed {
        month: i8,
        day: i8,
    },
    NthWeekday {
        month: i8,
        n: i8,
        weekday: DaySpec,
    },
    LastWeekday {
        month: i8,
        weekday: DaySpec,
    },
    WeekdayBefore {
        month: i8,
        day: i8,
        weekday: DaySpec,
    },
    WeekdayAfter {
        month: i8,
        day: i8,
        weekday: DaySpec,
    },
    Easter {
        offset: i16,
    },
    OrthodoxEaster {
        offset: i16,
    },
}

pub(super) fn saturday_and_sunday() -> Vec<DaySpec> {
    vec![DaySpec::Sat, DaySpec::Sun]
}

impl DaySpec {
    pub fn weekday(self) -> Weekday {
        Weekday::from_monday_zero_offset(self as i8).unwrap()
    }
}

impl HolidaySpec {
    fn build(&self) -> Result<RecurringHoliday, Error> {
        let mut holiday = match self.kind {
            Kind::Fixed { month, day } => RecurringHoliday::fixed(month, day),
            Kind::NthWeekday { month, n, weekday } => {
                RecurringHoliday::nth_weekday(month, n, weekday.weekday())
            }
            Kind::LastWeekday { month, weekday } => {
                RecurringHoliday::last_weekday(month, weekday.weekday())
            }
            Kind::WeekdayBefore {
                month,
                day,
                weekday,
            } => RecurringHoliday::weekday_before(month, day, weekday.weekday()),
            Kind::WeekdayAfter {
                month,
                day,
                weekday,
            } => RecurringHoliday::weekday_after(month, day, weekday.weekday()),
            Kind::Easter { offset } => RecurringHoliday::easter(offset),
            Kind::OrthodoxEaster { offset } => RecurringHoliday::orthodox_easter(offset),
        }?;
        if let Some(year) = self.first_year {
            holiday = holiday.first_year(year);
        }
        if let Some(year) = self.last_year {
            holiday = holiday.last_year(year);
        }
        Ok(holiday)
    }
}

impl RulesSpec {
    pub fn weekend(&self) -> Weekdays {
        self.weekend.iter().map(|day| day.weekday()).collect()
    }

    pub fn build(&self) -> Result<HolidayRules, Error> {
        let holidays = self
            .holidays
            .iter()
            .map(HolidaySpec::build)
            .collect::<Result<Vec<_>, _>>()?;
        HolidayRules::new(holidays)
            .observed(match self.observed {
                ObservedSpec::None => Observed::None,
                ObservedSpec::Nearest => Observed::Nearest,
                ObservedSpec::Next => Observed::Next,
                ObservedSpec::Previous => Observed::Previous,
            })
            .weekend(self.weekend())
    }
}
