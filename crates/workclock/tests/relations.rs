// SPDX-FileCopyrightText: 2026 Karthik P
// SPDX-License-Identifier: MIT

//! Relations between the operations' own answers. They need no oracle, so
//! unlike `engine_properties.rs` they run at nanosecond resolution, in the
//! years 1900 to 2200 and with many holidays and special dates.
//!
//! Each runs 256 cases; set `PROPTEST_CASES` for a deeper run.

mod support {
    #[allow(dead_code, reason = "relations compare no error names")]
    pub mod engine;
    pub mod proptest_config;
    pub mod spec;
}

use std::ops::Range;

use jiff::civil::{date, Date, Time};
use jiff::tz::{AmbiguousOffset, TimeZone};
use jiff::{SignedDuration, Timestamp, ToSpan};
use proptest::prelude::*;
use workclock::{Error, Roll, Schedule, Status};

use support::engine::build;
use support::proptest_config::property_config;
use support::spec::{HolidaySpec, RuleSpec, ScheduleSpec, SpecialDaySpec};

/// Besides the 2026 cases of `strategies.rs`: an offset with seconds until
/// 1937 (Amsterdam), a skipped date (Apia), DST that moves clocks back in
/// winter (Dublin), and DST paused for Ramadan (Casablanca).
const ZONES: [&str; 12] = [
    "UTC",
    "Asia/Kolkata",
    "America/New_York",
    "Europe/London",
    "America/Santiago",
    "Australia/Lord_Howe",
    "Pacific/Kiritimati",
    "Etc/GMT+12",
    "Europe/Amsterdam",
    "Pacific/Apia",
    "Europe/Dublin",
    "Africa/Casablanca",
];
const DAYS: [&str; 7] = ["mon", "tue", "wed", "thu", "fri", "sat", "sun"];
const FIRST: Date = date(1900, 1, 1);
const DAYS_TO_2200: i64 = 109_938;
const DAY_NANOS: i64 = 24 * 3600 * 1_000_000_000;
/// Instants stay this close to the anchor date, so that a range is shorter
/// than the cap on a period's length.
const REACH_DAYS: i64 = 180;
const TICK: SignedDuration = SignedDuration::from_nanos(1);

/// A random schedule and three instants in order, all around one date.
#[derive(Debug, Clone)]
struct Case {
    spec: ScheduleSpec,
    a: Timestamp,
    b: Timestamp,
    c: Timestamp,
}

fn zone() -> impl Strategy<Value = Option<String>> {
    prop::option::weighted(
        0.2,
        prop::sample::select(&ZONES[..]).prop_map(str::to_owned),
    )
}

/// Mostly quarter hours, so that rules touch, and otherwise any nanosecond.
fn time_of_day() -> impl Strategy<Value = String> {
    prop_oneof![
        3 => (0..96i64).prop_map(|quarter| quarter * DAY_NANOS / 96),
        1 => 0..DAY_NANOS,
    ]
    .prop_map(|nanos| (Time::midnight() + SignedDuration::from_nanos(nanos)).to_string())
}

fn rule() -> impl Strategy<Value = RuleSpec> {
    (
        time_of_day(),
        time_of_day(),
        prop::sample::subsequence(&DAYS[..], 1..=7),
        zone(),
    )
        .prop_map(|(start, end, days, zone)| RuleSpec {
            start,
            end,
            days: days.into_iter().map(str::to_owned).collect(),
            zone,
        })
}

fn plus(d: Date, days: i64) -> Date {
    d.checked_add(days.days()).expect("within jiff's range")
}

