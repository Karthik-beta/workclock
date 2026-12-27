// SPDX-FileCopyrightText: 2026 Karthik P
// SPDX-License-Identifier: MIT

//! Checks the oracle against every DESIGN.md example, so that it can serve as
//! the reference for property tests.

mod support {
    pub mod fixture;
    pub mod oracle;
    pub mod spec;
}

use support::fixture::{self, date, duration, instant, time, Op, Outcome};
use support::oracle::{Oracle, OracleError};
use support::spec::ScheduleSpec;

fn run(spec: &ScheduleSpec, op: &Op) -> Result<Outcome, OracleError> {
    let oracle = Oracle::build(spec)?;
    Ok(match op {
        Op::Between { a, b } => Outcome::Worked(oracle.between(instant(a), instant(b))),
        Op::Add {
            t,
            seconds,
            nanoseconds,
        } => Outcome::Instant(oracle.add(instant(t), duration(*seconds, *nanoseconds))?),
        Op::Sub {
            t,
            seconds,
            nanoseconds,
        } => Outcome::Instant(oracle.sub(instant(t), duration(*seconds, *nanoseconds))?),
        Op::NextPeriod { t } => Outcome::Period(oracle.next_period(instant(t))?),
        Op::PreviousPeriod { t } => Outcome::Period(oracle.previous_period(instant(t))?),
        Op::IsWorking { t } => Outcome::Working(oracle.is_working(instant(t))),
        Op::Status { t } => {
            let t = instant(t);
            Outcome::Status(oracle.is_working(t), oracle.next_change(t))
        }
        Op::NextChange { t } => Outcome::Change(oracle.next_change(instant(t))),
        Op::PreviousChange { t } => Outcome::Change(oracle.previous_change(instant(t))),
        Op::Periods { a, b } => Outcome::Periods(oracle.periods(instant(a), instant(b))),
        Op::HoursOn { date: d } => Outcome::Periods(oracle.hours_on(date(d))),
        Op::IsBusinessDay { date: d } => Outcome::BusinessDay(oracle.is_business_day(date(d))),
        Op::BusinessDays { a, b } => Outcome::Count(oracle.business_days(date(a), date(b))),
        Op::AddBusinessDays { date: d, n, roll } => Outcome::Date(oracle.add_business_days(
            date(d),
            *n,
            roll.as_deref().unwrap_or("following"),
        )?),
        Op::BusinessDateOf { t, cutoff } => {
            Outcome::Date(oracle.business_date_of(instant(t), cutoff.as_deref().map(time))?)
        }
        Op::Build => Outcome::Built,
    })
}

fn error_name(e: OracleError) -> &'static str {
    match e {
        OracleError::NoWorkingTime => "no_working_time",
        OracleError::OutOfRange => "out_of_range",
        OracleError::UnknownZone => "unknown_zone",
    }
}

#[test]
fn oracle_matches_every_design_example() {
    let fixture = fixture::load();
    let mut failures = Vec::new();
    for case in &fixture.cases {
        let actual = run(&fixture.schedules[&case.schedule], &case.op).map_err(error_name);
        let expected = case.expected();
        if actual != expected {
            failures.push(format!(
                "{}: expected {expected:?}, got {actual:?}",
                case.id
            ));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn fixture_covers_every_engine_example_in_design() {
    let design = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../DESIGN.md"))
        .expect("DESIGN.md is readable");
    let text = std::fs::read_to_string(fixture::PATH).expect("fixture file is readable");
    let fixture: serde_json::Value = serde_json::from_str(&text).expect("fixture file is valid");
    let covered: Vec<&str> = ["cases", "combinations", "expansions"]
        .iter()
        .flat_map(|list| fixture[list].as_array().expect("a list of examples"))
        .map(|example| example["id"].as_str().expect("an ID"))
        .collect();
    let missing: Vec<&str> = design
        .lines()
        .filter_map(|line| line.strip_prefix("| ")?.split(" |").next())
        .filter(|id| is_example_id(id) && !id.starts_with(['N', 'C']))
        .filter(|id| !covered.contains(id))
        .collect();
    assert!(
        missing.is_empty(),
        "examples missing from the fixture: {missing:?}"
    );
}

fn is_example_id(s: &str) -> bool {
    let digits = s.trim_start_matches(|c: char| c.is_ascii_uppercase());
    digits.len() < s.len() && !digits.is_empty() && digits.chars().all(|c| c.is_ascii_digit())
}
