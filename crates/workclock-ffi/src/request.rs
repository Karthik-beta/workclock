// SPDX-FileCopyrightText: 2026 Karthik P
// SPDX-License-Identifier: MIT

use std::ops::Range;

use jiff::{SignedDuration, Timestamp};
use serde::Deserialize;
use serde_json::{json, Value};
use workclock::{Roll, Schedule, Status};

use crate::document::{date, time, HolidayGroup, Object};
use crate::{ParseError, ParsedSchedule};

pub(super) const MAX_REQUEST_BYTES: usize = 65_536;
const MAX_PERIODS: usize = 8_192;

#[derive(Deserialize)]
#[serde(
    tag = "op",
    content = "input",
    rename_all = "snake_case",
    deny_unknown_fields
)]
enum Request {
    Add(Object<Shift>),
    Sub(Object<Shift>),
    Between(Object<Pair>),
    Periods(Object<Pair>),
    IsWorking(Object<At>),
    Status(Object<At>),
    NextPeriod(Object<At>),
    PreviousPeriod(Object<At>),
    NextChange(Object<At>),
    PreviousChange(Object<At>),
    HoursOn(Object<On>),
    IsBusinessDay(Object<On>),
    BusinessDays(Object<Pair>),
    AddBusinessDays(Object<MoveDate>),
    BusinessDateOf(Object<Cutoff>),
    ExpandHolidays(Object<HolidayGroup>),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct At {
    t: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Shift {
    t: String,
    seconds: i64,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Pair {
    a: String,
    b: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct On {
    date: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct MoveDate {
    date: String,
    n: i64,
    #[serde(default)]
    roll: DateRoll,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "snake_case")]
enum DateRoll {
    #[default]
    Following,
    Preceding,
    ModifiedFollowing,
    ModifiedPreceding,
}

impl From<DateRoll> for Roll {
    fn from(roll: DateRoll) -> Self {
        match roll {
            DateRoll::Following => Self::Following,
            DateRoll::Preceding => Self::Preceding,
            DateRoll::ModifiedFollowing => Self::ModifiedFollowing,
            DateRoll::ModifiedPreceding => Self::ModifiedPreceding,
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Cutoff {
    t: String,
    cutoff: Option<String>,
}

pub(super) struct Failure(pub(super) &'static str);

impl Failure {
    pub(super) fn json(self) -> Value {
        json!({ "error": self.0 })
    }
}

impl From<ParseError> for Failure {
    fn from(error: ParseError) -> Self {
        match error {
            ParseError::Json(_) => Self("invalid_json"),
            ParseError::UnsupportedVersion(_) => Self("unsupported_version"),
            ParseError::Limit(_) => Self("limit_exceeded"),
            ParseError::Invalid(_) => Self("invalid_value"),
            ParseError::Schedule(error) => error.into(),
        }
    }
}

impl From<workclock::Error> for Failure {
    fn from(error: workclock::Error) -> Self {
        match error {
            workclock::Error::NoWorkingTime => Self("no_working_time"),
            workclock::Error::OutOfRange => Self("out_of_range"),
            workclock::Error::UnknownZone { .. } => Self("unknown_zone"),
            workclock::Error::InvalidHolidayRule { .. } => Self("invalid_holiday_rule"),
            _ => Self("internal_error"),
        }
    }
}

/// The safe request decoder and dispatcher exercised by the JSON fuzzer.
pub fn execute_request(schedule: Option<&ParsedSchedule>, bytes: &[u8]) -> Value {
    decode_and_run(schedule, bytes).unwrap_or_else(Failure::json)
}

fn decode_and_run(schedule: Option<&ParsedSchedule>, bytes: &[u8]) -> Result<Value, Failure> {
    if bytes.len() > MAX_REQUEST_BYTES {
        return Err(Failure("limit_exceeded"));
    }
    let Object(request) =
        serde_json::from_slice::<Object<Request>>(bytes).map_err(|_| Failure("invalid_json"))?;
    request.run(schedule)
}

impl Request {
    fn run(self, schedule: Option<&ParsedSchedule>) -> Result<Value, Failure> {
        macro_rules! call {
            ($method:ident($($arg:expr),*)) => {
                match schedule.ok_or(Failure("invalid_argument"))? {
                    ParsedSchedule::Schedule(rules) => rules.$method($($arg),*),
                    ParsedSchedule::Combined(combined) => combined.$method($($arg),*),
                }
            };
        }

        Ok(match self {
            Self::Add(Object(Shift { t, seconds })) => {
                let result = call!(add(instant(&t)?, SignedDuration::from_secs(seconds)))?;
                json!({ "instant": result.to_string() })
            }
            Self::Sub(Object(Shift { t, seconds })) => {
                let result = call!(sub(instant(&t)?, SignedDuration::from_secs(seconds)))?;
                json!({ "instant": result.to_string() })
            }
            Self::Between(Object(Pair { a, b })) => {
                json!({ "seconds": call!(between(instant(&a)?, instant(&b)?)).as_secs() })
            }
            Self::Periods(Object(Pair { a, b })) => {
                let iter = call!(periods(instant(&a)?, instant(&b)?));
                let periods = iter.take(MAX_PERIODS + 1).map(period).collect::<Vec<_>>();
                if periods.len() > MAX_PERIODS {
                    return Err(Failure("limit_exceeded"));
                }
                json!({ "periods": periods })
            }
            Self::IsWorking(Object(At { t })) => {
                json!({ "working": call!(is_working(instant(&t)?)) })
            }
            Self::Status(Object(At { t })) => {
                let (is_open, change) = match call!(status(instant(&t)?)) {
                    Status::Open { closes_at } => (true, closes_at),
                    Status::Closed { opens_at } => (false, opens_at),
                };
                json!({ "status": { "is_open": is_open, "change": change.map(|t| t.to_string()) } })
            }
            Self::NextPeriod(Object(At { t })) => {
                json!({ "period": period(call!(next_period(instant(&t)?))?) })
            }
            Self::PreviousPeriod(Object(At { t })) => {
                json!({ "period": period(call!(previous_period(instant(&t)?))?) })
            }
            Self::NextChange(Object(At { t })) => {
                json!({ "change": call!(next_change(instant(&t)?)).map(|t| t.to_string()) })
            }
            Self::PreviousChange(Object(At { t })) => {
                json!({ "change": call!(previous_change(instant(&t)?)).map(|t| t.to_string()) })
            }
            Self::HoursOn(Object(On { date: day })) => {
                let periods = rules(schedule)?.hours_on(date(&day)?);
                json!({ "periods": periods.into_iter().map(period).collect::<Vec<_>>() })
            }
            Self::IsBusinessDay(Object(On { date: day })) => {
                json!({ "business_day": rules(schedule)?.is_business_day(date(&day)?) })
            }
            Self::BusinessDays(Object(Pair { a, b })) => {
                json!({ "count": rules(schedule)?.business_days(date(&a)?, date(&b)?) })
            }
            Self::AddBusinessDays(Object(MoveDate { date: day, n, roll })) => {
                let result = rules(schedule)?.add_business_days(date(&day)?, n, roll.into())?;
                json!({ "date": result.to_string() })
            }
            Self::BusinessDateOf(Object(Cutoff { t, cutoff })) => {
                let result = rules(schedule)?
                    .business_date_of(instant(&t)?, cutoff.as_deref().map(time).transpose()?)?;
                json!({ "date": result.to_string() })
            }
            Self::ExpandHolidays(Object(group)) => {
                if schedule.is_some() {
                    return Err(Failure("invalid_argument"));
                }
                let holidays = group.expand_request()?;
                let dates: Vec<_> = holidays.dates().map(|date| date.to_string()).collect();
                json!({ "dates": dates })
            }
        })
    }
}

fn rules(schedule: Option<&ParsedSchedule>) -> Result<&Schedule, Failure> {
    match schedule.ok_or(Failure("invalid_argument"))? {
        ParsedSchedule::Schedule(rules) => Ok(rules),
        ParsedSchedule::Combined(_) => Err(Failure("unsupported_operation")),
    }
}

fn instant(value: &str) -> Result<Timestamp, Failure> {
    let (day, clock) = value
        .split_once(['T', 't'])
        .ok_or(Failure("invalid_value"))?;
    date(day)?;
    let offset_start = clock
        .find(['Z', 'z', '+', '-'])
        .ok_or(Failure("invalid_value"))?;
    let (clock, offset) = clock.split_at(offset_start);
    time(clock)?;
    let valid_offset = match offset.as_bytes() {
        [b'Z' | b'z'] => true,
        [b'+' | b'-', h1, h2, b':', b'0'..=b'5', m2] => {
            [h1, h2, m2].iter().all(|byte| byte.is_ascii_digit()) && [*h1, *h2] <= *b"23"
        }
        _ => false,
    };
    if clock.len() < 8 || !valid_offset {
        return Err(Failure("invalid_value"));
    }
    value.parse().map_err(|_| Failure("invalid_value"))
}

fn period(period: Range<Timestamp>) -> [String; 2] {
    [period.start.to_string(), period.end.to_string()]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parse_schedule;

    fn schedule() -> ParsedSchedule {
        parse_schedule(br#"{"spec":1,"schedule":{"type":"rules","zone":"UTC","workdays":[{"start":"09:00","end":"17:00","days":["mon","tue","wed","thu","fri"]}]}}"#).unwrap()
    }

    #[test]
    fn request_wire_format_and_timestamp_precision() {
        let schedule = schedule();
        for bytes in [
            r#"[]"#,
            r#"{"op":"is_working","input":["2026-01-05T10:00:00Z"]}"#,
            r#"{"op":"is_working","input":{"t":"2026-01-05T10:00:00Z","extra":0}}"#,
            r#"{"op":"is_working","input":{},"input":{}}"#,
            r#"{"op":"add","input":{"t":"2026-01-05T10:00:00Z","seconds":0.0}}"#,
        ] {
            assert_eq!(
                execute_request(Some(&schedule), bytes.as_bytes()),
                json!({"error": "invalid_json"})
            );
        }
        let zero =
            br#"{"op":"add","input":{"t":"2026-01-05T11:00:00.123456789+01:00","seconds":0}}"#;
        assert_eq!(
            execute_request(Some(&schedule), zero),
            json!({"instant": "2026-01-05T10:00:00.123456789Z"})
        );
        assert_eq!(
            execute_request(None, zero),
            json!({"error": "invalid_argument"})
        );
        let minimum =
            br#"{"op":"sub","input":{"t":"2026-01-05T10:00:00Z","seconds":-9223372036854775808}}"#;
        assert_eq!(
            execute_request(Some(&schedule), minimum),
            json!({"error": "out_of_range"})
        );
    }

    #[test]
    fn period_output_is_bounded() {
        let schedule = schedule();
        let input =
            br#"{"op":"periods","input":{"a":"2000-01-01T00:00:00Z","b":"2040-01-01T00:00:00Z"}}"#;
        assert_eq!(
            execute_request(Some(&schedule), input),
            json!({"error": "limit_exceeded"})
        );
    }
}
