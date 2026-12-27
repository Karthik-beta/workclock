// SPDX-FileCopyrightText: 2026 Karthik P
// SPDX-License-Identifier: MIT

//! Execute fixture operations through the Rust API.

use workclock::Status;

use super::engine::{build, roll};
use super::fixture::{date, duration, instant, time, Op, Outcome};
use super::spec::ScheduleSpec;

pub fn run(spec: &ScheduleSpec, op: &Op) -> Result<Outcome, workclock::Error> {
    let schedule = build(spec)?;
    Ok(match op {
        Op::Between { a, b } => Outcome::Worked(schedule.between(instant(a), instant(b))),
        Op::Add {
            t,
            seconds,
            nanoseconds,
        } => Outcome::Instant(schedule.add(instant(t), duration(*seconds, *nanoseconds))?),
        Op::Sub {
            t,
            seconds,
            nanoseconds,
        } => Outcome::Instant(schedule.sub(instant(t), duration(*seconds, *nanoseconds))?),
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
