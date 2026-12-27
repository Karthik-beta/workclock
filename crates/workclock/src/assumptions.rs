// SPDX-FileCopyrightText: 2026 Karthik P
// SPDX-License-Identifier: MIT

//! Property tests for what the proofs assume (ADR 0025, "What is assumed").

use jiff::civil::{date, time, Date, Time};
use jiff::tz::TimeZone;
use jiff::{SignedDuration, Timestamp, ToSpan};
use proptest::prelude::*;
use proptest::sample::Index;
use proptest::test_runner::Config;

use crate::engine::{resolve, Block};
use crate::kernel::Chunks;
use crate::search::{Search, CHUNK};
use crate::{Break, CombinedSchedule, Holidays, Schedule, SpecialDay, Weekdays, WorkDay};

/// Zones with unusual changes: skipped days, changes at midnight or by half an
/// hour, the last listed change, and the furthest offsets.
const ZONES: [&str; 10] = [
    "UTC",
    "America/New_York",
    "America/Santiago",
    "Australia/Lord_Howe",
    "Pacific/Apia",
    "Africa/Casablanca",
    "Europe/Dublin",
    "Asia/Manila",
    "Pacific/Kiritimati",
    "Etc/GMT+12",
];
/// Years whose dates move the edges of `irregular`, or sit at the ends.
const YEARS: [i16; 8] = [-9999, 1, 1500, 1844, 2026, 2087, 2700, 9999];
const DAY: i64 = 24 * 60 * 60;

/// As `tests/support/proptest_config.rs`, which the published crate lacks.
fn config(default_cases: u32) -> Config {
    if std::env::var_os("PROPTEST_CASES").is_some() {
        Config::default()
    } else if std::env::var("WORKCLOCK_DEEP_PROPERTIES").as_deref() == Ok("1") {
        Config::with_cases(default_cases * 10)
    } else {
        Config::with_cases(default_cases)
    }
}

fn zone() -> impl Strategy<Value = String> {
    prop_oneof![
        3 => prop::sample::select(&ZONES[..]).prop_map(str::to_owned),
        1 => any::<Index>().prop_map(|i| {
            let names: Vec<_> = jiff::tz::db().available().collect();
            i.get(&names).as_str().to_owned()
        }),
    ]
}

fn time_of_day() -> impl Strategy<Value = Time> {
    (0i8..24, 0i8..4).prop_map(|(h, q)| time(h, q * 15, 0, 0))
}

fn listed_date() -> impl Strategy<Value = Date> {
    let day = prop_oneof![1i16..=365, 1i16..=3, 363i16..=365];
    (prop::sample::select(&YEARS[..]), day).prop_map(|(year, day)| {
        date(year, 1, 1)
            .with()
            .day_of_year(day)
            .build()
            .expect("every year has 365 days")
    })
}

#[derive(Debug, Clone)]
struct Hours {
    start: Time,
    end: Time,
    days: u8,
    zone: Option<String>,
}

/// Start and end drawn apart give day, overnight and 24-hour shifts. Some
/// shifts run nearly round the clock every day, so that one reaches from the
/// day before the first date into the range.
fn hours() -> impl Strategy<Value = Hours> {
    let times = prop_oneof![
        3 => (time_of_day(), time_of_day(), 1u8..128),
        1 => time_of_day()
            .prop_map(|start| (start, start.wrapping_sub(30.minutes()), 127)),
    ];
    let zone = prop::option::weighted(0.2, zone());
    (times, zone).prop_map(|((start, end, days), zone)| Hours {
        start,
        end,
        days,
        zone,
    })
}

fn weekdays(bits: u8) -> Weekdays {
    use jiff::civil::Weekday;
    (0i8..7)
        .filter(|i| bits & (1 << i) != 0)
        .map(|i| Weekday::from_monday_zero_offset(i).expect("0 to 6"))
        .collect()
}

/// A schedule, its default zone and the dates its holidays and special days
/// list.
#[derive(Debug)]
struct Case {
    schedule: Schedule,
    zone: TimeZone,
    dates: Vec<Date>,
}