fn case() -> impl Strategy<Value = Case> {
    let near = -REACH_DAYS..=REACH_DAYS;
    let holidays = (prop::collection::vec(near.clone(), 1..=100), zone());
    let special = (
        time_of_day(),
        time_of_day(),
        prop::collection::vec(near, 1..=40),
        zone(),
    );
    (
        0..=DAYS_TO_2200,
        prop::sample::select(&ZONES[..]),
        prop::collection::vec(rule(), 1..=3),
        prop::collection::vec(rule(), 0..=2),
        prop::collection::vec(holidays, 0..=2),
        prop::collection::vec(special, 0..=2),
        prop::array::uniform3(-REACH_DAYS * DAY_NANOS..=REACH_DAYS * DAY_NANOS),
    )
        .prop_map(
            |(anchor, zone, workdays, breaks, holidays, specials, mut offsets)| {
                let anchor = plus(FIRST, anchor);
                let dates = |offsets: Vec<i64>| {
                    offsets
                        .into_iter()
                        .map(|days| plus(anchor, days).to_string())
                        .collect()
                };
                let spec = ScheduleSpec {
                    zone: zone.to_owned(),
                    workdays,
                    breaks,
                    holidays: holidays
                        .into_iter()
                        .map(|(days, zone)| HolidaySpec {
                            dates: dates(days),
                            ranges: Vec::new(),
                            zone,
                        })
                        .collect(),
                    specialdays: specials
                        .into_iter()
                        .map(|(start, end, days, zone)| SpecialDaySpec {
                            start,
                            end,
                            dates: dates(days),
                            zone,
                        })
                        .collect(),
                };
                let midnight = TimeZone::UTC
                    .to_timestamp(anchor.to_datetime(Time::midnight()))
                    .unwrap();
                offsets.sort_unstable();
                let [a, b, c] = offsets.map(|n| midnight + SignedDuration::from_nanos(n));
                Case { spec, a, b, c }
            },
        )
}

fn duration() -> impl Strategy<Value = SignedDuration> {
    const MAX: i64 = 2000 * 3600 * 1_000_000_000;
    (-MAX..=MAX).prop_map(SignedDuration::from_nanos)
}

/// The schedule, or `None` if it has no working time.
fn engine(spec: &ScheduleSpec) -> Option<Schedule> {
    found(build(spec))
}

/// The result, or `None` if the search hit the bound, or the end of the range
/// as it can when a shift lasts a moment a week.
fn found<T>(result: Result<T, Error>) -> Option<T> {
    match result {
        Ok(value) => Some(value),
        Err(Error::NoWorkingTime | Error::OutOfRange) => None,
        Err(e) => panic!("unexpected error {e:?}"),
    }
}

fn periods(schedule: &Schedule, a: Timestamp, b: Timestamp) -> Vec<Range<Timestamp>> {
    schedule.periods(a, b).collect()
}

/// The union of `pieces` as maximal periods in order.
fn union(mut pieces: Vec<Range<Timestamp>>) -> Vec<Range<Timestamp>> {
    pieces.sort_by_key(|p| p.start);
    let mut merged: Vec<Range<Timestamp>> = Vec::new();
    for piece in pieces {
        match merged.last_mut() {
            Some(last) if piece.start <= last.end => last.end = last.end.max(piece.end),
            _ => merged.push(piece),
        }
    }
    merged
}

fn utc_date(t: Timestamp) -> Date {
    TimeZone::UTC.to_datetime(t).date()
}

/// Every date that can have working time in `[a, b)`.
fn dates_around(a: Timestamp, b: Timestamp) -> impl Iterator<Item = Date> {
    let last = plus(utc_date(b), 3);
    std::iter::successors(Some(plus(utc_date(a), -3)), |d| d.tomorrow().ok())
        .take_while(move |d| *d <= last)
}

