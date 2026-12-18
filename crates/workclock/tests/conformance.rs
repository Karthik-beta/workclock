// SPDX-FileCopyrightText: 2026 Karthik P
// SPDX-License-Identifier: MIT

//! Replay a JSON Lines stream and generate new cases for the binding checks.

mod support {
    pub mod combined;
    pub mod engine;
    pub mod expansion;
    #[allow(dead_code, reason = "replay reads operations, not named fixtures")]
    pub mod fixture;
    pub mod operations;
    pub mod spec;
    #[allow(dead_code, reason = "the other property tests use separate moments")]
    pub mod strategies;
}

use std::env;
use std::fs::{self, File};
use std::io::{BufWriter, Write};
use std::ops::Range;

use jiff::Timestamp;
use proptest::strategy::{Strategy, ValueTree};
use proptest::test_runner::{Config, RngSeed, TestRunner};
use serde::Deserialize;
use serde_json::{json, Value};
use workclock::{CombinedSchedule, Error};

use support::expansion::RulesSpec;
use support::fixture::{Op, Outcome};
use support::spec::ScheduleSpec;

#[derive(Deserialize)]
struct Record {
    id: String,
    schedule: Option<ScheduleDocument>,
    op: String,
    input: Value,
}

#[derive(Deserialize)]
struct ScheduleDocument {
    spec: u32,
    #[serde(flatten)]
    body: ScheduleBody,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum ScheduleBody {
    Combined {
        combine: (Box<ScheduleDocument>, String, Box<ScheduleDocument>),
    },
    Leaf(ScheduleSpec),
}

impl ScheduleDocument {
    fn combined(&self) -> Result<CombinedSchedule, Error> {
        assert_eq!(self.spec, 1);
        match &self.body {
            ScheduleBody::Leaf(spec) => support::engine::build(spec).map(Into::into),
            ScheduleBody::Combined {
                combine: (left, op, right),
            } => Ok(support::combined::combine(
                &left.combined()?,
                op,
                &right.combined()?,
            )),
        }
    }
}

#[derive(Deserialize)]
struct Expansion {
    #[serde(flatten)]
    rules: RulesSpec,
    years: (i16, i16),
}

fn utc(stamp: Timestamp) -> String {
    format!("{stamp:.3}")
}

fn period(range: Range<Timestamp>) -> [String; 2] {
    [utc(range.start), utc(range.end)]
}

fn result(outcome: Result<Outcome, Error>) -> Value {
    match outcome {
        Ok(Outcome::Seconds(seconds)) => json!({ "seconds": seconds }),
        Ok(Outcome::Instant(stamp)) => json!({ "instant": utc(stamp) }),
        Ok(Outcome::Period(range)) => json!({ "period": period(range) }),
        Ok(Outcome::Working(working)) => json!({ "working": working }),
        Ok(Outcome::Status(is_open, change)) => {
            json!({ "status": { "change": change.map(utc), "is_open": is_open } })
        }
        Ok(Outcome::Change(change)) => json!({ "change": change.map(utc) }),
        Ok(Outcome::Periods(ranges)) => {
            json!({ "periods": ranges.into_iter().map(period).collect::<Vec<_>>() })
        }
        Ok(Outcome::BusinessDay(business_day)) => json!({ "business_day": business_day }),
        Ok(Outcome::Count(count)) => json!({ "count": count }),
        Ok(Outcome::Date(date)) => json!({ "date": date.to_string() }),
        Ok(Outcome::Built) => json!({ "built": true }),
        Err(error) => json!({ "error": support::engine::error_name(&error) }),
    }
}

fn replay_record(record: Record) -> Value {
    let Record {
        id,
        schedule,
        op,
        mut input,
    } = record;
    let actual = if op == "expand_holidays" {
        assert!(schedule.is_none());
        let expansion: Expansion = serde_json::from_value(input).unwrap();
        let (first, last) = expansion.years;
        match expansion.rules.build() {
            Ok(rules) => {
                let dates: Vec<_> = rules
                    .expand(first..=last)
                    .dates()
                    .map(|d| d.to_string())
                    .collect();
                json!({ "dates": dates })
            }
            Err(Error::InvalidHolidayRule { .. }) => json!({ "error": "invalid_holiday_rule" }),
            Err(error) => panic!("unexpected holiday rule error: {error}"),
        }
    } else {
        input["op"] = json!(op);
        let op = serde_json::from_value(input).unwrap();
        let schedule = schedule.expect("schedule operation requires a schedule");
        assert_eq!(schedule.spec, 1);
        result(match &schedule.body {
            ScheduleBody::Leaf(spec) => support::operations::run(spec, &op),
            ScheduleBody::Combined { .. } => schedule
                .combined()
                .and_then(|s| support::combined::run(&s, &op)),
        })
    };
    json!({ "id": id, "result": actual })
}

#[test]
#[ignore = "requires CONFORMANCE_INPUT and CONFORMANCE_OUTPUT"]
fn replay() {
    let input = fs::read_to_string(env::var_os("CONFORMANCE_INPUT").unwrap()).unwrap();
    let mut output =
        BufWriter::new(File::create(env::var_os("CONFORMANCE_OUTPUT").unwrap()).unwrap());
    for line in input.lines() {
        let record = serde_json::from_str(line).expect("conformance record");
        writeln!(output, "{}", replay_record(record)).unwrap();
    }
    output.flush().unwrap();
}

#[test]
#[ignore = "requires CONFORMANCE_OUTPUT, CONFORMANCE_COUNT and CONFORMANCE_SEED"]
fn generate() {
    use support::strategies::{day, duration, schedule, span};

    let count = env::var("CONFORMANCE_COUNT")
        .unwrap()
        .parse::<usize>()
        .unwrap();
    let seed = env::var("CONFORMANCE_SEED")
        .unwrap()
        .parse::<u64>()
        .unwrap();
    println!("Generating {count} conformance cases with seed {seed}");
    let mut runner = TestRunner::new(Config {
        rng_seed: RngSeed::Fixed(seed),
        ..Config::default()
    });
    let strategy = (schedule(), span(7), duration(16), day(), day(), -10i64..=10);
    let mut output =
        BufWriter::new(File::create(env::var_os("CONFORMANCE_OUTPUT").unwrap()).unwrap());
    for index in 0..count {
        let (spec, (a, b), amount, first, last, n) =
            strategy.new_tree(&mut runner).unwrap().current();
        let t = a.to_string();
        let seconds = amount.as_secs();
        let op = match index % 14 {
            0 => Op::Between {
                a: b.to_string(),
                b: t,
            },
            1 => Op::Add { t, seconds },
            2 => Op::Sub { t, seconds },
            3 => Op::NextPeriod { t },
            4 => Op::PreviousPeriod { t },
            5 => Op::IsWorking { t },
            6 => Op::NextChange { t },
            7 => Op::PreviousChange { t },
            8 => Op::Status { t },
            9 => Op::Periods {
                a: t,
                b: b.to_string(),
            },
            10 => Op::HoursOn {
                date: first.to_string(),
            },
            11 => Op::BusinessDays {
                a: first.to_string(),
                b: last.to_string(),
            },
            12 => Op::AddBusinessDays {
                date: first.to_string(),
                n,
                roll: Some("modified_following".into()),
            },
            _ => Op::BusinessDateOf {
                t,
                cutoff: Some("15:00".into()),
            },
        };
        let expected = result(support::operations::run(&spec, &op));
        let mut input = serde_json::to_value(op).unwrap();
        let op = input.as_object_mut().unwrap().remove("op").unwrap();
        let mut schedule = serde_json::to_value(spec).unwrap();
        schedule["spec"] = json!(1);
        writeln!(
            output,
            "{}",
            json!({
                "id": format!("generated-{seed}-{index}"),
                "schedule": schedule,
                "op": op,
                "input": input,
                "expected": expected,
            })
        )
        .unwrap();
    }
    output.flush().unwrap();
}
