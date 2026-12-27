// SPDX-FileCopyrightText: 2026 Karthik P
// SPDX-License-Identifier: MIT

//! Compares the engine with the oracle on random schedules, then checks
//! invariants over ranges too long for the oracle.
//!
//! Set `PROPTEST_CASES` to override every block's default case count.

mod support {
    pub mod engine;
    pub mod oracle;
    pub mod proptest_config;
    pub mod spec;
    pub mod strategies;
}

use std::collections::BTreeSet;

use jiff::civil::Date;
use jiff::{SignedDuration, Timestamp, ToSpan};
use proptest::prelude::*;
use workclock::{Error, Roll, Schedule, Status};

use support::engine::{build, error_name};
use support::oracle::{Oracle, OracleError};
use support::proptest_config::property_config;
use support::spec::{RuleSpec, ScheduleSpec, SpecialDaySpec};
use support::strategies::{day, duration, moment, schedule, span};

fn oracle_error_name(error: OracleError) -> &'static str {
    match error {
        OracleError::NoWorkingTime => "no_working_time",
        OracleError::OutOfRange => "out_of_range",
        OracleError::UnknownZone => "unknown_zone",
    }
}

/// Builds both, skipping schedules that have no working time.
fn both(spec: &ScheduleSpec) -> Option<(Schedule, Oracle)> {
    match (build(spec), Oracle::build(spec)) {
        (Ok(engine), Ok(oracle)) => Some((engine, oracle)),
        (Err(Error::NoWorkingTime), Err(OracleError::NoWorkingTime)) => None,
        (engine, oracle) => panic!(
            "build disagrees: engine {:?}, oracle {:?}",
            engine.map(|_| ()),
            oracle.map(|_| ())
        ),
    }
}

/// The result of `add` or `sub`, or `None` if the search hit the bound. Sparse
/// schedules can hit it decades away, where zones had other DST rules.
fn found<T>(result: Result<T, Error>) -> Option<T> {
    match result {
        Ok(value) => Some(value),
        Err(Error::NoWorkingTime) => None,
        Err(e) => panic!("unexpected error {e:?}"),
    }
}

fn engine(spec: &ScheduleSpec) -> Option<Schedule> {
    match build(spec) {
        Ok(schedule) => Some(schedule),
        Err(Error::NoWorkingTime) => None,
        Err(e) => panic!("unexpected build error {e:?}"),
    }
}

#[test]
fn engine_and_oracle_agree_at_the_end_of_the_range() {
    let spec: ScheduleSpec = serde_json::from_str(
        r#"{"zone": "UTC", "workdays": [{"start": "00:00", "end": "00:00",
            "days": ["mon", "tue", "wed", "thu", "fri", "sat", "sun"]}]}"#,
    )
    .unwrap();
    let (engine, oracle) = both(&spec).unwrap();
    let t: Timestamp = "9999-12-30T20:00:00Z".parse().unwrap();
    let hour = SignedDuration::from_hours(1);
    assert_eq!(engine.add(t, hour), Ok(t + hour));
    assert_eq!(oracle.add(t, hour), Ok(t + hour));
    assert_eq!(engine.add(t, 3 * hour), Err(Error::OutOfRange));
    assert_eq!(oracle.add(t, 3 * hour), Err(OracleError::OutOfRange));
}

/// Apia skipped 2011-12-30, so a shift that starts on 2011-12-29 and ends at
/// 06:00 reaches 2011-12-31 06:00, two local dates after its own.
fn apia_overnight(workday_days: &[&str], special_dates: &[&str]) -> ScheduleSpec {
    let strings = |items: &[&str]| items.iter().map(ToString::to_string).collect();
    let night = |days: &[&str]| RuleSpec {
        start: "22:00".into(),
        end: "06:00".into(),
        days: strings(days),
        zone: None,
    };
    ScheduleSpec {
        zone: "Pacific/Apia".into(),
        workdays: vec![night(workday_days)],
        breaks: Vec::new(),
        holidays: Vec::new(),
        specialdays: if special_dates.is_empty() {
            Vec::new()
        } else {
            vec![SpecialDaySpec {
                start: "22:00".into(),
                end: "06:00".into(),
                dates: strings(special_dates),
                zone: None,
            }]
        },
    }
}

