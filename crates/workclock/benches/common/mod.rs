// SPDX-FileCopyrightText: 2026 Karthik P
// SPDX-License-Identifier: MIT

//! The schedule and inputs shared by the Rust benchmarks.

use std::ops::RangeInclusive;

use jiff::civil::{date, time, Weekday::Monday};
use jiff::{SignedDuration, Timestamp};
use workclock::{
    Break, HolidayRules, Holidays, Observed, RecurringHoliday, Schedule, Weekdays, WorkDay,
};

pub const OPEN: &str = "2026-03-10T10:15:00Z";
pub const LUNCH_BREAK: &str = "2026-03-10T12:30:00Z";
pub const ONE_YEAR: RangeInclusive<i16> = 2027..=2027;
pub const THIRTY_YEARS: RangeInclusive<i16> = 2027..=2056;

pub fn office() -> Schedule {
    let holidays = [
        date(2026, 1, 1),
        date(2026, 4, 3),
        date(2026, 4, 6),
        date(2026, 5, 4),
        date(2026, 5, 25),
        date(2026, 8, 31),
        date(2026, 12, 25),
        date(2026, 12, 28),
        date(2027, 1, 1),
        date(2027, 3, 26),
        date(2027, 3, 29),
        date(2027, 5, 3),
        date(2027, 5, 31),
        date(2027, 8, 30),
        date(2027, 12, 27),
        date(2027, 12, 28),
    ];
    let days = Weekdays::MON_TO_FRI;
    Schedule::builder()
        .time_zone("Europe/London")
        .rule(WorkDay::new(time(9, 0, 0, 0), time(17, 0, 0, 0), days))
        .rule(Break::new(time(12, 0, 0, 0), time(13, 0, 0, 0), days))
        .rule(Holidays::new(holidays))
        .build()
        .unwrap()
}

pub fn at(text: &str) -> Timestamp {
    text.parse().unwrap()
}

pub fn new_york_office() -> Schedule {
    Schedule::builder()
        .time_zone("America/New_York")
        .rule(WorkDay::new(
            time(9, 0, 0, 0),
            time(17, 0, 0, 0),
            Weekdays::MON_TO_FRI,
        ))
        .build()
        .unwrap()
}

pub fn combination_window() -> (Timestamp, Timestamp) {
    (at("2026-03-23T00:00:00Z"), at("2026-03-30T00:00:00Z"))
}

pub fn england_holiday_rules() -> HolidayRules {
    HolidayRules::new([
        RecurringHoliday::fixed(1, 1).unwrap(),
        RecurringHoliday::easter(-2).unwrap(),
        RecurringHoliday::easter(1).unwrap(),
        RecurringHoliday::nth_weekday(5, 1, Monday).unwrap(),
        RecurringHoliday::last_weekday(5, Monday).unwrap(),
        RecurringHoliday::last_weekday(8, Monday).unwrap(),
        RecurringHoliday::fixed(12, 25).unwrap(),
        RecurringHoliday::fixed(12, 26).unwrap(),
    ])
    .observed(Observed::Next)
}

/// Pair `i` starts `i * 7919 mod 525600` minutes into 2026 and lasts
/// `i * 104729 mod 10080` minutes, so up to a week.
pub fn pairs(n: i64) -> Vec<(Timestamp, Timestamp)> {
    let base = at("2026-01-01T00:00:00Z");
    (0..n)
        .map(|i| {
            let start = base + SignedDuration::from_mins(i * 7919 % 525_600);
            let end = start + SignedDuration::from_mins(i * 104_729 % 10_080);
            (start, end)
        })
        .collect()
}
