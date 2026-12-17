#![no_main]
// SPDX-FileCopyrightText: 2026 Karthik P
// SPDX-License-Identifier: MIT

use arbitrary::Arbitrary;
use jiff::SignedDuration;
use libfuzzer_sys::fuzz_target;
use workclock_fuzz::{Duration, Instant, ScheduleInput, Window};

#[derive(Arbitrary, Debug)]
struct Input {
    schedule: ScheduleInput,
    t: Instant,
    window: Window,
    d: Duration,
}

fuzz_target!(|input: Input| {
    let Some(schedule) = input.schedule.build() else {
        return;
    };
    let a = input.t.get();
    let Ok(b) = a.checked_add(input.window.get()) else {
        return;
    };
    let d = input.d.get();

    assert_eq!(schedule.between(a, a), SignedDuration::ZERO);
    let ab = schedule.between(a, b);
    assert_eq!(ab, -schedule.between(b, a));

    let (lo, hi) = if a <= b { (a, b) } else { (b, a) };
    let mut total = SignedDuration::ZERO;
    let mut previous_end = None;
    for period in schedule.periods(lo, hi) {
        assert!(lo <= period.start && period.start < period.end && period.end <= hi);
        if let Some(end) = previous_end {
            assert!(end < period.start, "periods touch or overlap");
        }
        total += period.end.duration_since(period.start);
        previous_end = Some(period.end);
    }
    assert_eq!(total, ab.abs());

    if d.is_positive() {
        if let Ok(u) = schedule.add(a, d) {
            assert_eq!(schedule.between(a, u), d);
        }
        if let Ok(u) = schedule.sub(a, d) {
            assert_eq!(schedule.between(u, a), d);
        }
    }

    if let Some(change) = schedule.next_change(a) {
        assert!(a < change && schedule.is_working(a) != schedule.is_working(change));
        assert_eq!(schedule.previous_change(change), Some(change));
    }
    if let Some(change) = schedule.previous_change(a) {
        assert!(change <= a && schedule.is_working(a) == schedule.is_working(change));
    }

    let next = schedule.next_period(a);
    assert_eq!(
        schedule.is_working(a),
        next.as_ref().is_ok_and(|p| p.start == a)
    );
    if let Ok(p) = next {
        assert!(a <= p.start && p.start < p.end);
    }
    if let Ok(p) = schedule.previous_period(a) {
        assert!(p.start < p.end && p.end <= a);
    }
});
