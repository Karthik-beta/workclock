// SPDX-FileCopyrightText: 2026 Karthik P
// SPDX-License-Identifier: MIT

//! Checks the engine against every DESIGN.md example in the shared fixture.

mod support {
    pub mod engine;
    pub mod fixture;
    pub mod spec;
}

use jiff::SignedDuration;
use workclock::Status;

use support::engine::{build, error_name, roll};
use support::fixture::{self, date, instant, time, Op, Outcome};
use support::spec::ScheduleSpec;

fn run(spec: &ScheduleSpec, op: &Op) -> Result<Outcome, workclock::Error> {
    let schedule = build(spec)?;
    Ok(match op {
        Op::Between { a, b } => {
            Outcome::Seconds(schedule.between(instant(a), instant(b)).as_secs())
        }
        Op::Add { t, seconds } => {
            Outcome::Instant(schedule.add(instant(t), SignedDuration::from_secs(*seconds))?)
        }
        Op::Sub { t, seconds } => {
            Outcome::Instant(schedule.sub(instant(t), SignedDuration::from_secs(*seconds))?)
        }
        Op::NextPeriod { t } => Outcome::Period(schedule.next_period(instant(t))?),
        Op::PreviousPeriod { t } => Outcome::Period(schedule.previous_period(instant(t))?),
        Op::IsWorking { t } => Outcome::Working(schedule.is_working(instant(t))),
        Op::Status { t } => match schedule.status(instant(t)) {
            Status::Open { closes_at } => Outcome::Status(true, closes_at),
            Status::Closed { opens_at } => Outcome::Status(false, opens_at),
        },
        Op::NextChange { t } => Outcome::Change(schedule.next_change(instant(t))),
        Op::PreviousChange { t } => Outcome::Change(schedule.previous_change(instant(t))),
        Op::Periods { a, b } => {
            Outcome::Periods(schedule.periods(instant(a), instant(b)).collect())
        }
        Op::HoursOn { date: d } => Outcome::Periods(schedule.hours_on(date(d))),
        Op::IsBusinessDay { date: d } => Outcome::BusinessDay(schedule.is_business_day(date(d))),
        Op::BusinessDays { a, b } => Outcome::Count(schedule.business_days(date(a), date(b))),
        Op::AddBusinessDays {
            date: d,
            n,
            roll: r,
        } => Outcome::Date(schedule.add_business_days(date(d), *n, roll(r.as_deref()))?),
        Op::BusinessDateOf { t, cutoff } => {
            Outcome::Date(schedule.business_date_of(instant(t), cutoff.as_deref().map(time))?)
        }
        Op::Build => Outcome::Built,
    })
}

#[test]
fn engine_matches_every_design_example() {
    let fixture = fixture::load();
    let mut failures = Vec::new();
    for case in &fixture.cases {
        let actual = run(&fixture.schedules[&case.schedule], &case.op).map_err(|e| error_name(&e));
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
