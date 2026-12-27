// SPDX-FileCopyrightText: 2026 Karthik P
// SPDX-License-Identifier: MIT

//! Callgrind instruction counts for the Rust cases in `benchmarks/README.md`.

mod common;

use std::hint::black_box;
use std::ops::RangeInclusive;

use gungraun::prelude::*;
use gungraun::{Callgrind, EventKind};
use jiff::civil::{date, Date};
use jiff::{SignedDuration, Timestamp};
use workclock::{CombinedSchedule, Error, HolidayRules, Roll, Schedule, Status};

use common::{
    at, combination_window, england_holiday_rules, new_york_office, office, pairs, LUNCH_BREAK,
    ONE_YEAR, OPEN, THIRTY_YEARS,
};

/// The next change is on Monday, past a period search's first window.
const SATURDAY: &str = "2026-03-14T12:00:00Z";

// The inputs are leaked so that dropping them is not counted.

fn interval(start: &str, end: &str) -> (&'static Schedule, Timestamp, Timestamp) {
    (Box::leak(Box::new(office())), at(start), at(end))
}

fn batch_input(n: i64) -> (&'static Schedule, &'static [(Timestamp, Timestamp)]) {
    (Box::leak(Box::new(office())), pairs(n).leak())
}

#[library_benchmark]
#[bench::single(args = ("2026-03-10T10:15:00Z", "2026-03-10T15:45:00Z"), setup = interval)]
#[bench::year(args = ("2026-01-01T00:00:00Z", "2027-01-01T00:00:00Z"), setup = interval)]
fn between((schedule, a, b): (&Schedule, Timestamp, Timestamp)) -> SignedDuration {
    black_box(schedule.between(black_box(a), black_box(b)))
}

#[library_benchmark]
#[bench::batch(args = (10_000), setup = batch_input)]
fn batch((schedule, pairs): (&Schedule, &[(Timestamp, Timestamp)])) -> SignedDuration {
    // Callgrind counts only inside functions matching
    // `*::__gungraun_wrapper_mod::*`, and entering a closure defined here
    // would toggle counting off, so this is a loop rather than `map` and `sum`.
    let mut total = SignedDuration::ZERO;
    for &(a, b) in black_box(pairs) {
        total += schedule.between(a, b);
    }
    black_box(total)
}

fn on_date(d: Date) -> (&'static Schedule, Date) {
    (Box::leak(Box::new(office())), d)
}

fn on_dates(a: Date, b: Date) -> (&'static Schedule, Date, Date) {
    (Box::leak(Box::new(office())), a, b)
}

#[library_benchmark]
#[bench::tuesday(args = (date(2026, 3, 10)), setup = on_date)]
fn is_business_day((schedule, d): (&Schedule, Date)) -> bool {
    black_box(schedule.is_business_day(black_box(d)))
}

#[library_benchmark]
#[bench::year(args = (date(2026, 1, 1), date(2027, 1, 1)), setup = on_dates)]
fn business_days((schedule, a, b): (&Schedule, Date, Date)) -> i64 {
    black_box(schedule.business_days(black_box(a), black_box(b)))
}

#[library_benchmark]
#[bench::twenty(args = (date(2026, 3, 10)), setup = on_date)]
fn add_business_days((schedule, d): (&Schedule, Date)) -> Result<Date, Error> {
    black_box(schedule.add_business_days(black_box(d), 20, Roll::Following))
}

fn at_instant(t: &str) -> (&'static Schedule, Timestamp) {
    (Box::leak(Box::new(office())), at(t))
}

#[library_benchmark(setup = at_instant)]
#[bench::open(OPEN)]
#[bench::closed(LUNCH_BREAK)]
#[bench::weekend(SATURDAY)]
fn status((schedule, t): (&Schedule, Timestamp)) -> Status {
    black_box(schedule.status(black_box(t)))
}

#[library_benchmark(setup = at_instant)]
#[bench::open(OPEN)]
#[bench::closed(LUNCH_BREAK)]
#[bench::weekend(SATURDAY)]
fn next_change((schedule, t): (&Schedule, Timestamp)) -> Option<Timestamp> {
    black_box(schedule.next_change(black_box(t)))
}

#[library_benchmark(setup = at_instant)]
#[bench::open(OPEN)]
#[bench::closed(LUNCH_BREAK)]
#[bench::weekend(SATURDAY)]
fn previous_change((schedule, t): (&Schedule, Timestamp)) -> Option<Timestamp> {
    black_box(schedule.previous_change(black_box(t)))
}

fn holiday_input(years: RangeInclusive<i16>) -> (&'static HolidayRules, RangeInclusive<i16>) {
    (Box::leak(Box::new(england_holiday_rules())), years)
}

#[library_benchmark(setup = holiday_input)]
#[bench::one_year(ONE_YEAR)]
#[bench::thirty_years(THIRTY_YEARS)]
fn expand((rules, years): (&HolidayRules, RangeInclusive<i16>)) {
    drop(black_box(rules.expand(black_box(years))));
}

fn combined_input(
    combine: fn(&Schedule, &Schedule) -> CombinedSchedule,
) -> (&'static CombinedSchedule, Timestamp, Timestamp) {
    let combined = combine(&office(), &new_york_office());
    let (a, b) = combination_window();
    (Box::leak(Box::new(combined)), a, b)
}

#[library_benchmark(setup = combined_input)]
#[bench::intersection(|a, b| a.intersect(b))]
#[bench::union(|a, b| a.union(b))]
#[bench::difference(|a, b| a.minus(b))]
fn combined_between((schedule, a, b): (&CombinedSchedule, Timestamp, Timestamp)) -> SignedDuration {
    black_box(schedule.between(black_box(a), black_box(b)))
}

library_benchmark_group!(
    name = per_call,
    config = LibraryBenchmarkConfig::default()
        .tool(Callgrind::default().soft_limits([(EventKind::Ir, 3.0)])),
    benchmarks = [between]
);

library_benchmark_group!(name = many, benchmarks = [batch]);

library_benchmark_group!(
    name = dates,
    benchmarks = [is_business_day, business_days, add_business_days]
);

library_benchmark_group!(
    name = core_operations,
    config = LibraryBenchmarkConfig::default()
        .tool(Callgrind::default().soft_limits([(EventKind::Ir, 3.0)])),
    benchmarks = [
        status,
        next_change,
        previous_change,
        expand,
        combined_between
    ]
);

main!(
    library_benchmark_groups = per_call,
    many,
    dates,
    core_operations
);
