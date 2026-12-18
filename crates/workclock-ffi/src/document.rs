// SPDX-FileCopyrightText: 2026 Karthik P
// SPDX-License-Identifier: MIT

use std::{fmt, marker::PhantomData};

use jiff::civil::{Date, Time, Weekday};
use jiff::ToSpan;
use serde::de::{value::MapAccessDeserializer, MapAccess, Visitor};
use serde::{Deserialize, Deserializer};
use workclock::{Break, HolidayRules, Holidays, Observed, Schedule, SpecialDay, Weekdays, WorkDay};

use crate::{ParseError, ParsedSchedule};

mod recurring;
use recurring::Recurring;

const MAX_DEPTH: usize = 8;
const MAX_NODES: usize = 31;
const MAX_RULES: usize = 128;
const MAX_DATES: usize = 8192;
const MAX_YEARS: usize = 128;

// Serde also accepts sequences for structs. Require maps where the wire
// format calls for JSON objects, while preserving duplicate-field detection.
#[cfg_attr(test, derive(serde::Serialize), serde(transparent))]
pub(crate) struct Object<T>(pub(crate) T);

impl<'de, T: Deserialize<'de>> Deserialize<'de> for Object<T> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct ObjectVisitor<T>(PhantomData<T>);

        impl<'de, T: Deserialize<'de>> Visitor<'de> for ObjectVisitor<T> {
            type Value = Object<T>;

            fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter.write_str("a JSON object")
            }

            fn visit_map<M: MapAccess<'de>>(self, map: M) -> Result<Self::Value, M::Error> {
                T::deserialize(MapAccessDeserializer::new(map)).map(Object)
            }
        }

        deserializer.deserialize_map(ObjectVisitor(PhantomData))
    }
}

#[derive(Deserialize)]
#[cfg_attr(test, derive(serde::Serialize))]
#[serde(deny_unknown_fields)]
pub(crate) struct Document {
    spec: i64,
    schedule: Object<Node>,
}

#[derive(Deserialize)]
#[cfg_attr(test, derive(serde::Serialize))]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
enum Node {
    Rules(RuleSchedule),
    Combined {
        left: Box<Object<Node>>,
        op: Operator,
        right: Box<Object<Node>>,
    },
}

#[derive(Deserialize)]
#[cfg_attr(test, derive(serde::Serialize))]
#[serde(rename_all = "snake_case")]
enum Operator {
    Intersect,
    Union,
    Minus,
}

#[derive(Deserialize)]
#[cfg_attr(test, derive(serde::Serialize))]
#[serde(deny_unknown_fields)]
struct RuleSchedule {
    zone: String,
    #[serde(default)]
    workdays: Vec<Object<Hours>>,
    #[serde(default)]
    breaks: Vec<Object<Hours>>,
    #[serde(default)]
    holidays: Vec<Object<Holiday>>,
    #[serde(default)]
    specialdays: Vec<Object<Special>>,
    #[serde(default)]
    holiday_rules: Vec<Object<HolidayGroup>>,
}

#[derive(Deserialize)]
#[cfg_attr(test, derive(serde::Serialize))]
#[serde(deny_unknown_fields)]
struct Hours {
    start: String,
    end: String,
    days: Vec<Day>,
    zone: Option<String>,
}

#[derive(Deserialize)]
#[cfg_attr(test, derive(serde::Serialize))]
#[serde(deny_unknown_fields)]
struct Holiday {
    #[serde(default)]
    dates: Vec<String>,
    #[serde(default)]
    ranges: Vec<[String; 2]>,
    zone: Option<String>,
}

#[derive(Deserialize)]
#[cfg_attr(test, derive(serde::Serialize))]
#[serde(deny_unknown_fields)]
struct Special {
    start: String,
    end: String,
    dates: Vec<String>,
    zone: Option<String>,
}

#[derive(Deserialize)]
#[cfg_attr(test, derive(serde::Serialize))]
#[serde(deny_unknown_fields)]
pub(super) struct HolidayGroup {
    holidays: Vec<Object<Recurring>>,
    years: [i16; 2],
    #[serde(default)]
    observed: Observation,
    weekend: Option<Vec<Day>>,
    zone: Option<String>,
}

#[derive(Deserialize, Default)]
#[cfg_attr(test, derive(serde::Serialize))]
#[serde(rename_all = "snake_case")]
enum Observation {
    #[default]
    None,
    Nearest,
    Next,
    Previous,
}

