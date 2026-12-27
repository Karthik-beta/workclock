// SPDX-FileCopyrightText: 2026 Karthik P
// SPDX-License-Identifier: MIT

use std::ops::Range;

use jiff::{SignedDuration, Timestamp};
use serde::Deserialize;
use serde_json::{json, Value};
use workclock::__private::Budget;
use workclock::{Roll, Schedule, Status};

use crate::document::{date, time, HolidayGroup, Object};
use crate::{ParseError, ParsedSchedule};

pub(super) const MAX_REQUEST_BYTES: usize = 65_536;
const MAX_PERIODS: usize = 8_192;
/// The work of one request (docs/adr/0027), in rules read on local dates. The
/// most rules a document can have fit on every date of 89 years.
const MAX_WORK: u64 = 1 << 22;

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
    #[serde(default)]
    nanoseconds: i64,
}

impl Shift {
    fn duration(&self) -> Result<SignedDuration, Failure> {
        let nanoseconds = i32::try_from(self.nanoseconds)
            .ok()
            .filter(|n| (-999_999_999..=999_999_999).contains(n))
            .filter(|n| self.seconds.signum() * i64::from(n.signum()) >= 0)
            .ok_or(Failure("invalid_value"))?;
        Ok(SignedDuration::new(self.seconds, nanoseconds))
    }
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
#[must_use]
pub fn execute_request(schedule: Option<&ParsedSchedule>, bytes: &[u8]) -> Value {
    execute_within(schedule, bytes, MAX_WORK)
}

fn execute_within(schedule: Option<&ParsedSchedule>, bytes: &[u8], work: u64) -> Value {
    decode_and_run(schedule, bytes, &Budget::new(work)).unwrap_or_else(Failure::json)
}

fn decode_and_run(
    schedule: Option<&ParsedSchedule>,
    bytes: &[u8],
    budget: &Budget,
) -> Result<Value, Failure> {
    if bytes.len() > MAX_REQUEST_BYTES {
        return Err(Failure("limit_exceeded"));
    }
    let Object(request) =
        serde_json::from_slice::<Object<Request>>(bytes).map_err(|_| Failure("invalid_json"))?;
    let result = request.run(schedule, budget);
    // A walk that spent its budget stopped early, so its result or error means
    // nothing.
    if budget.is_spent() {
        return Err(Failure("limit_exceeded"));
    }
    result
}

impl Request {
    fn run(self, schedule: Option<&ParsedSchedule>, budget: &Budget) -> Result<Value, Failure> {
        let metered = || {
            Ok::<_, Failure>(match schedule.ok_or(Failure("invalid_argument"))? {
                ParsedSchedule::Schedule(rules) => budget.schedule(rules),
                ParsedSchedule::Combined(combined) => budget.combined(combined),
            })
        };

        Ok(match self {
            Self::Add(Object(shift)) => {
                let result = metered()?.add(instant(&shift.t)?, shift.duration()?)?;
                json!({ "instant": result.to_string() })
            }
            Self::Sub(Object(shift)) => {
                let result = metered()?.sub(instant(&shift.t)?, shift.duration()?)?;
                json!({ "instant": result.to_string() })
            }
            Self::Between(Object(Pair { a, b })) => {
                let worked = metered()?.between(instant(&a)?, instant(&b)?);
                let mut result = json!({ "seconds": worked.as_secs() });
                if worked.subsec_nanos() != 0 {
                    result["nanoseconds"] = json!(worked.subsec_nanos());
                }
                result
            }
            Self::Periods(Object(Pair { a, b })) => {
                let periods = metered()?.periods(instant(&a)?, instant(&b)?, MAX_PERIODS + 1);
                if periods.len() > MAX_PERIODS {
                    return Err(Failure("limit_exceeded"));
                }
                json!({ "periods": periods.into_iter().map(period).collect::<Vec<_>>() })
            }
            Self::IsWorking(Object(At { t })) => {
                json!({ "working": metered()?.is_working(instant(&t)?) })
            }
            Self::Status(Object(At { t })) => {
                let (is_open, change) = match metered()?.status(instant(&t)?) {
                    Status::Open { closes_at } => (true, closes_at),
                    Status::Closed { opens_at } => (false, opens_at),
                };
                json!({ "status": { "is_open": is_open, "change": change.map(|t| t.to_string()) } })
            }
            Self::NextPeriod(Object(At { t })) => {
                json!({ "period": period(metered()?.next_period(instant(&t)?)?) })
            }
            Self::PreviousPeriod(Object(At { t })) => {
                json!({ "period": period(metered()?.previous_period(instant(&t)?)?) })
            }
            Self::NextChange(Object(At { t })) => {
                json!({ "change": metered()?.next_change(instant(&t)?).map(|t| t.to_string()) })
            }
            Self::PreviousChange(Object(At { t })) => {
                json!({ "change": metered()?.previous_change(instant(&t)?).map(|t| t.to_string()) })
            }
            Self::HoursOn(Object(On { date: day })) => {
                let periods = rules(schedule)?.hours_on(date(&day)?);
                json!({ "periods": periods.into_iter().map(period).collect::<Vec<_>>() })
            }
            Self::IsBusinessDay(Object(On { date: day })) => {
                json!({ "business_day": rules(schedule)?.is_business_day(date(&day)?) })
            }
            Self::BusinessDays(Object(Pair { a, b })) => {
                json!({ "count": budget.business_days(rules(schedule)?, date(&a)?, date(&b)?) })
            }
            Self::AddBusinessDays(Object(MoveDate { date: day, n, roll })) => {
                let result =
                    budget.add_business_days(rules(schedule)?, date(&day)?, n, roll.into())?;
                json!({ "date": result.to_string() })
            }
            Self::BusinessDateOf(Object(Cutoff { t, cutoff })) => {
                let cutoff = cutoff.as_deref();
                let result = budget.business_date_of(
                    rules(schedule)?,
                    instant(&t)?,
                    cutoff.map(time).transpose()?,
                )?;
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
            "[]",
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
    fn durations_keep_nanoseconds() {
        let schedule = schedule();
        let run = |op: &str, input: Value| {
            let request = json!({ "op": op, "input": input }).to_string();
            execute_request(Some(&schedule), request.as_bytes())
        };
        // Friday's last 0.4 s and one nanosecond, then Monday's first 0.2 s.
        let (friday, monday) = ("2026-01-09T16:59:59.599999999Z", "2026-01-12T09:00:00.2Z");
        for (a, b, expected) in [
            (
                friday,
                monday,
                json!({ "seconds": 0, "nanoseconds": 600_000_001 }),
            ),
            (
                monday,
                friday,
                json!({ "seconds": 0, "nanoseconds": -600_000_001 }),
            ),
            (
                "2026-01-05T09:00:01.5Z",
                "2026-01-05T09:00:00Z",
                json!({ "seconds": -1, "nanoseconds": -500_000_000 }),
            ),
            (
                "2026-01-05T09:00:00.5Z",
                "2026-01-05T09:00:01.5Z",
                json!({ "seconds": 1 }),
            ),
        ] {
            let result = run("between", json!({ "a": a, "b": b }));
            assert_eq!(result, expected, "{a} {b}");
            // Every result is a valid argument, and adds back exactly.
            let mut input = result;
            input["t"] = json!(a);
            let end: Timestamp = b.parse().unwrap();
            assert_eq!(run("add", input), json!({ "instant": end.to_string() }));
        }

        let t = "2026-01-05T09:00:00Z";
        for (seconds, nanoseconds, error) in [
            (0, 1_000_000_000_i64, "invalid_value"),
            (0, -1_000_000_000, "invalid_value"),
            (0, i64::from(i32::MIN), "invalid_value"),
            (0, i64::MIN, "invalid_value"),
            (1, -1, "invalid_value"),
            (-1, 1, "invalid_value"),
            (i64::MAX, 999_999_999, "out_of_range"),
            (i64::MIN, -999_999_999, "out_of_range"),
        ] {
            for op in ["add", "sub"] {
                let input = json!({ "t": t, "seconds": seconds, "nanoseconds": nanoseconds });
                assert_eq!(
                    run(op, input),
                    json!({ "error": error }),
                    "{op} {seconds} {nanoseconds}"
                );
            }
        }
        for nanoseconds in [json!(null), json!(0.5), json!("1")] {
            let input = json!({ "t": t, "seconds": 0, "nanoseconds": nanoseconds });
            assert_eq!(run("add", input), json!({ "error": "invalid_json" }));
        }
        // `seconds` stays required.
        let input = json!({ "t": t, "nanoseconds": 1 });
        assert_eq!(run("add", input), json!({ "error": "invalid_json" }));
    }

    /// The bindings check these bounds before they call.
    #[test]
    fn instants_reach_the_ends_of_the_engine_range() {
        let schedule = schedule();
        for (t, expected) in [
            ("-009999-01-02T01:59:59Z", json!({ "working": false })),
            (
                "9999-12-30T22:00:00.999999999Z",
                json!({ "working": false }),
            ),
            (
                "-009999-01-02T01:59:58Z",
                json!({ "error": "invalid_value" }),
            ),
            ("9999-12-30T22:00:01Z", json!({ "error": "invalid_value" })),
        ] {
            let request = json!({ "op": "is_working", "input": { "t": t } }).to_string();
            let result = execute_request(Some(&schedule), request.as_bytes());
            assert_eq!(result, expected, "{t}");
        }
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

    fn rules(fields: &Value) -> ParsedSchedule {
        let mut node = json!({ "type": "rules", "zone": "UTC" });
        let fields = fields.as_object().unwrap().clone();
        node.as_object_mut().unwrap().extend(fields);
        let document = json!({ "spec": 1, "schedule": node });
        parse_schedule(document.to_string().as_bytes()).unwrap()
    }

    /// Each request is within the limit, which `less` stands in for to keep
    /// the test short.
    #[test]
    fn requests_stop_at_the_work_limit() {
        let less = 10_000;
        let hours = json!([{
            "start": "09:00", "end": "17:00", "days": ["mon", "tue", "wed", "thu", "fri"]
        }]);
        let office = rules(&json!({ "workdays": hours }));
        // Twenty years without a business day.
        let closed = rules(&json!({
            "workdays": hours,
            "holidays": [{ "ranges": [["2026-01-01", "2045-12-31"]] }]
        }));
        let combined = ParsedSchedule::Combined(match &office {
            ParsedSchedule::Schedule(office) => office.union(office),
            ParsedSchedule::Combined(_) => unreachable!(),
        });
        let all = json!({ "a": "-009999-02-01T00:00:00Z", "b": "9999-12-01T00:00:00Z" });
        let thirty_years = json!({ "a": "2000-01-01T00:00:00Z", "b": "2030-01-01T00:00:00Z" });
        // A thousand years of working time.
        let long = json!({ "t": "2026-01-05T09:00:00Z", "seconds": 7_500_000_000_i64 });
        let first = json!({ "t": "2026-01-01T00:00:00Z" });
        let last = json!({ "t": "2046-01-01T00:00:00Z" });
        let roll = |roll: &str| json!({ "date": "2036-01-01", "n": 0, "roll": roll });

        for (schedule, op, input) in [
            (&office, "between", all.clone()),
            (&combined, "between", all),
            (&office, "add", long.clone()),
            (&office, "sub", long.clone()),
            (&combined, "add", long),
            (&office, "periods", thirty_years.clone()),
            (&combined, "periods", thirty_years),
            (&closed, "next_period", first.clone()),
            (&closed, "next_change", first.clone()),
            (&closed, "status", first.clone()),
            (&closed, "previous_period", last.clone()),
            (&closed, "previous_change", last),
            (&closed, "business_date_of", first),
            (&closed, "add_business_days", roll("modified_following")),
            (&closed, "add_business_days", roll("modified_preceding")),
            (
                &office,
                "add_business_days",
                json!({ "date": "2026-01-05", "n": 100_000 }),
            ),
            (
                &office,
                "business_days",
                json!({ "a": "2000-01-01", "b": "2400-01-01" }),
            ),
        ] {
            let request = json!({ "op": op, "input": input }).to_string();
            let full = execute_request(Some(schedule), request.as_bytes());
            assert!(full.get("error").is_none(), "{request}: {full}");

            let next = br#"{"op":"is_working","input":{"t":"2025-12-31T10:00:00Z"}}"#;
            let working = || {
                assert_eq!(
                    execute_within(Some(schedule), next, less),
                    json!({ "working": true })
                );
            };
            std::thread::scope(|scope| {
                scope.spawn(working);
                assert_eq!(
                    execute_within(Some(schedule), request.as_bytes(), less),
                    json!({ "error": "limit_exceeded" }),
                    "{request}"
                );
            });
            working();
        }
    }

    #[test]
    fn many_rules_over_a_long_range_exceed_the_work_limit() {
        // Rules without days are read like any other, but quickly.
        let mut workdays = vec![json!({ "start": "00:00", "end": "00:00", "days": [] }); 127];
        // One period, so that the limit on their number does not apply.
        let days = json!(["mon", "tue", "wed", "thu", "fri", "sat", "sun"]);
        workdays.push(json!({ "start": "00:00", "end": "00:00", "days": days }));
        let schedule = rules(&json!({ "workdays": workdays }));
        for (last, limited) in [("2010", false), ("2300", true)] {
            let input = json!({
                "a": "2000-01-01T00:00:00Z",
                "b": format!("{last}-01-01T00:00:00Z")
            });
            let request = json!({ "op": "periods", "input": input }).to_string();
            let result = execute_request(Some(&schedule), request.as_bytes());
            assert_eq!(
                result == json!({ "error": "limit_exceeded" }),
                limited,
                "{last}"
            );
        }
    }
}