fn assert_apia_hour_is_worked(spec: &ScheduleSpec) {
    let (lo, hi) = (
        "2011-12-30T15:00:00Z".parse::<Timestamp>().unwrap(),
        "2011-12-30T16:00:00Z".parse::<Timestamp>().unwrap(),
    );
    let engine = build(spec).unwrap();
    let oracle = Oracle::build(spec).unwrap();
    assert_eq!(engine.between(lo, hi), SignedDuration::from_hours(1));
    assert_eq!(oracle.between(lo, hi), SignedDuration::from_hours(1));
}

#[test]
fn a_special_block_can_reach_two_local_dates_past_its_own() {
    assert_apia_hour_is_worked(&apia_overnight(&["mon"], &["2011-12-29"]));
}

#[test]
fn a_workday_shift_can_reach_two_local_dates_past_its_own() {
    assert_apia_hour_is_worked(&apia_overnight(&["thu"], &[]));
}

proptest! {
    #![proptest_config(property_config(64))]

    #[test]
    fn between_matches_oracle(spec in schedule(), (a, b) in span(7)) {
        let Some((engine, oracle)) = both(&spec) else { return Ok(()) };
        prop_assert_eq!(engine.between(a, b), oracle.between(a, b));
        prop_assert_eq!(engine.between(b, a), oracle.between(b, a));
    }

    #[test]
    fn add_matches_oracle(spec in schedule(), t in moment(), d in duration(48)) {
        let Some((engine, oracle)) = both(&spec) else { return Ok(()) };
        prop_assert_eq!(
            engine.add(t, d).map_err(|e| error_name(&e)),
            oracle.add(t, d).map_err(oracle_error_name)
        );
    }

    #[test]
    fn sub_matches_oracle(spec in schedule(), t in moment(), d in duration(48)) {
        let Some((engine, oracle)) = both(&spec) else { return Ok(()) };
        prop_assert_eq!(
            engine.sub(t, d).map_err(|e| error_name(&e)),
            oracle.sub(t, d).map_err(oracle_error_name)
        );
    }
}

// Several weeks at a time, so the engine skips weeks that repeat the one
// before.
proptest! {
    #![proptest_config(property_config(32))]

    #[test]
    fn between_matches_oracle_over_weeks(spec in schedule(), (a, b) in span(42)) {
        let Some((engine, oracle)) = both(&spec) else { return Ok(()) };
        prop_assert_eq!(engine.between(a, b), oracle.between(a, b));
    }

    #[test]
    fn add_matches_oracle_over_weeks(spec in schedule(), t in moment(), d in duration(300)) {
        let Some((engine, oracle)) = both(&spec) else { return Ok(()) };
        prop_assert_eq!(
            engine.add(t, d).map_err(|e| error_name(&e)),
            oracle.add(t, d).map_err(oracle_error_name)
        );
    }

    #[test]
    fn sub_matches_oracle_over_weeks(spec in schedule(), t in moment(), d in duration(300)) {
        let Some((engine, oracle)) = both(&spec) else { return Ok(()) };
        prop_assert_eq!(
            engine.sub(t, d).map_err(|e| error_name(&e)),
            oracle.sub(t, d).map_err(oracle_error_name)
        );
    }
}

proptest! {
    #![proptest_config(property_config(256))]

    #[test]
    fn add_then_between_round_trips_over_long_ranges(spec in schedule(), t in moment(), d in duration(2000)) {
        let Some(engine) = engine(&spec) else { return Ok(()) };
        let Some(x) = found(engine.add(t, d)) else { return Ok(()) };
        prop_assert_eq!(engine.between(t, x), d);
    }

    #[test]
    fn sub_undoes_add_up_to_idle_time(spec in schedule(), t in moment(), d in duration(2000)) {
        let Some(engine) = engine(&spec) else { return Ok(()) };
        let Some(x) = found(engine.add(t, d)) else { return Ok(()) };
        let back = found(engine.sub(x, d)).expect("the way back has the same working time");
        // From outside working time, sub lands on the start of the working
        // time that add consumed (DESIGN.md A4, A9), so only one side holds.
        if d.is_negative() {
            prop_assert!(back <= t, "sub(add(t, d), d) = {back} is after t = {t}");
        } else {
            prop_assert!(back >= t, "sub(add(t, d), d) = {back} is before t = {t}");
        }
        prop_assert_eq!(engine.between(back, x), d);
    }

    #[test]
    fn between_is_additive_over_long_ranges(spec in schedule(), (a, b) in span(400), extra in 0i64..=400 * 24 * 60) {
        let Some(engine) = engine(&spec) else { return Ok(()) };
        let c = b + SignedDuration::from_mins(extra);
        prop_assert_eq!(engine.between(a, b) + engine.between(b, c), engine.between(a, c));
    }
}

