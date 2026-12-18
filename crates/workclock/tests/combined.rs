// SPDX-FileCopyrightText: 2026 Karthik P
// SPDX-License-Identifier: MIT

//! Checks combined schedules against DESIGN.md's examples and against a model
//! that decides, for each stretch between two changes of the operands'
//! `periods`, whether it is working time.

mod support {
    pub mod engine;
    #[allow(dead_code, reason = "only the combined cases are read here")]
    pub mod fixture;
    pub mod proptest_config;
    pub mod spec;
    #[allow(dead_code, reason = "combined schedules have no operations on dates")]
    pub mod strategies;
}

use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;

use jiff::{SignedDuration, Timestamp};
use proptest::prelude::*;
use workclock::{CombinedSchedule, Error, Schedule, Status};

use support::engine::{build, error_name};
use support::fixture::{self, instant, Case, Op, Outcome};
use support::proptest_config::property_config;
use support::spec::{ScheduleSpec, SpecialDaySpec};
use support::strategies::{duration, moment, schedule, span};

fn run(schedule: &CombinedSchedule, op: &Op) -> Result<Outcome, Error> {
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

fn combine(left: &CombinedSchedule, operator: &str, right: &CombinedSchedule) -> CombinedSchedule {
    match operator {
        "intersect" => left.intersect(right),
        "union" => left.union(right),
        "minus" => left.minus(right),
        other => panic!("unknown operator {other:?}"),
    }
}

fn find(
    name: &str,
    specs: &BTreeMap<String, ScheduleSpec>,
    combined: &BTreeMap<String, [String; 3]>,
) -> CombinedSchedule {
    match combined.get(name) {
        Some([left, operator, right]) => combine(
            &find(left, specs, combined),
            operator,
            &find(right, specs, combined),
        ),
        None => build(&specs[name]).unwrap().into(),
    }
}

#[test]
fn engine_matches_every_combined_design_example() {
    let text = std::fs::read_to_string(fixture::PATH).unwrap();
    let mut fixture: serde_json::Value = serde_json::from_str(&text).unwrap();
    let specs: BTreeMap<String, ScheduleSpec> =
        serde_json::from_value(fixture["schedules"].take()).unwrap();
    let combined: BTreeMap<String, [String; 3]> =
        serde_json::from_value(fixture["combined_schedules"].take()).unwrap();
    let cases: Vec<Case> = serde_json::from_value(fixture["combinations"].take()).unwrap();
    for case in &cases {
        let schedule = find(&case.schedule, &specs, &combined);
        let actual = run(&schedule, &case.op).map_err(|e| error_name(&e));
        assert_eq!(actual, case.expected(), "{}", case.id);
    }
}

#[derive(Clone, Debug)]
enum Expression {
    Schedule(ScheduleSpec),
    Combined(Box<Expression>, &'static str, Box<Expression>),
}

fn expression() -> impl Strategy<Value = Expression> {
    let leaf = schedule()
        .prop_filter("has working time", |spec| build(spec).is_ok())
        .prop_map(Expression::Schedule);
    let combined = leaf.prop_recursive(2, 4, 2, |inner| {
        let operator = prop::sample::select(&["intersect", "union", "minus"][..]);
        (inner.clone(), operator, inner)
            .prop_map(|(left, op, right)| Expression::Combined(left.into(), op, right.into()))
    });
    combined.boxed()
}

/// The brute-force answers, built only from `Schedule::periods`.
enum Model {
    Schedule(Schedule),
    Combined(Box<Model>, &'static str, Box<Model>),
}

/// Builds the engine's schedule, the model, and the number of holiday and
/// special dates.
fn both(expression: &Expression) -> (CombinedSchedule, Model, usize) {
    match expression {
        Expression::Schedule(spec) => {
            let schedule = build(spec).unwrap();
            let special: BTreeSet<_> = spec
                .specialdays
                .iter()
                .flat_map(SpecialDaySpec::all_dates)
                .collect();
            let holidays: usize = spec.holidays.iter().map(|h| h.all_dates().len()).sum();
            let model = Model::Schedule(schedule.clone());
            (schedule.into(), model, holidays + special.len())
        }
        Expression::Combined(left, operator, right) => {
            let (left, left_model, left_dates) = both(left);
            let (right, right_model, right_dates) = both(right);
            (
                combine(&left, operator, &right),
                Model::Combined(left_model.into(), operator, right_model.into()),
                left_dates + right_dates,
            )
        }
    }
}

fn contains(periods: &[Range<Timestamp>], t: Timestamp) -> bool {
    let next = periods.partition_point(|p| p.end <= t);
    periods.get(next).is_some_and(|p| p.start <= t)
}

impl Model {
    fn periods(&self, a: Timestamp, b: Timestamp) -> Vec<Range<Timestamp>> {
        let (left, operator, right) = match self {
            Model::Schedule(schedule) => return schedule.periods(a, b).collect(),
            Model::Combined(left, operator, right) => {
                (left.periods(a, b), *operator, right.periods(a, b))
            }
        };
        let changes: BTreeSet<Timestamp> = left
            .iter()
            .chain(&right)
            .flat_map(|p| [p.start, p.end])
            .collect();
        let mut periods: Vec<Range<Timestamp>> = Vec::new();
        for (&start, &end) in changes.iter().zip(changes.iter().skip(1)) {
            let (in_left, in_right) = (contains(&left, start), contains(&right, start));
            let works = match operator {
                "intersect" => in_left && in_right,
                "union" => in_left || in_right,
                _ => in_left && !in_right,
            };
            match periods.last_mut() {
                Some(last) if works && last.end == start => last.end = end,
                _ if works => periods.push(start..end),
                _ => {}
            }
        }
        periods
    }

    fn between(&self, a: Timestamp, b: Timestamp) -> SignedDuration {
        self.periods(a, b)
            .iter()
            .map(|p| p.end.duration_since(p.start))
            .sum()
    }

    fn next_period(&self, t: Timestamp, limit: SignedDuration) -> Option<Range<Timestamp>> {
        let mut reach = SignedDuration::from_hours(40 * 24);
        loop {
            match self.periods(t, t + reach).first() {
                Some(p) if p.start.duration_since(t) > limit => return None,
                Some(p) if p.end < t + reach || p.end.duration_since(p.start) >= limit => {
                    return Some(p.start..p.end.min(p.start + limit));
                }
                None if reach > limit => return None,
                _ => reach *= 2,
            }
        }
    }

    fn previous_period(&self, t: Timestamp, limit: SignedDuration) -> Option<Range<Timestamp>> {
        let mut reach = SignedDuration::from_hours(40 * 24);
        loop {
            match self.periods(t - reach, t).last() {
                Some(p) if t.duration_since(p.end) > limit => return None,
                Some(p) if p.start > t - reach || p.end.duration_since(p.start) >= limit => {
                    return Some(p.start.max(p.end - limit)..p.end);
                }
                None if reach > limit => return None,
                _ => reach *= 2,
            }
        }
    }

    /// `add`, one period after another; `sub` for a negative `d`.
    fn add(&self, t: Timestamp, d: SignedDuration, limit: SignedDuration) -> Option<Timestamp> {
        let (mut t, mut left) = (t, d.abs());
        while !left.is_zero() {
            let period = if d.is_negative() {
                self.previous_period(t, limit)?
            } else {
                self.next_period(t, limit)?
            };
            let used = left.min(period.end.duration_since(period.start));
            left -= used;
            t = if d.is_negative() {
                period.end - used
            } else {
                period.start + used
            };
        }
        Some(t)
    }
}

/// The result, or `None` if the search hit the bound.
fn found<T>(result: Result<T, Error>) -> Option<T> {
    match result {
        Ok(value) => Some(value),
        Err(Error::NoWorkingTime) => None,
        Err(e) => panic!("unexpected error {e:?}"),
    }
}

proptest! {
    #![proptest_config(property_config(256))]

    #[test]
    fn combined_schedules_match_the_model(
        expression in expression(),
        (a, b) in span(120),
        t in moment(),
        d in duration(80),
    ) {
        let (schedule, model, dates) = both(&expression);
        let days = 366 + 7 * i64::try_from(dates).unwrap();
        let limit = SignedDuration::from_hours(24 * days);

        prop_assert_eq!(schedule.periods(a, b).collect::<Vec<_>>(), model.periods(a, b));
        prop_assert_eq!(schedule.between(a, b), model.between(a, b));
        prop_assert_eq!(schedule.between(b, a), -model.between(a, b));
        prop_assert_eq!(found(schedule.add(t, d)), model.add(t, d, limit));
        prop_assert_eq!(found(schedule.sub(t, d)), model.add(t, -d, limit));

        let next = model.next_period(t, limit);
        let previous = model.previous_period(t, limit);
        prop_assert_eq!(found(schedule.next_period(t)), next.clone());
        prop_assert_eq!(found(schedule.previous_period(t)), previous.clone());

        let tick = SignedDuration::from_nanos(1);
        let works = |t: Timestamp| !model.periods(t, t + tick).is_empty();
        prop_assert_eq!(schedule.is_working(t), works(t));
        let change = next.and_then(|p| {
            if p.start > t {
                Some(p.start)
            } else {
                (!works(p.end)).then_some(p.end)
            }
        });
        prop_assert_eq!(schedule.next_change(t), change);
        let status = if works(t) {
            Status::Open { closes_at: change }
        } else {
            Status::Closed { opens_at: change }
        };
        prop_assert_eq!(schedule.status(t), status);
        let change = match (works(t), works(t - tick)) {
            (true, true) => previous.and_then(|p| (!works(p.start - tick)).then_some(p.start)),
            (false, false) => previous.map(|p| p.end),
            _ => Some(t),
        };
        prop_assert_eq!(schedule.previous_change(t), change);
    }
}

fn office(zone: &str) -> Schedule {
    let spec = format!(
        r#"{{"zone": "{zone}", "workdays": [{{"start": "09:00", "end": "17:00",
            "days": ["mon", "tue", "wed", "thu", "fri"]}}]}}"#
    );
    build(&serde_json::from_str(&spec).unwrap()).unwrap()
}

#[test]
fn long_spans_match_the_sum_of_the_periods() {
    // Weeks that repeat are skipped, unless either zone changes its clocks.
    let shared = office("Europe/London").intersect(office("America/New_York"));
    let (a, b) = (
        instant("2026-01-01T00:00:00Z"),
        instant("2036-01-01T00:00:00Z"),
    );
    let total = shared.between(a, b);
    let sum: SignedDuration = shared
        .periods(a, b)
        .map(|p| p.end.duration_since(p.start))
        .sum();
    assert_eq!(total, sum);
    let last = shared.previous_period(b).unwrap().end;
    assert_eq!(shared.add(a, total), Ok(last));
    let first = shared.next_period(a).unwrap().start;
    assert_eq!(shared.sub(b, total), Ok(first));
}

#[test]
fn a_long_chain_does_not_overflow_the_stack() {
    let office = office("UTC");
    let chain = (0..5_000).fold(CombinedSchedule::from(&office), |all, _| all.union(&office));
    let t = instant("2026-01-05T10:00:00Z");
    assert_eq!(chain.next_change(t), Some(instant("2026-01-05T17:00:00Z")));
}
