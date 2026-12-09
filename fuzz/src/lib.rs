// SPDX-FileCopyrightText: 2026 Karthik P
// SPDX-License-Identifier: MIT

//! Inputs shared by the fuzz targets.

use arbitrary::Arbitrary;
use jiff::civil::{Date, Time, Weekday};
use jiff::{SignedDuration, Timestamp, ToSpan};
use workclock::{Break, Holidays, Schedule, SpecialDay, Weekdays, WorkDay};

const ZONES: [&str; 6] = [
    "UTC",
    "America/New_York",
    "Europe/London",
    "Asia/Kolkata",
    "Australia/Lord_Howe",
    "Pacific/Apia",
];

/// 1900-01-01T00:00:00Z and 2200-01-01T00:00:00Z.
const FIRST_SECOND: i64 = -2_208_988_800;
const LAST_SECOND: i64 = 7_258_118_400;
const DAY: i64 = 86_400;

#[derive(Arbitrary, Debug)]
pub struct ScheduleInput {
    zone: Option<u8>,
    work: Vec<Hours>,
    breaks: Vec<Hours>,
    holidays: Vec<u32>,
    holiday_zone: Option<u8>,
    special_days: Vec<Special>,
}

#[derive(Arbitrary, Debug)]
struct Hours {
    start: u16,
    end: u16,
    days: u8,
    zone: Option<u8>,
}

#[derive(Arbitrary, Debug)]
struct Special {
    start: u16,
    end: u16,
    dates: Vec<u32>,
    zone: Option<u8>,
}

impl ScheduleInput {
    /// The schedule, or `None` when the builder rejects it.
    #[must_use]
    pub fn build(&self) -> Option<Schedule> {
        let mut builder = Schedule::builder();
        if let Some(zone) = self.zone {
            builder = builder.time_zone(zone_name(zone));
        }
        for hours in self.work.iter().take(4) {
            let mut rule =
                WorkDay::new(minute(hours.start), minute(hours.end), weekdays(hours.days));
            if let Some(zone) = hours.zone {
                rule = rule.time_zone(zone_name(zone));
            }
            builder = builder.rule(rule);
        }
        for hours in self.breaks.iter().take(2) {
            let mut rule = Break::new(minute(hours.start), minute(hours.end), weekdays(hours.days));
            if let Some(zone) = hours.zone {
                rule = rule.time_zone(zone_name(zone));
            }
            builder = builder.rule(rule);
        }
        let mut holidays = Holidays::new(self.holidays.iter().take(6).map(|&n| date(n)));
        if let Some(zone) = self.holiday_zone {
            holidays = holidays.time_zone(zone_name(zone));
        }
        builder = builder.rule(holidays);
        for special in self.special_days.iter().take(3) {
            let dates = special.dates.iter().take(3).map(|&n| date(n));
            let mut rule = SpecialDay::new(minute(special.start), minute(special.end), dates);
            if let Some(zone) = special.zone {
                rule = rule.time_zone(zone_name(zone));
            }
            builder = builder.rule(rule);
        }
        builder.build().ok()
    }
}

/// An instant in 1900–2200, or now and then one within a year of either end
/// of the range of `Timestamp`.
#[derive(Arbitrary, Debug)]
pub struct Instant {
    kind: u8,
    seconds: i64,
}

impl Instant {
    #[must_use]
    pub fn get(&self) -> Timestamp {
        let near = SignedDuration::from_secs(self.seconds.rem_euclid(366 * DAY));
        match self.kind {
            0 => Timestamp::MIN.checked_add(near).unwrap(),
            1 => Timestamp::MAX.checked_sub(near).unwrap(),
            _ => {
                let second = FIRST_SECOND + self.seconds.rem_euclid(LAST_SECOND - FIRST_SECOND);
                Timestamp::from_second(second).unwrap()
            }
        }
    }
}

/// A duration within ten years either way.
#[derive(Arbitrary, Debug)]
pub struct Duration(i64);

impl Duration {
    #[must_use]
    pub fn get(&self) -> SignedDuration {
        SignedDuration::from_secs(self.0 % (10 * 366 * DAY))
    }
}

/// A duration within 60 days either way, short enough to walk every period.
#[derive(Arbitrary, Debug)]
pub struct Window(i32);

impl Window {
    #[must_use]
    pub fn get(&self) -> SignedDuration {
        SignedDuration::from_secs(i64::from(self.0) % (60 * DAY))
    }
}

/// A date in 1900–2200.
#[derive(Arbitrary, Debug)]
pub struct Day(u32);

impl Day {
    #[must_use]
    pub fn get(&self) -> Date {
        date(self.0)
    }
}

/// A wall-clock time to the minute.
#[derive(Arbitrary, Debug)]
pub struct Minute(u16);

impl Minute {
    #[must_use]
    pub fn get(&self) -> Time {
        minute(self.0)
    }
}

fn zone_name(n: u8) -> &'static str {
    ZONES[usize::from(n) % ZONES.len()]
}

fn minute(n: u16) -> Time {
    let n = n % (24 * 60);
    Time::new((n / 60) as i8, (n % 60) as i8, 0, 0).unwrap()
}

fn weekdays(mask: u8) -> Weekdays {
    (1..=7)
        .filter(|i| mask & (1 << (i - 1)) != 0)
        .map(|i| Weekday::from_monday_one_offset(i).unwrap())
        .collect()
}

fn date(n: u32) -> Date {
    let days = i64::from(n) % ((LAST_SECOND - FIRST_SECOND) / DAY);
    Date::constant(1900, 1, 1) + days.days()
}
