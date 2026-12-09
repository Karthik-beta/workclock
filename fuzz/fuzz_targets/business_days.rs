#![no_main]
// SPDX-FileCopyrightText: 2026 Karthik P
// SPDX-License-Identifier: MIT

use arbitrary::Arbitrary;
use jiff::ToSpan;
use libfuzzer_sys::fuzz_target;
use workclock::Roll;
use workclock_fuzz::{Day, Instant, Minute, ScheduleInput};

#[derive(Arbitrary, Debug)]
struct Input {
    schedule: ScheduleInput,
    a: Day,
    /// Days from `a` to `b`, short enough to check one date at a time.
    span: i8,
    n: i16,
    roll: u8,
    t: Instant,
    cutoff: Option<Minute>,
}

fuzz_target!(|input: Input| {
    let Some(schedule) = input.schedule.build() else {
        return;
    };
    let a = input.a.get();
    let Ok(b) = a.checked_add(i64::from(input.span).days()) else {
        return;
    };

    for date in [a, b] {
        let hours = schedule.hours_on(date);
        assert_eq!(schedule.is_business_day(date), !hours.is_empty());
        for pair in hours.windows(2) {
            assert!(pair[0].end < pair[1].start, "hours touch or overlap");
        }
        assert!(hours.iter().all(|p| p.start < p.end));
    }

    assert_eq!(schedule.business_days(a, a), 0);
    let ab = schedule.business_days(a, b);
    assert_eq!(ab, -schedule.business_days(b, a));
    let (lo, hi) = (a.min(b), a.max(b));
    let mut count = 0;
    let mut date = lo;
    while date < hi {
        count += i64::from(schedule.is_business_day(date));
        date = date.tomorrow().unwrap();
    }
    assert_eq!(
        ab.abs(),
        count,
        "business_days disagrees with a count by date"
    );

    let roll = match input.roll % 4 {
        0 => Roll::Following,
        1 => Roll::Preceding,
        2 => Roll::ModifiedFollowing,
        _ => Roll::ModifiedPreceding,
    };
    let n = i64::from(input.n % 1000);
    if let Ok(r) = schedule.add_business_days(a, n, roll) {
        assert!(schedule.is_business_day(r));
        if n == 0 {
            if schedule.is_business_day(a) {
                assert_eq!(r, a);
            }
            match roll {
                Roll::Following => assert!(r >= a),
                Roll::Preceding => assert!(r <= a),
                _ => {}
            }
        } else {
            assert_eq!(n > 0, r > a);
            if schedule.is_business_day(a) {
                assert_eq!(schedule.business_days(a, r), n);
            }
        }
    }

    let cutoff = input.cutoff.as_ref().map(Minute::get);
    if let Ok(d) = schedule.business_date_of(input.t.get(), cutoff) {
        assert!(schedule.is_business_day(d));
    }
});