const MINUTE: SignedDuration = SignedDuration::from_mins(1);
/// No period is longer than the search bound, which is at least this.
const YEAR: SignedDuration = SignedDuration::from_hours(366 * 24);

proptest! {
    #![proptest_config(property_config(128))]

    #[test]
    fn next_period_is_the_first_maximal_stretch(spec in schedule(), t in moment()) {
        let Some((engine, oracle)) = both(&spec) else { return Ok(()) };
        let Some(period) = found(engine.next_period(t)) else { return Ok(()) };
        prop_assert!(period.start >= t);
        prop_assert_eq!(engine.between(t, period.start), SignedDuration::ZERO);
        prop_assert_eq!(engine.between(period.start, period.end), period.end.duration_since(period.start));
        prop_assert!(oracle.is_working(period.start));
        prop_assert!(period.start == t || !oracle.is_working(period.start - MINUTE));
        prop_assert!(oracle.is_working(period.end - MINUTE));
        prop_assert!(!oracle.is_working(period.end) || period.end.duration_since(period.start) >= YEAR);
    }

    #[test]
    fn previous_period_is_the_last_maximal_stretch(spec in schedule(), t in moment()) {
        let Some((engine, oracle)) = both(&spec) else { return Ok(()) };
        let Some(period) = found(engine.previous_period(t)) else { return Ok(()) };
        prop_assert!(period.end <= t);
        prop_assert_eq!(engine.between(period.end, t), SignedDuration::ZERO);
        prop_assert_eq!(engine.between(period.start, period.end), period.end.duration_since(period.start));
        prop_assert!(oracle.is_working(period.end - MINUTE));
        prop_assert!(period.end == t || !oracle.is_working(period.end));
        prop_assert!(oracle.is_working(period.start));
        prop_assert!(!oracle.is_working(period.start - MINUTE) || period.end.duration_since(period.start) >= YEAR);
    }

    #[test]
    fn is_working_matches_oracle(spec in schedule(), t in moment()) {
        let Some((engine, oracle)) = both(&spec) else { return Ok(()) };
        prop_assert_eq!(engine.is_working(t), oracle.is_working(t));
    }

    #[test]
    fn changes_match_oracle(spec in schedule(), t in moment()) {
        let Some((engine, oracle)) = both(&spec) else { return Ok(()) };
        prop_assert_eq!(engine.next_change(t), oracle.next_change(t));
        prop_assert_eq!(engine.previous_change(t), oracle.previous_change(t));
    }

    #[test]
    fn periods_match_oracle(spec in schedule(), (a, b) in span(7)) {
        let Some((engine, oracle)) = both(&spec) else { return Ok(()) };
        prop_assert_eq!(engine.periods(a, b).collect::<Vec<_>>(), oracle.periods(a, b));
    }

    #[test]
    fn periods_sum_to_between_over_long_ranges(spec in schedule(), (a, b) in span(400)) {
        let Some(engine) = engine(&spec) else { return Ok(()) };
        let periods: Vec<_> = engine.periods(a, b).collect();
        let total: SignedDuration = periods.iter().map(|p| p.end.duration_since(p.start)).sum();
        prop_assert_eq!(total, engine.between(a, b));
        for pair in periods.windows(2) {
            prop_assert!(pair[0].end < pair[1].start);
            prop_assert!(!engine.is_working(pair[0].end));
        }
        prop_assert!(periods.iter().all(|p| a <= p.start && p.start < p.end && p.end <= b));
    }
}