#[derive(Deserialize, Clone, Copy)]
#[cfg_attr(test, derive(serde::Serialize))]
#[serde(rename_all = "lowercase")]
enum Day {
    Mon,
    Tue,
    Wed,
    Thu,
    Fri,
    Sat,
    Sun,
}

impl From<Day> for Weekday {
    fn from(day: Day) -> Self {
        match day {
            Day::Mon => Self::Monday,
            Day::Tue => Self::Tuesday,
            Day::Wed => Self::Wednesday,
            Day::Thu => Self::Thursday,
            Day::Fri => Self::Friday,
            Day::Sat => Self::Saturday,
            Day::Sun => Self::Sunday,
        }
    }
}

struct Budget {
    nodes: usize,
    rules: usize,
    dates: usize,
}

fn spend(remaining: &mut usize, cost: usize, error: &'static str) -> Result<(), ParseError> {
    *remaining = remaining
        .checked_sub(cost)
        .ok_or(ParseError::Limit(error))?;
    Ok(())
}

impl Document {
    pub(crate) fn build(self) -> Result<ParsedSchedule, ParseError> {
        if self.spec != 1 {
            return Err(ParseError::UnsupportedVersion(self.spec));
        }
        self.schedule.0.build(
            1,
            &mut Budget {
                nodes: MAX_NODES,
                rules: MAX_RULES,
                dates: MAX_DATES,
            },
        )
    }
}

impl Node {
    fn build(self, depth: usize, budget: &mut Budget) -> Result<ParsedSchedule, ParseError> {
        if depth > MAX_DEPTH {
            return Err(ParseError::Limit("schedule tree exceeds 8 levels"));
        }
        spend(&mut budget.nodes, 1, "schedule tree exceeds 31 nodes")?;
        match self {
            Self::Rules(rules) => Ok(ParsedSchedule::Schedule(rules.build(budget)?)),
            Self::Combined { left, op, right } => {
                let left = workclock::CombinedSchedule::from(left.0.build(depth + 1, budget)?);
                let right = right.0.build(depth + 1, budget)?;
                let combined = match op {
                    Operator::Intersect => left.intersect(right),
                    Operator::Union => left.union(right),
                    Operator::Minus => left.minus(right),
                };
                Ok(ParsedSchedule::Combined(combined))
            }
        }
    }
}

impl RuleSchedule {
    fn build(self, budget: &mut Budget) -> Result<Schedule, ParseError> {
        let count = self.workdays.len()
            + self.breaks.len()
            + self.holidays.len()
            + self.specialdays.len()
            + self.holiday_rules.len();
        spend(&mut budget.rules, count, "schedule exceeds 128 rules")?;
        let mut builder = Schedule::builder().time_zone(self.zone);
        for Object(hours) in self.workdays {
            let mut rule = WorkDay::new(time(&hours.start)?, time(&hours.end)?, days(hours.days)?);
            if let Some(zone) = hours.zone {
                rule = rule.time_zone(zone);
            }
            builder = builder.rule(rule);
        }
        for Object(hours) in self.breaks {
            let mut rule = Break::new(time(&hours.start)?, time(&hours.end)?, days(hours.days)?);
            if let Some(zone) = hours.zone {
                rule = rule.time_zone(zone);
            }
            builder = builder.rule(rule);
        }
        for Object(holiday) in self.holidays {
            builder = builder.rule(holiday.build(budget)?);
        }
        for Object(special) in self.specialdays {
            let mut rule = SpecialDay::new(
                time(&special.start)?,
                time(&special.end)?,
                dates(&special.dates, budget)?,
            );
            if let Some(zone) = special.zone {
                rule = rule.time_zone(zone);
            }
            builder = builder.rule(rule);
        }
        for Object(group) in self.holiday_rules {
            builder = builder.rule(group.build(budget)?);
        }
        Ok(builder.build()?)
    }
}

impl Holiday {
    fn build(self, budget: &mut Budget) -> Result<Holidays, ParseError> {
        let mut dates = dates(&self.dates, budget)?;
        for [start, end] in &self.ranges {
            let (start, end) = (date(start)?, date(end)?);
            let count = usize::try_from(start.duration_until(end).as_secs() / 86_400)
                .map_err(|_| ParseError::Invalid("holiday range start is after its end"))?
                + 1;
            spend(
                &mut budget.dates,
                count,
                "schedule exceeds 8192 date entries",
            )?;
            dates.extend(start.series(1.days()).take(count));
        }
        let mut rule = Holidays::new(dates);
        if let Some(zone) = self.zone {
            rule = rule.time_zone(zone);
        }
        Ok(rule)
    }
}

