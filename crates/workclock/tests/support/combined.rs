// SPDX-FileCopyrightText: 2026 Karthik P
// SPDX-License-Identifier: MIT

//! Execute fixture operations on a combined schedule.

use jiff::SignedDuration;
use workclock::{CombinedSchedule, Error, Status};

use super::fixture::{instant, Op, Outcome};

pub fn run(schedule: &CombinedSchedule, op: &Op) -> Result<Outcome, Error> {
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
        Op::Status { t } => match schedule.status(instant(t)) {
            Status::Open { closes_at } => Outcome::Status(true, closes_at),
            Status::Closed { opens_at } => Outcome::Status(false, opens_at),
        },
        Op::NextChange { t } => Outcome::Change(schedule.next_change(instant(t))),
        Op::PreviousChange { t } => Outcome::Change(schedule.previous_change(instant(t))),
        Op::Periods { a, b } => {
            Outcome::Periods(schedule.periods(instant(a), instant(b)).collect())
        }
        other => panic!("no combined schedule has {other:?}"),
    })
}

pub fn combine(
    left: &CombinedSchedule,
    operator: &str,
    right: &CombinedSchedule,
) -> CombinedSchedule {
    match operator {
        "intersect" => left.intersect(right),
        "union" => left.union(right),
        "minus" => left.minus(right),
        other => panic!("unknown operator {other:?}"),
    }
}
