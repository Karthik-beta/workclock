// SPDX-FileCopyrightText: 2026 Karthik P
// SPDX-License-Identifier: MIT

use serde::Deserialize;
use workclock::RecurringHoliday;

use super::{check_year, Day, ParseError};

#[derive(Deserialize)]
#[cfg_attr(test, derive(serde::Serialize))]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub(super) enum Recurring {
    Fixed(Fixed),
    NthWeekday(Nth),
    LastWeekday(LastWeekday),
    WeekdayBefore(Near),
    WeekdayAfter(Near),
    Easter(Easter),
    OrthodoxEaster(Easter),
}

#[derive(Deserialize)]
#[cfg_attr(test, derive(serde::Serialize))]
#[serde(deny_unknown_fields)]
pub(super) struct Fixed {
    month: i8,
    day: i8,
    first_year: Option<i16>,
    last_year: Option<i16>,
}

#[derive(Deserialize)]
#[cfg_attr(test, derive(serde::Serialize))]
#[serde(deny_unknown_fields)]
pub(super) struct Nth {
    month: i8,
    n: i8,
    weekday: Day,
    first_year: Option<i16>,
    last_year: Option<i16>,
}

#[derive(Deserialize)]
#[cfg_attr(test, derive(serde::Serialize))]
#[serde(deny_unknown_fields)]
pub(super) struct LastWeekday {
    month: i8,
    weekday: Day,
    first_year: Option<i16>,
    last_year: Option<i16>,
}

#[derive(Deserialize)]
#[cfg_attr(test, derive(serde::Serialize))]
#[serde(deny_unknown_fields)]
pub(super) struct Near {
    month: i8,
    day: i8,
    weekday: Day,
    first_year: Option<i16>,
    last_year: Option<i16>,
}

#[derive(Deserialize)]
#[cfg_attr(test, derive(serde::Serialize))]
#[serde(deny_unknown_fields)]
pub(super) struct Easter {
    offset: i16,
    first_year: Option<i16>,
    last_year: Option<i16>,
}

impl Recurring {
    pub(super) fn build(self) -> Result<RecurringHoliday, ParseError> {
        let (rule, first, last) = match self {
            Self::Fixed(r) => (
                RecurringHoliday::fixed(r.month, r.day),
                r.first_year,
                r.last_year,
            ),
            Self::NthWeekday(r) => (
                RecurringHoliday::nth_weekday(r.month, r.n, r.weekday.into()),
                r.first_year,
                r.last_year,
            ),
            Self::LastWeekday(r) => (
                RecurringHoliday::last_weekday(r.month, r.weekday.into()),
                r.first_year,
                r.last_year,
            ),
            Self::WeekdayBefore(r) => (
                RecurringHoliday::weekday_before(r.month, r.day, r.weekday.into()),
                r.first_year,
                r.last_year,
            ),
            Self::WeekdayAfter(r) => (
                RecurringHoliday::weekday_after(r.month, r.day, r.weekday.into()),
                r.first_year,
                r.last_year,
            ),
            Self::Easter(r) => (
                RecurringHoliday::easter(r.offset),
                r.first_year,
                r.last_year,
            ),
            Self::OrthodoxEaster(r) => (
                RecurringHoliday::orthodox_easter(r.offset),
                r.first_year,
                r.last_year,
            ),
        };
        let mut rule = rule?;
        if let Some(first) = first {
            check_year(first)?;
            rule = rule.first_year(first);
        }
        if let Some(last) = last {
            check_year(last)?;
            rule = rule.last_year(last);
        }
        Ok(rule)
    }
}