/// Compares `status`, `next_change` and `previous_change` at `t` with the
/// periods around it. The periods reach further than `limit`, the search bound.
fn assert_changes_follow_from_periods(schedule: &Schedule, limit: SignedDuration, t: Timestamp) {
    let reach = limit + SignedDuration::from_hours(24);
    let lo = t.checked_sub(reach).unwrap_or(Timestamp::MIN);
    let hi = t.checked_add(reach).unwrap_or(Timestamp::MAX);
    let periods: Vec<_> = schedule.periods(lo, hi).collect();
    let open = periods.iter().find(|p| p.contains(&t));

    let next = match open {
        Some(p) => Some(p.end),
        None => periods.iter().map(|p| p.start).find(|&start| start > t),
    };
    let next = next.filter(|&x| x < Timestamp::MAX && x.duration_since(t) <= limit);
    let status = match open {
        Some(_) => Status::Open { closes_at: next },
        None => Status::Closed { opens_at: next },
    };
    assert_eq!(schedule.status(t), status, "status({t})");
    assert_eq!(schedule.next_change(t), next, "next_change({t})");

    let previous = match open {
        Some(p) => Some(p.start),
        None => periods.iter().map(|p| p.end).rfind(|&end| end <= t),
    };
    let previous = previous
        .filter(|&x| Timestamp::MIN < x && x < Timestamp::MAX && t.duration_since(x) <= limit);
    assert_eq!(
        schedule.previous_change(t),
        previous,
        "previous_change({t})"
    );
}

#[test]
fn changes_follow_from_periods_near_the_ends_of_the_range() {
    let hour = SignedDuration::from_hours(1);
    let limit = 366 * 24 * hour;
    for (start, end) in [("09:00", "17:00"), ("22:00", "06:00"), ("00:00", "00:00")] {
        for days in [
            r#"["wed"]"#,
            r#"["mon", "tue", "wed", "thu", "fri", "sat", "sun"]"#,
        ] {
            let spec = format!(
                r#"{{"zone": "UTC", "workdays": [{{"start": "{start}", "end": "{end}",
                    "days": {days}}}]}}"#
            );
            let schedule = build(&serde_json::from_str(&spec).unwrap()).unwrap();
            for hours in (0..=9 * 24).step_by(5) {
                let after = Timestamp::MIN + hours * hour;
                let before = Timestamp::MAX - hours * hour;
                assert_changes_follow_from_periods(&schedule, limit, after);
                assert_changes_follow_from_periods(&schedule, limit, before);
            }
        }
    }
}

proptest! {
    #![proptest_config(property_config(64))]

    /// Also at the edges of the next period, where an answer changes.
    #[test]
    fn changes_follow_from_periods(spec in schedule(), t in moment()) {
        let Some(engine) = engine(&spec) else { return Ok(()) };
        let holidays: usize = spec.holidays.iter().map(|h| h.all_dates().len()).sum();
        let special: BTreeSet<Date> =
            spec.specialdays.iter().flat_map(SpecialDaySpec::all_dates).collect();
        let dates = i64::try_from(holidays + special.len()).unwrap();
        let limit = SignedDuration::from_hours(24 * (366 + 7 * dates));

        assert_changes_follow_from_periods(&engine, limit, t);
        if let Some(period) = found(engine.next_period(t)) {
            let tick = SignedDuration::from_nanos(1);
            for edge in [period.start, period.end] {
                for t in [edge - tick, edge, edge + tick] {
                    assert_changes_follow_from_periods(&engine, limit, t);
                }
            }
        }
    }
}

const ROLLS: [Roll; 4] = [
    Roll::Following,
    Roll::Preceding,
    Roll::ModifiedFollowing,
    Roll::ModifiedPreceding,
];

fn roll_name(roll: Roll) -> &'static str {
    match roll {
        Roll::Following => "following",
        Roll::Preceding => "preceding",
        Roll::ModifiedFollowing => "modified_following",
        Roll::ModifiedPreceding => "modified_preceding",
        _ => panic!("unknown roll {roll:?}"),
    }
}

fn plus(d: Date, days: i64) -> Date {
    d.checked_add(days.days())
        .expect("2026 is far from the range limits")
}

/// Every date from `a` up to but not including `b`.
fn dates(a: Date, b: Date) -> impl Iterator<Item = Date> {
    std::iter::successors(Some(a), |d| d.tomorrow().ok()).take_while(move |d| *d < b)
}

