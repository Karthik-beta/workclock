// SPDX-FileCopyrightText: 2026 Karthik P
// SPDX-License-Identifier: MIT

//! Typed Rust control for the C ABI benchmark.

use std::{hint::black_box, time::Instant};

use jiff::{civil::time, SignedDuration, Timestamp};
use workclock::{Schedule, Weekdays, WorkDay};

const BATCHES: usize = 21;
const CALLS: u32 = 10_000;

fn call_batch(schedule: &Schedule, start: Timestamp, end: Timestamp) {
    for _ in 0..CALLS {
        let _ = black_box(schedule.between(black_box(start), black_box(end)));
    }
}

fn main() {
    let schedule = Schedule::builder()
        .time_zone("UTC")
        .rule(WorkDay::new(
            time(9, 0, 0, 0),
            time(17, 0, 0, 0),
            Weekdays::MON_TO_FRI,
        ))
        .build()
        .unwrap();
    let start: Timestamp = "2026-01-05T09:00:00Z".parse().unwrap();
    let end: Timestamp = "2026-01-05T10:30:00Z".parse().unwrap();
    assert_eq!(
        schedule.between(start, end),
        SignedDuration::from_secs(5400)
    );
    call_batch(&schedule, start, end);

    let mut samples = [0.0; BATCHES];
    for sample in &mut samples {
        let timer = Instant::now();
        call_batch(&schedule, start, end);
        *sample = timer.elapsed().as_secs_f64() * 1e9 / f64::from(CALLS);
    }

    samples.sort_unstable_by(f64::total_cmp);
    let p95 = (95 * BATCHES).div_ceil(100) - 1;
    println!(
        "| Typed Rust | {:.1} | {:.1} | {:.1} |",
        samples[0],
        samples[BATCHES / 2],
        samples[p95]
    );
}