impl HolidayGroup {
    pub(super) fn expand_request(self) -> Result<Holidays, ParseError> {
        if self.zone.is_some() {
            return Err(ParseError::Invalid(
                "holiday expansion does not take a zone",
            ));
        }
        self.build(&mut Budget {
            nodes: MAX_NODES,
            rules: MAX_RULES - 1,
            dates: MAX_DATES,
        })
    }

    fn build(self, budget: &mut Budget) -> Result<Holidays, ParseError> {
        let [first, last] = self.years;
        check_year(first)?;
        check_year(last)?;
        let count = usize::try_from(i32::from(last) - i32::from(first))
            .map_err(|_| ParseError::Invalid("holiday rule years start is after its end"))?
            + 1;
        if count > MAX_YEARS {
            return Err(ParseError::Limit("holiday rule years exceeds 128 years"));
        }
        spend(
            &mut budget.rules,
            self.holidays.len(),
            "schedule exceeds 128 rules",
        )?;
        // Expansion examines one adjacent year at either end. Charge for each
        // candidate before asking the engine to expand or observe it.
        spend(
            &mut budget.dates,
            (count + 2) * self.holidays.len(),
            "schedule exceeds 8192 date entries",
        )?;
        let rules = self
            .holidays
            .into_iter()
            .map(|Object(rule)| rule.build())
            .collect::<Result<Vec<_>, _>>()?;
        let observed = match self.observed {
            Observation::None => Observed::None,
            Observation::Nearest => Observed::Nearest,
            Observation::Next => Observed::Next,
            Observation::Previous => Observed::Previous,
        };
        let mut group = HolidayRules::new(rules).observed(observed);
        if let Some(weekend) = self.weekend {
            group = group.weekend(days(weekend)?)?;
        }
        let mut holidays = group.expand(first..=last);
        if let Some(zone) = self.zone {
            holidays = holidays.time_zone(zone);
        }
        Ok(holidays)
    }
}

fn check_year(year: i16) -> Result<(), ParseError> {
    if !(-9999..=9999).contains(&year) {
        return Err(ParseError::Invalid(
            "holiday rule year must be between -9999 and 9999",
        ));
    }
    Ok(())
}

fn days(days: Vec<Day>) -> Result<Weekdays, ParseError> {
    if days.len() > 7 {
        return Err(ParseError::Limit("weekday list exceeds 7 entries"));
    }
    Ok(days.into_iter().map(Weekday::from).collect())
}

fn dates(values: &[String], budget: &mut Budget) -> Result<Vec<Date>, ParseError> {
    spend(
        &mut budget.dates,
        values.len(),
        "schedule exceeds 8192 date entries",
    )?;
    values.iter().map(|value| date(value)).collect()
}

pub(super) fn date(value: &str) -> Result<Date, ParseError> {
    const INVALID_DATE: &str = "expected a calendar date in YYYY-MM-DD or -YYYYYY-MM-DD form";
    let date: Date = value
        .parse()
        .map_err(|_| ParseError::Invalid(INVALID_DATE))?;
    if date.to_string() != value {
        return Err(ParseError::Invalid(INVALID_DATE));
    }
    Ok(date)
}

pub(super) fn time(value: &str) -> Result<Time, ParseError> {
    const INVALID_TIME: &str = "expected a wall-clock time in HH:MM or HH:MM:SS[.fraction] form";
    let (whole, fraction) = value.split_once('.').unwrap_or((value, ""));
    let shape = match whole.as_bytes() {
        [h1, h2, b':', m1, m2] => {
            value == whole && [h1, h2, m1, m2].iter().all(|b| b.is_ascii_digit())
        }
        [h1, h2, b':', m1, m2, b':', b'0'..=b'5', s2] => {
            [h1, h2, m1, m2, s2].iter().all(|b| b.is_ascii_digit())
                && (value == whole
                    || ((1..=9).contains(&fraction.len())
                        && fraction.bytes().all(|b| b.is_ascii_digit())))
        }
        _ => false,
    };
    if !shape {
        return Err(ParseError::Invalid(INVALID_TIME));
    }
    value.parse().map_err(|_| ParseError::Invalid(INVALID_TIME))
}

#[cfg(test)]
mod tests;