proptest! {
    #![proptest_config(property_config(256))]

    #[test]
    fn add_and_sub_are_exact(Case { spec, a: t, .. } in case(), d in duration()) {
        let Some(schedule) = engine(&spec) else { return Ok(()) };
        if let Some(x) = found(schedule.add(t, d)) {
            prop_assert_eq!(schedule.between(t, x), d);
            // The earliest such instant going forward, the latest going back.
            prop_assert!(d <= SignedDuration::ZERO || schedule.is_working(x - TICK));
            prop_assert!(d >= SignedDuration::ZERO || schedule.is_working(x));
        }
        prop_assert_eq!(schedule.sub(t, d), schedule.add(t, -d));
    }

    #[test]
    fn between_is_antisymmetric_and_additive(Case { spec, a, b, c } in case()) {
        let Some(schedule) = engine(&spec) else { return Ok(()) };
        prop_assert_eq!(schedule.between(b, a), -schedule.between(a, b));
        prop_assert_eq!(schedule.between(a, b) + schedule.between(b, c), schedule.between(a, c));
    }

    #[test]
    fn periods_sum_to_between_and_bound_working_time(Case { spec, a, c, .. } in case()) {
        let Some(schedule) = engine(&spec) else { return Ok(()) };
        let periods = periods(&schedule, a, c);
        let total: SignedDuration = periods.iter().map(|p| p.end.duration_since(p.start)).sum();
        prop_assert_eq!(total, schedule.between(a, c));
        for p in &periods {
            prop_assert!(a <= p.start && p.start < p.end && p.end <= c);
            prop_assert!(schedule.is_working(p.start) && schedule.is_working(p.end - TICK));
            prop_assert!(p.start == a || !schedule.is_working(p.start - TICK));
            prop_assert!(p.end == c || !schedule.is_working(p.end));
        }
    }

    #[test]
    fn periods_split_at_an_instant_join_up(Case { spec, a, b, c } in case()) {
        let Some(schedule) = engine(&spec) else { return Ok(()) };
        let mut halves = periods(&schedule, a, b);
        halves.extend(periods(&schedule, b, c));
        prop_assert_eq!(union(halves), periods(&schedule, a, c));
    }

    #[test]
    fn next_and_previous_period_agree_with_periods(Case { spec, a, c, .. } in case()) {
        let Some(schedule) = engine(&spec) else { return Ok(()) };
        let periods = periods(&schedule, a, c);
        let (next, previous) = (found(schedule.next_period(a)), found(schedule.previous_period(c)));
        let (Some(first), Some(last)) = (periods.first(), periods.last()) else {
            prop_assert!(next.is_none_or(|p| p.start >= c));
            prop_assert!(previous.is_none_or(|p| p.end <= a));
            return Ok(());
        };
        let (next, previous) = (next.unwrap(), previous.unwrap());
        prop_assert_eq!(next.start, first.start);
        prop_assert_eq!(next.end.min(c), first.end);
        prop_assert_eq!(previous.end, last.end);
        prop_assert_eq!(previous.start.max(a), last.start);
    }

    #[test]
    fn changes_are_the_edges_of_periods(Case { spec, a, b, c } in case()) {
        let Some(schedule) = engine(&spec) else { return Ok(()) };
        // Only periods that start after `a` and end before `c` are whole.
        let edges: Vec<_> = periods(&schedule, a, c)
            .into_iter()
            .flat_map(|p| [p.start, p.end])
            .filter(|&x| a < x && x < c)
            .collect();
        let next = edges.iter().copied().find(|&x| x > b);
        let previous = edges.iter().copied().rfind(|&x| x <= b);
        prop_assert_eq!(schedule.next_change(b).filter(|&x| x < c), next);
        prop_assert_eq!(schedule.previous_change(b).filter(|&x| x > a), previous);
        let status = if schedule.is_working(b) {
            Status::Open { closes_at: schedule.next_change(b) }
        } else {
            Status::Closed { opens_at: schedule.next_change(b) }
        };
        prop_assert_eq!(schedule.status(b), status);
    }

    /// Not a sum: working time of two dates' shifts is in both dates' hours.
    #[test]
    fn hours_on_every_date_cover_periods(Case { spec, a, c, .. } in case()) {
        let Some(schedule) = engine(&spec) else { return Ok(()) };
        let clipped = dates_around(a, c)
            .flat_map(|d| schedule.hours_on(d))
            .map(|p| p.start.max(a)..p.end.min(c))
            .filter(|p| p.start < p.end)
            .collect();
        prop_assert_eq!(union(clipped), periods(&schedule, a, c));
    }

    #[test]
    fn a_holiday_never_adds_working_time(
        Case { spec, a, b, c } in case(),
        zone in zone(),
    ) {
        let Some(schedule) = engine(&spec) else { return Ok(()) };
        let mut with_holiday = spec;
        with_holiday.holidays.push(HolidaySpec {
            dates: vec![utc_date(b).to_string()],
            ranges: Vec::new(),
            zone,
        });
        let with_holiday = build(&with_holiday).unwrap();
        prop_assert!(with_holiday.between(a, c) <= schedule.between(a, c));
    }

    #[test]
    fn rule_order_and_duplicates_do_not_matter(
        Case { spec, a, c, .. } in case(),
        d in duration(),
    ) {
        let Some(schedule) = engine(&spec) else { return Ok(()) };
        let mut shuffled = spec.clone();
        shuffled.workdays.reverse();
        shuffled.breaks.reverse();
        shuffled.holidays.reverse();
        shuffled.specialdays.reverse();
        shuffled.workdays.extend(spec.workdays);
        shuffled.breaks.extend(spec.breaks);
        shuffled.holidays.extend(spec.holidays);
        shuffled.specialdays.extend(spec.specialdays);
        let shuffled = build(&shuffled).unwrap();
        prop_assert_eq!(periods(&shuffled, a, c), periods(&schedule, a, c));
        prop_assert_eq!(shuffled.between(a, c), schedule.between(a, c));
        // Repeated holidays may raise the search bound.
        if let Some(x) = found(schedule.add(a, d)) {
            prop_assert_eq!(shuffled.add(a, d), Ok(x));
        }
    }

    #[test]
    fn splitting_a_workday_changes_nothing(
        Case { spec, a, c, .. } in case(),
        per_mille in 1i64..1000,
    ) {
        let Some(schedule) = engine(&spec) else { return Ok(()) };
        let whole = spec.workdays[0].clone();
        let (start, end) = (whole.start_time(), whole.end_time());
        // After midnight the second part would belong to the next date.
        let last = if end > start { end } else { Time::MAX };
        let length = i64::try_from(last.duration_since(start).as_nanos()).unwrap();
        let middle = start + SignedDuration::from_nanos(length * per_mille / 1000);
        if middle == start {
            return Ok(());
        }
        // A clock change that skips one of the times moves it past the others.
        let zone = TimeZone::get(whole.zone.as_ref().unwrap_or(&spec.zone)).unwrap();
        let skipped = |d: Date, time: Time| {
            let offset = zone.to_ambiguous_timestamp(d.to_datetime(time)).offset();
            matches!(offset, AmbiguousOffset::Gap { .. })
        };
        if dates_around(a, c).any(|d| [start, middle, end].iter().any(|&t| skipped(d, t))) {
            return Ok(());
        }
        let mut split = spec;
        split.workdays[0].end = middle.to_string();
        split.workdays.push(RuleSpec { start: middle.to_string(), ..whole });
        let split = build(&split).unwrap();
        prop_assert_eq!(periods(&split, a, c), periods(&schedule, a, c));
    }

    /// `m` is not 0, which rolls a date that is not a business day.
    #[test]
    fn business_days_add_up_in_one_direction(
        Case { spec, b, .. } in case(),
        m in 1i64..=150,
        n in 0i64..=150,
        back in any::<bool>(),
    ) {
        let Some(schedule) = engine(&spec) else { return Ok(()) };
        let (m, n) = if back { (-m, -n) } else { (m, n) };
        let add = |d, n| found(schedule.add_business_days(d, n, Roll::Following));
        let d = utc_date(b);
        let (Some(once), Some(x)) = (add(d, m + n), add(d, m)) else { return Ok(()) };
        prop_assert_eq!(add(x, n), Some(once));
    }

    #[test]
    fn a_fixed_offset_only_moves_the_answers(
        Case { mut spec, a, c, .. } in case(),
        // Etc/GMT+12 is twelve hours behind UTC.
        behind in -14i64..=12,
        d in duration(),
    ) {
        spec.zone = "UTC".into();
        let zones = spec.workdays.iter_mut().chain(&mut spec.breaks).map(|r| &mut r.zone)
            .chain(spec.holidays.iter_mut().map(|h| &mut h.zone))
            .chain(spec.specialdays.iter_mut().map(|s| &mut s.zone));
        zones.for_each(|zone| *zone = None);
        let Some(utc) = engine(&spec) else { return Ok(()) };
        spec.zone = format!("Etc/GMT{behind:+}");
        // The check for working time reads the rules in the same zone too.
        let moved = build(&spec).unwrap();
        let by = SignedDuration::from_hours(behind);
        let expected: Vec<_> =
            periods(&utc, a, c).into_iter().map(|p| p.start + by..p.end + by).collect();
        prop_assert_eq!(periods(&moved, a + by, c + by), expected);
        prop_assert_eq!(found(moved.add(a + by, d)), found(utc.add(a, d)).map(|x| x + by));
    }
}
