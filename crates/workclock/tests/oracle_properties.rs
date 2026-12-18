// SPDX-FileCopyrightText: 2026 Karthik P
// SPDX-License-Identifier: MIT

//! Invariants the oracle must satisfy on random schedules. They check the
//! oracle and the generators before the engine is compared against them.
//!
//! The oracle is slow by design, so each property defaults to 32 cases.
//! Set `PROPTEST_CASES` to override that count.

mod support {
    pub mod oracle;
    pub mod proptest_config;
    pub mod spec;
    pub mod strategies;
}

use jiff::SignedDuration;
use proptest::prelude::*;

use support::oracle::{Oracle, OracleError};
use support::proptest_config::property_config;
use support::strategies::{day, duration, moment, schedule, span};

const MINUTE: SignedDuration = SignedDuration::from_mins(1);

#[test]
fn property_case_count() {
    let cases = std::env::var("PROPTEST_CASES");
    if cases.as_deref() == Ok("5000") {
        assert_eq!(property_config(32).cases, 5_000);
        return;
    }
    if matches!(cases, Err(std::env::VarError::NotPresent)) {
        let expected = if std::env::var("WORKCLOCK_DEEP_PROPERTIES").as_deref() == Ok("1") {
            320
        } else {
            32
        };
        assert_eq!(property_config(32).cases, expected);
    }

    // Give Proptest a fresh process so it reads the override on initialization.
    let output = std::process::Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "property_case_count"])
        .env("PROPTEST_CASES", "5000")
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "property case count check failed: {}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr),
    );
}

/// Builds the oracle, skipping schedules that have no working time.
fn oracle(spec: &support::spec::ScheduleSpec) -> Option<Oracle> {
    match Oracle::build(spec) {
        Ok(o) => Some(o),
        Err(OracleError::NoWorkingTime) => None,
        Err(e) => panic!("unexpected build error {e:?}"),
    }
}

proptest! {
    #![proptest_config(property_config(32))]

    #[test]
    fn between_is_antisymmetric(spec in schedule(), (a, b) in span(3)) {
        let Some(o) = oracle(&spec) else { return Ok(()) };
        prop_assert_eq!(o.between(a, b), -o.between(b, a));
    }

    #[test]
    fn between_is_additive(spec in schedule(), (a, b) in span(2), extra in 0i64..=2 * 24 * 60) {
        let Some(o) = oracle(&spec) else { return Ok(()) };
        let c = b + SignedDuration::from_mins(extra);
        prop_assert_eq!(o.between(a, b) + o.between(b, c), o.between(a, c));
    }

    #[test]
    fn add_consumes_exactly_d(spec in schedule(), t in moment(), d in duration(8)) {
        let Some(o) = oracle(&spec) else { return Ok(()) };
        let x = o.add(t, d).expect("2026 is far from the range limits");
        prop_assert_eq!(o.between(t, x), d);
    }

    #[test]
    fn add_returns_the_earliest_instant(spec in schedule(), t in moment(), d in duration(8)) {
        let Some(o) = oracle(&spec) else { return Ok(()) };
        prop_assume!(d.is_positive());
        let x = o.add(t, d).expect("2026 is far from the range limits");
        prop_assert!(o.is_working(x - MINUTE), "the minute before {x} is not working time");
    }

    #[test]
    fn sub_returns_the_latest_instant(spec in schedule(), t in moment(), d in duration(8)) {
        let Some(o) = oracle(&spec) else { return Ok(()) };
        prop_assume!(d.is_positive());
        let x = o.sub(t, d).expect("2026 is far from the range limits");
        prop_assert_eq!(o.between(x, t), d);
        prop_assert!(o.is_working(x), "the minute at {x} is not working time");
    }

    #[test]
    fn zero_duration_is_identity(spec in schedule(), t in moment()) {
        let Some(o) = oracle(&spec) else { return Ok(()) };
        prop_assert_eq!(o.add(t, SignedDuration::ZERO), Ok(t));
        prop_assert_eq!(o.sub(t, SignedDuration::ZERO), Ok(t));
    }

    #[test]
    fn hours_on_is_working_time(spec in schedule(), d in day()) {
        let Some(o) = oracle(&spec) else { return Ok(()) };
        let hours = o.hours_on(d);
        for pair in hours.windows(2) {
            prop_assert!(pair[0].end < pair[1].start);
        }
        for period in hours {
            prop_assert_eq!(o.between(period.start, period.end), period.end.duration_since(period.start));
        }
    }

    #[test]
    fn add_business_days_counts_n(spec in schedule(), d in day(), n in -5i64..=5) {
        let Some(o) = oracle(&spec) else { return Ok(()) };
        prop_assume!(o.is_business_day(d));
        let Ok(x) = o.add_business_days(d, n, "following") else { return Ok(()) };
        prop_assert_eq!(o.business_days(d, x), n);
    }
}
