// SPDX-FileCopyrightText: 2026 Karthik P
// SPDX-License-Identifier: MIT

//! Builds engine schedules from fixture specs.

use workclock::{Break, Error, Holidays, Roll, Schedule, SpecialDay, WorkDay};

use super::spec::ScheduleSpec;

pub fn build(spec: &ScheduleSpec) -> Result<Schedule, Error> {
    let mut builder = Schedule::builder().time_zone(&spec.zone);
    for r in &spec.workdays {
        let rule = WorkDay::new(
            r.start_time(),
            r.end_time(),
            r.weekdays().into_iter().collect(),
        );
        builder = builder.rule(match &r.zone {
            Some(zone) => rule.time_zone(zone),
            None => rule,
        });
    }
    for r in &spec.breaks {
        let rule = Break::new(
            r.start_time(),
            r.end_time(),
            r.weekdays().into_iter().collect(),
        );
        builder = builder.rule(match &r.zone {
            Some(zone) => rule.time_zone(zone),
            None => rule,
        });
    }
    for h in &spec.holidays {
        let rule = Holidays::new(h.all_dates());
        builder = builder.rule(match &h.zone {
            Some(zone) => rule.time_zone(zone),
            None => rule,
        });
    }
    for s in &spec.specialdays {
        let rule = SpecialDay::new(s.start_time(), s.end_time(), s.all_dates());
        builder = builder.rule(match &s.zone {
            Some(zone) => rule.time_zone(zone),
            None => rule,
        });
    }
    builder.build()
}

/// The roll a fixture names, following when it names none.
#[allow(dead_code, reason = "only the fixture test rolls dates")]
pub fn roll(name: Option<&str>) -> Roll {
    match name {
        None | Some("following") => Roll::Following,
        Some("preceding") => Roll::Preceding,
        Some("modified_following") => Roll::ModifiedFollowing,
        Some("modified_preceding") => Roll::ModifiedPreceding,
        Some(other) => panic!("unknown roll {other:?}"),
    }
}

/// The fixture's name for an error.
pub fn error_name(error: &Error) -> &'static str {
    match error {
        Error::NoWorkingTime => "no_working_time",
        Error::OutOfRange => "out_of_range",
        Error::UnknownZone { .. } => "unknown_zone",
        _ => "unexpected",
    }
}