fn case() -> impl Strategy<Value = Case> {
    let special = (
        time_of_day(),
        time_of_day(),
        prop::collection::vec(listed_date(), 1..=3),
        prop::option::weighted(0.2, zone()),
    );
    (
        zone(),
        prop::collection::vec(hours(), 1..=2),
        prop::collection::vec(hours(), 0..=2),
        prop::collection::vec(listed_date(), 0..=3),
        prop::option::of(special),
    )
        .prop_filter_map(
            "no working time",
            |(zone, work, breaks, holidays, special)| {
                let mut dates = holidays.clone();
                let mut builder = Schedule::builder().time_zone(&zone);
                for h in work {
                    let rule = WorkDay::new(h.start, h.end, weekdays(h.days));
                    builder = builder.rule(match h.zone {
                        Some(zone) => rule.time_zone(zone),
                        None => rule,
                    });
                }
                for h in breaks {
                    let rule = Break::new(h.start, h.end, weekdays(h.days));
                    builder = builder.rule(match h.zone {
                        Some(zone) => rule.time_zone(zone),
                        None => rule,
                    });
                }
                if !holidays.is_empty() {
                    builder = builder.rule(Holidays::new(holidays));
                }
                if let Some((start, end, listed, zone)) = special {
                    dates.extend(&listed);
                    let rule = SpecialDay::new(start, end, listed);
                    builder = builder.rule(match zone {
                        Some(zone) => rule.time_zone(zone),
                        None => rule,
                    });
                }
                Some(Case {
                    schedule: builder.build().ok()?,
                    zone: TimeZone::get(&zone).expect("the builder found it"),
                    dates,
                })
            },
        )
}

/// Where to look, relative to what a schedule makes special.
#[derive(Debug, Clone)]
struct Probe {
    kind: u8,
    pick: Index,
    anywhere: i64,
    offset: i64,
    nanos: i32,
}

fn probe() -> impl Strategy<Value = Probe> {
    let range = Timestamp::MIN.as_second()..=Timestamp::MAX.as_second();
    // Quarter hours, so that instants often meet the edges of blocks.
    let near = (-20 * 96i64..=20 * 96).prop_map(|q| q * 15 * 60);
    (
        0u8..6,
        any::<Index>(),
        range,
        prop_oneof![near, -20 * DAY..=20 * DAY, Just(0)],
        prop_oneof![3 => Just(0), 1 => -1i32..=1, 1 => -999_999_999i32..=999_999_999],
    )
        .prop_map(|(kind, pick, anywhere, offset, nanos)| Probe {
            kind,
            pick,
            anywhere,
            offset,
            nanos,
        })
}

fn shifted(t: Timestamp, d: SignedDuration) -> Timestamp {
    t.checked_add(d).unwrap_or(if d.is_negative() {
        Timestamp::MIN
    } else {
        Timestamp::MAX
    })
}

impl Probe {
    fn instant(&self, case: &Case) -> Timestamp {
        let irregular = case.schedule.irregular();
        let anywhere = Timestamp::from_second(self.anywhere).expect("in range");
        let anchor = match self.kind {
            0 => Timestamp::MIN,
            1 => Timestamp::MAX,
            2 => *self.pick.get(&[irregular.start, irregular.end]),
            3 if !case.dates.is_empty() => resolve(
                *self.pick.get(&case.dates),
                Time::midnight(),
                &TimeZone::UTC,
            ),
            4 => {
                // A change of offset, in the listed years or a cycle later.
                let from = Timestamp::from_second(self.anywhere.rem_euclid(20_000_000_000))
                    .expect("in range")
                    - SignedDuration::from_hours(200 * 365 * 24);
                let next = case.zone.following(from).next();
                next.map_or(from, |change| change.timestamp())
            }
            _ => anywhere,
        };
        shifted(anchor, SignedDuration::new(self.offset, self.nanos))
    }
}

fn length() -> impl Strategy<Value = SignedDuration> {
    prop_oneof![
        Just(CHUNK),
        (0..=8 * DAY).prop_map(SignedDuration::from_secs),
        (0i64..=2).prop_map(SignedDuration::from_nanos),
    ]
}

/// `[lo, hi)` moved by `by`, which must stay in range.
fn moved(blocks: &[Block], by: SignedDuration) -> Vec<Block> {
    blocks
        .iter()
        .map(|b| Block {
            start: b.start + by,
            end: b.end + by,
        })
        .collect()
}

impl Case {
    fn combined(&self, other: &Self, operator: u8) -> CombinedSchedule {
        match operator {
            0 => self.schedule.intersect(&other.schedule),
            1 => self.schedule.union(&other.schedule),
            _ => self.schedule.minus(&other.schedule),
        }
    }
}