proptest! {
    #![proptest_config(property_config(64))]

    #[test]
    fn hours_on_matches_oracle(spec in schedule(), d in day()) {
        let Some((engine, oracle)) = both(&spec) else { return Ok(()) };
        let hours = engine.hours_on(d);
        prop_assert_eq!(&hours, &oracle.hours_on(d));
        prop_assert_eq!(engine.is_business_day(d), !hours.is_empty());
        prop_assert_eq!(engine.is_business_day(d), oracle.is_business_day(d));
    }
}

proptest! {
    #![proptest_config(property_config(32))]

    #[test]
    fn business_days_matches_oracle(spec in schedule(), a in day(), len in -21i64..=21) {
        let Some((engine, oracle)) = both(&spec) else { return Ok(()) };
        let b = plus(a, len);
        prop_assert_eq!(engine.business_days(a, b), oracle.business_days(a, b));
    }

    #[test]
    fn add_business_days_matches_oracle(
        spec in schedule(),
        d in day(),
        n in -5i64..=5,
        roll in prop::sample::select(&ROLLS[..]),
    ) {
        let Some((engine, oracle)) = both(&spec) else { return Ok(()) };
        prop_assert_eq!(
            engine.add_business_days(d, n, roll).map_err(|e| error_name(&e)),
            oracle.add_business_days(d, n, roll_name(roll)).map_err(oracle_error_name)
        );
    }
}

// Ranges of many weeks, so that the engine skips weeks that repeat the one
// before.
proptest! {
    #![proptest_config(property_config(256))]

    #[test]
    fn business_days_counts_each_business_date(spec in schedule(), a in day(), len in 0i64..=400) {
        let Some(engine) = engine(&spec) else { return Ok(()) };
        let b = plus(a, len);
        let count = dates(a, b).filter(|&d| engine.is_business_day(d)).count();
        prop_assert_eq!(engine.business_days(a, b), i64::try_from(count).unwrap());
    }

    #[test]
    fn business_days_is_antisymmetric_and_additive(
        spec in schedule(),
        a in day(),
        x in -400i64..=400,
        y in -400i64..=400,
    ) {
        let Some(engine) = engine(&spec) else { return Ok(()) };
        let (b, c) = (plus(a, x), plus(a, y));
        prop_assert_eq!(engine.business_days(a, b), -engine.business_days(b, a));
        prop_assert_eq!(
            engine.business_days(a, b) + engine.business_days(b, c),
            engine.business_days(a, c)
        );
    }

    #[test]
    fn add_business_days_round_trips(spec in schedule(), a in day(), n in -300i64..=300) {
        let Some(engine) = engine(&spec) else { return Ok(()) };
        if !engine.is_business_day(a) {
            return Ok(());
        }
        let Some(x) = found(engine.add_business_days(a, n, Roll::Following)) else { return Ok(()) };
        // With `x` a business day, the count pins it to the `n`th one.
        prop_assert!(engine.is_business_day(x));
        prop_assert_eq!(engine.business_days(a, x), n);
    }

    #[test]
    fn rolled_dates_are_business_days_and_stay_put(
        spec in schedule(),
        d in day(),
        roll in prop::sample::select(&ROLLS[..]),
    ) {
        let Some(engine) = engine(&spec) else { return Ok(()) };
        let Some(x) = found(engine.add_business_days(d, 0, roll)) else { return Ok(()) };
        prop_assert!(engine.is_business_day(x));
        prop_assert_eq!(engine.add_business_days(x, 0, roll), Ok(x));
    }

    /// Modified following gives the first business day on or after `d` in
    /// its month, or else the last one before `d` in its month; modified
    /// preceding the other way round. A month without a business day is
    /// skipped.
    #[test]
    fn modified_rolls_stay_in_the_month_when_they_can(
        spec in schedule(),
        d in day(),
        following in any::<bool>(),
    ) {
        let Some(engine) = engine(&spec) else { return Ok(()) };
        let business = |&x: &Date| engine.is_business_day(x);
        let after: Vec<Date> = dates(d, plus(d.last_of_month(), 1)).filter(business).collect();
        let before: Vec<Date> = dates(d.first_of_month(), plus(d, 1)).filter(business).collect();
        let (roll, expected) = if following {
            (Roll::ModifiedFollowing, after.first().or(before.last()))
        } else {
            (Roll::ModifiedPreceding, before.last().or(after.first()))
        };
        let Some(&expected) = expected else { return Ok(()) };
        prop_assert_eq!(engine.add_business_days(d, 0, roll), Ok(expected));
    }
}
