// SPDX-FileCopyrightText: 2026 Karthik P
// SPDX-License-Identifier: MIT

//! Wall-clock benchmarks for the Rust cases in `benchmarks/README.md`.

mod common;

use std::hint::black_box;

use criterion::{criterion_group, criterion_main, Criterion};
use jiff::civil::date;
use jiff::SignedDuration;
use workclock::Roll;

use common::{
    at, combination_window, england_holiday_rules, new_york_office, office, pairs, LUNCH_BREAK,
    ONE_YEAR, OPEN, THIRTY_YEARS,
};

fn benches(c: &mut Criterion) {
    let schedule = office();

    let (a, b) = (at("2026-03-10T10:15:00Z"), at("2026-03-10T15:45:00Z"));
    c.bench_function("single", |bench| {
        bench.iter(|| schedule.between(black_box(a), black_box(b)));
    });

    let (a, b) = (at("2026-01-01T00:00:00Z"), at("2027-01-01T00:00:00Z"));
    c.bench_function("year", |bench| {
        bench.iter(|| schedule.between(black_box(a), black_box(b)));
    });

    let pairs = pairs(1_000_000);
    let mut group = c.benchmark_group("batch");
    group.sample_size(10);
    group.bench_function("1M", |bench| {
        bench.iter(|| {
            black_box(&pairs)
                .iter()
                .map(|&(a, b)| schedule.between(a, b))
                .sum::<SignedDuration>()
        });
    });
    group.finish();

    let mut group = c.benchmark_group("business_days");
    let (tuesday, a, b) = (date(2026, 3, 10), date(2026, 1, 1), date(2027, 1, 1));
    group.bench_function("is_business_day", |bench| {
        bench.iter(|| schedule.is_business_day(black_box(tuesday)));
    });
    group.bench_function("year", |bench| {
        bench.iter(|| schedule.business_days(black_box(a), black_box(b)));
    });
    group.bench_function("add_20", |bench| {
        bench.iter(|| schedule.add_business_days(black_box(tuesday), 20, Roll::Following));
    });
    group.finish();
}

fn core_operations(c: &mut Criterion) {
    let schedule = office();
    let mut group = c.benchmark_group("changes");
    for (case, t) in [("open", at(OPEN)), ("closed", at(LUNCH_BREAK))] {
        group.bench_function(format!("status_{case}"), |bench| {
            bench.iter(|| schedule.status(black_box(t)));
        });
        group.bench_function(format!("next_change_{case}"), |bench| {
            bench.iter(|| schedule.next_change(black_box(t)));
        });
        group.bench_function(format!("previous_change_{case}"), |bench| {
            bench.iter(|| schedule.previous_change(black_box(t)));
        });
    }
    group.finish();

    let rules = england_holiday_rules();
    let mut group = c.benchmark_group("holiday_expansion");
    for (case, years) in [("one_year", ONE_YEAR), ("thirty_years", THIRTY_YEARS)] {
        group.bench_function(case, |bench| {
            bench.iter(|| drop(black_box(rules.expand(black_box(years.clone())))));
        });
    }
    group.finish();

    let other = new_york_office();
    let (a, b) = combination_window();
    let mut group = c.benchmark_group("combinations");
    for (case, combined) in [
        ("intersection", schedule.intersect(&other)),
        ("union", schedule.union(&other)),
        ("difference", schedule.minus(&other)),
    ] {
        group.bench_function(case, |bench| {
            bench.iter(|| combined.between(black_box(a), black_box(b)));
        });
    }
    group.finish();
}

criterion_group!(workclock, benches, core_operations);
criterion_main!(workclock);