// The checks go through `Chunks`, which is what the proofs speak of.
fn check_window(source: &impl Search, lo: Timestamp, hi: Timestamp) -> Result<(), TestCaseError> {
    let blocks = source.blocks(lo, hi);
    prop_assert!(blocks.iter().all(|b| b.start < b.end), "{:?}", blocks);
    prop_assert!(
        blocks.windows(2).all(|pair| pair[0].end < pair[1].start),
        "{:?}",
        blocks
    );
    let margin = SignedDuration::from_hours(9 * 24);
    let wide = source.blocks(shifted(lo, -margin), shifted(hi, margin));
    let inside: Vec<Block> = wide
        .iter()
        .filter_map(|b| Block::clipped(b.start, b.end, lo, hi))
        .collect();
    prop_assert_eq!(blocks, inside, "[{}, {})", lo, hi);
    Ok(())
}

fn check_weeks(source: &impl Search, at: Timestamp) -> Result<(), TestCaseError> {
    // `repeats` is false where either week leaves the range.
    if Chunks::repeats(source, at) {
        let before = source.blocks(at - CHUNK, at);
        let after = source.blocks(at, at + CHUNK);
        prop_assert_eq!(moved(&before, CHUNK), after, "at {}", at);
    }
    Ok(())
}

/// Compares `[lo, lo + len)` with the same time `by` later, or the other way
/// round when `cycles` is negative, inside a span reported as cyclic.
fn check_cycles<S: Search>(
    source: &S,
    near: Timestamp,
    len: SignedDuration,
    cycles: i32,
    backward: bool,
) -> Result<(), TestCaseError> {
    let by = <S as Chunks>::cycle() * cycles.abs();
    let lo = if cycles < 0 {
        near.checked_sub(by)
    } else {
        Ok(near)
    };
    let Ok(lo) = lo else { return Ok(()) };
    let Ok(end) = lo.checked_add(by + len) else {
        return Ok(());
    };
    let span = if backward {
        Chunks::cyclic_before(source, end)
    } else {
        Chunks::cyclic_after(source, lo)
    };
    prop_assert!(!span.is_negative());
    if cycles != 0 && span >= by + len {
        let early = source.blocks(lo, lo + len);
        let late = source.blocks(lo + by, end);
        prop_assert_eq!(
            moved(&early, by),
            late,
            "[{}, +{:?}) and {:?} later",
            lo,
            len,
            by
        );
    }
    Ok(())
}

proptest! {
    #![proptest_config(config(2048))]

    /// A chunk's working time is sorted, merged and the part of one fixed set
    /// inside the chunk, so no block is lost or added at its edges.
    #[test]
    fn a_chunk_is_a_window_onto_a_wider_one(
        (case, other, operator) in (case(), case(), 0u8..3),
        at in probe(),
        len in length(),
    ) {
        let lo = at.instant(&case);
        let hi = shifted(lo, len);
        check_window(&case.schedule, lo, hi)?;
        check_window(&case.combined(&other, operator), lo, hi)?;
    }

    #[test]
    fn a_true_repeats_means_equal_weeks(
        (case, other, operator) in (case(), case(), 0u8..3),
        at in probe(),
    ) {
        let at = at.instant(&case);
        check_weeks(&case.schedule, at)?;
        check_weeks(&case.combined(&other, operator), at)?;
    }

    /// A walk does not check the gap that leads into a week it reuses.
    #[test]
    fn a_search_crosses_at_least_a_week(
        (case, other, operator) in (case(), case(), 0u8..3),
    ) {
        prop_assert!(case.schedule.search_limit() >= CHUNK);
        prop_assert!(case.combined(&other, operator).search_limit() >= CHUNK);
    }

    /// What `between`, `forward` and `backward` skip by: chunks a whole number
    /// of cycles apart, inside a span they report as cyclic. One chunk is at
    /// the probe, so it lands on listed dates and on the edges of `irregular`.
    #[test]
    fn working_time_repeats_every_cycle_where_it_is_skipped(
        (case, other, operator) in (case(), case(), 0u8..3),
        at in probe(),
        len in length(),
        cycles in prop_oneof![-2i32..=2, -25i32..=25],
        backward in any::<bool>(),
    ) {
        let near = at.instant(&case);
        check_cycles(&case.schedule, near, len, cycles, backward)?;
        check_cycles(&case.combined(&other, operator), near, len, cycles, backward)?;
    }

    #[test]
    fn chunks_move_on_inside_the_range(
        case in case(),
        at in probe(),
        len in length(),
    ) {
        let lo = at.instant(&case);
        let end = shifted(lo, len);
        if lo < end {
            let hi = case.schedule.chunk_end(lo, end);
            prop_assert!(lo < hi && hi <= end, "[{}, {}) ends at {}", lo, end, hi);
            let week = Chunks::is_week(&case.schedule, lo, hi);
            prop_assert_eq!(week, hi.duration_since(lo) == CHUNK);
            let start = case.schedule.chunk_start(end, lo);
            prop_assert!(lo <= start && start < end, "[{}, {}) starts at {}", lo, end, start);
        }
    }
}

