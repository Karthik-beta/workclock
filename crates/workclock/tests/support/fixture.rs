// SPDX-FileCopyrightText: 2026 Karthik P
// SPDX-License-Identifier: MIT

//! Loader for `tests/fixtures/design_examples.json`.

use std::collections::BTreeMap;
use std::ops::Range;

use jiff::civil::{Date, Time};
use jiff::Timestamp;
use serde::{Deserialize, Serialize};

use super::spec::ScheduleSpec;

pub const PATH: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../tests/fixtures/design_examples.json"
);

#[derive(Debug, Deserialize)]
pub struct Fixture {
    pub schedules: BTreeMap<String, ScheduleSpec>,
    pub cases: Vec<Case>,
}

#[derive(Debug, Deserialize)]
pub struct Case {
    pub id: String,
    pub schedule: String,
    #[serde(flatten)]
    pub op: Op,
    pub expect: Expect,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum Op {
    Between {
        a: String,
        b: String,
    },
    Add {
        t: String,
        seconds: i64,
    },
    Sub {
        t: String,
        seconds: i64,
    },
    NextPeriod {
        t: String,
    },
    PreviousPeriod {
        t: String,
    },
    IsWorking {
        t: String,
    },
    Status {
        t: String,
    },
    NextChange {
        t: String,
    },
    PreviousChange {
        t: String,
    },
    Periods {
        a: String,
        b: String,
    },
    HoursOn {
        date: String,
    },
    IsBusinessDay {
        date: String,
    },
    BusinessDays {
        a: String,
        b: String,
    },
    AddBusinessDays {
        date: String,
        n: i64,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        roll: Option<String>,
    },
    BusinessDateOf {
        t: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        cutoff: Option<String>,
    },
    Build,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Expect {
    Seconds(i64),
    Instant(String),
    Period([String; 2]),
    Working(bool),
    Status {
        is_open: bool,
        change: Option<String>,
    },
    Change(Option<String>),
    Periods(Vec<[String; 2]>),
    BusinessDay(bool),
    Count(i64),
    Date(String),
    Error(String),
}

/// What an operation returned, in the form the fixture expects.
#[derive(Debug, PartialEq)]
pub enum Outcome {
    Seconds(i64),
    Instant(Timestamp),
    Period(Range<Timestamp>),
    Working(bool),
    /// Whether it is open, and the next change.
    Status(bool, Option<Timestamp>),
    Change(Option<Timestamp>),
    Periods(Vec<Range<Timestamp>>),
    BusinessDay(bool),
    Count(i64),
    Date(Date),
    Built,
}

impl Case {
    /// The expected outcome, or the fixture's name for the expected error.
    pub fn expected(&self) -> Result<Outcome, &str> {
        match &self.expect {
            Expect::Seconds(s) => Ok(Outcome::Seconds(*s)),
            Expect::Instant(t) => Ok(Outcome::Instant(instant(t))),
            Expect::Period([start, end]) => Ok(Outcome::Period(instant(start)..instant(end))),
            Expect::Working(w) => Ok(Outcome::Working(*w)),
            Expect::Status { is_open, change } => {
                Ok(Outcome::Status(*is_open, change.as_deref().map(instant)))
            }
            Expect::Change(t) => Ok(Outcome::Change(t.as_deref().map(instant))),
            Expect::Periods(periods) => Ok(Outcome::Periods(
                periods
                    .iter()
                    .map(|[start, end]| instant(start)..instant(end))
                    .collect(),
            )),
            Expect::BusinessDay(b) => Ok(Outcome::BusinessDay(*b)),
            Expect::Count(n) => Ok(Outcome::Count(*n)),
            Expect::Date(d) => Ok(Outcome::Date(date(d))),
            Expect::Error(e) => Err(e),
        }
    }
}

pub fn instant(s: &str) -> Timestamp {
    s.parse().expect("fixture instant is RFC 3339")
}

pub fn date(s: &str) -> Date {
    s.parse().expect("fixture date is YYYY-MM-DD")
}

pub fn time(s: &str) -> Time {
    s.parse().expect("fixture time is HH:MM")
}

pub fn load() -> Fixture {
    let text = std::fs::read_to_string(PATH).expect("fixture file is readable");
    serde_json::from_str(&text).expect("fixture file is valid")
}