/// Random schedules seldom meet the one shift that starts before the range.
#[test]
fn cycles_start_after_the_shift_missing_from_the_first_day() {
    let daily = |zone: &str, start: Time, end: Time| {
        Schedule::builder()
            .time_zone(zone)
            .rule(WorkDay::new(start, end, Weekdays::ALL))
            .build()
            .unwrap()
    };
    let overnight = daily("America/New_York", time(22, 0, 0, 0), time(21, 30, 0, 0));
    let gaps = daily("UTC", Time::midnight(), Time::midnight()).minus(&overnight);
    for lo in [Timestamp::MIN, Timestamp::MIN + CHUNK] {
        check_cycles(&overnight, lo, CHUNK, 1, false).unwrap();
        check_cycles(&gaps, lo, CHUNK, 1, false).unwrap();
    }
}

fn nanos(t: Timestamp) -> i128 {
    t.as_nanosecond()
}

/// Instants anywhere, and within two seconds of the ends and of zero.
fn instant() -> impl Strategy<Value = Timestamp> {
    let (min, max) = (nanos(Timestamp::MIN), nanos(Timestamp::MAX));
    let two = 2_000_000_000i128;
    prop_oneof![min..=max, min..=min + two, max - two..=max, -two..=two]
        .prop_map(|n| Timestamp::from_nanosecond(n).expect("in range"))
}

/// Durations of any size, of up to the range of instants, and tiny ones.
fn duration() -> impl Strategy<Value = SignedDuration> {
    let span = nanos(Timestamp::MAX) - nanos(Timestamp::MIN);
    let (min, max) = (
        SignedDuration::MIN.as_nanos(),
        SignedDuration::MAX.as_nanos(),
    );
    prop_oneof![
        min..=max,
        -span - 2..=span + 2,
        -2_000_000_000..=2_000_000_000i128,
        Just(min),
        Just(max),
    ]
    .prop_map(SignedDuration::from_nanos_i128)
}

proptest! {
    #![proptest_config(config(4096))]

    #[test]
    fn instant_arithmetic_matches_integers(a in instant(), b in instant(), d in duration()) {
        prop_assert_eq!(a.duration_since(b).as_nanos(), nanos(a) - nanos(b));
        let range = nanos(Timestamp::MIN)..=nanos(Timestamp::MAX);
        let sum = nanos(a) + d.as_nanos();
        let expected = range.contains(&sum).then_some(sum);
        prop_assert_eq!(a.checked_add(d).ok().map(nanos), expected);
        if expected.is_some() {
            let mut t = a;
            t += d;
            prop_assert_eq!([nanos(a + d), nanos(t)], [sum, sum]);
        }
        let difference = nanos(a) - d.as_nanos();
        let expected = range.contains(&difference).then_some(difference);
        prop_assert_eq!(a.checked_sub(d).ok().map(nanos), expected);
        if expected.is_some() {
            let mut t = a;
            t -= d;
            prop_assert_eq!([nanos(a - d), nanos(t)], [difference, difference]);
        }
    }

    #[test]
    fn duration_arithmetic_matches_integers(a in duration(), b in duration(), n in any::<i32>()) {
        let range = SignedDuration::MIN.as_nanos()..=SignedDuration::MAX.as_nanos();
        let fits = |x: Option<i128>| x.filter(|x| range.contains(x));
        let (x, y) = (a.as_nanos(), b.as_nanos());
        let as_nanos = |d: Option<SignedDuration>| d.map(|d| d.as_nanos());
        prop_assert_eq!(as_nanos(a.checked_add(b)), fits(x.checked_add(y)));
        prop_assert_eq!(as_nanos(a.checked_sub(b)), fits(x.checked_sub(y)));
        prop_assert_eq!(as_nanos(a.checked_mul(n)), fits(x.checked_mul(n.into())));
        prop_assert_eq!(as_nanos(a.checked_neg()), fits(x.checked_neg()));
        prop_assert_eq!(a.cmp(&b), x.cmp(&y));
        prop_assert_eq!(
            [a.is_zero(), a.is_negative(), a.is_positive()],
            [x == 0, x < 0, x > 0]
        );
    }
}
