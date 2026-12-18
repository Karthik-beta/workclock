// SPDX-FileCopyrightText: 2026 Karthik P
// SPDX-License-Identifier: MIT

//! Checks recurring holidays against the shared fixture, a published table of
//! Easter dates and a brute-force model that looks at every day of a year.

mod support {
    pub mod proptest_config;
}

use std::collections::{BTreeMap, BTreeSet};
use std::fs;

use jiff::civil::{date, Date, Weekday};
use jiff::ToSpan;
use proptest::prelude::*;
use serde::Deserialize;
use workclock::{Error, HolidayRules, Holidays, Observed, RecurringHoliday, Weekdays};

use support::proptest_config::property_config;

const FIXTURES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../tests/fixtures/");

#[derive(Deserialize)]
struct Fixture {
    expansions: Vec<Expansion>,
}

#[derive(Deserialize)]
struct Expansion {
    id: String,
    #[serde(flatten)]
    rules: RulesSpec,
    years: (i16, i16),
    expect: Expect,
}

#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
enum Expect {
    Dates(Vec<String>),
    Error(String),
}

#[derive(Clone, Debug, Deserialize)]
struct RulesSpec {
    holidays: Vec<HolidaySpec>,
    #[serde(default)]
    observed: ObservedSpec,
    #[serde(default = "saturday_and_sunday")]
    weekend: Vec<DaySpec>,
}

#[derive(Clone, Copy, Debug, Default, Deserialize)]
#[serde(rename_all = "snake_case")]
enum ObservedSpec {
    #[default]
    None,
    Nearest,
    Next,
    Previous,
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "snake_case")]
enum DaySpec {
    Mon,
    Tue,
    Wed,
    Thu,
    Fri,
    Sat,
    Sun,
}

const DAYS: [DaySpec; 7] = [
    DaySpec::Mon,
    DaySpec::Tue,
    DaySpec::Wed,
    DaySpec::Thu,
    DaySpec::Fri,
    DaySpec::Sat,
    DaySpec::Sun,
];

#[derive(Clone, Debug, Deserialize)]
struct HolidaySpec {
    #[serde(flatten)]
    kind: Kind,
    first_year: Option<i16>,
    last_year: Option<i16>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum Kind {
    Fixed {
        month: i8,
        day: i8,
    },
    NthWeekday {
        month: i8,
        n: i8,
        weekday: DaySpec,
    },
    LastWeekday {
        month: i8,
        weekday: DaySpec,
    },
    WeekdayBefore {
        month: i8,
        day: i8,
        weekday: DaySpec,
    },
    WeekdayAfter {
        month: i8,
        day: i8,
        weekday: DaySpec,
    },
    Easter {
        offset: i16,
    },
    OrthodoxEaster {
        offset: i16,
    },
}

fn parse(dates: &[String]) -> Vec<Date> {
    dates.iter().map(|text| text.parse().unwrap()).collect()
}

fn saturday_and_sunday() -> Vec<DaySpec> {
    vec![DaySpec::Sat, DaySpec::Sun]
}

impl DaySpec {
    fn weekday(self) -> Weekday {
        Weekday::from_monday_zero_offset(self as i8).unwrap()
    }
}

impl HolidaySpec {
    fn build(&self) -> Result<RecurringHoliday, Error> {
        let mut holiday = match self.kind {
            Kind::Fixed { month, day } => RecurringHoliday::fixed(month, day),
            Kind::NthWeekday { month, n, weekday } => {
                RecurringHoliday::nth_weekday(month, n, weekday.weekday())
            }
            Kind::LastWeekday { month, weekday } => {
                RecurringHoliday::last_weekday(month, weekday.weekday())
            }
            Kind::WeekdayBefore {
                month,
                day,
                weekday,
            } => RecurringHoliday::weekday_before(month, day, weekday.weekday()),
            Kind::WeekdayAfter {
                month,
                day,
                weekday,
            } => RecurringHoliday::weekday_after(month, day, weekday.weekday()),
            Kind::Easter { offset } => RecurringHoliday::easter(offset),
            Kind::OrthodoxEaster { offset } => RecurringHoliday::orthodox_easter(offset),
        }?;
        if let Some(year) = self.first_year {
            holiday = holiday.first_year(year);
        }
        if let Some(year) = self.last_year {
            holiday = holiday.last_year(year);
        }
        Ok(holiday)
    }
}

impl RulesSpec {
    fn weekend(&self) -> Weekdays {
        self.weekend.iter().map(|day| day.weekday()).collect()
    }

    fn build(&self) -> Result<HolidayRules, Error> {
        let holidays = self
            .holidays
            .iter()
            .map(HolidaySpec::build)
            .collect::<Result<Vec<_>, _>>()?;
        HolidayRules::new(holidays)
            .observed(match self.observed {
                ObservedSpec::None => Observed::None,
                ObservedSpec::Nearest => Observed::Nearest,
                ObservedSpec::Next => Observed::Next,
                ObservedSpec::Previous => Observed::Previous,
            })
            .weekend(self.weekend())
    }
}

#[test]
fn expansions_match_every_design_example() {
    let text = fs::read_to_string(format!("{FIXTURES}design_examples.json")).unwrap();
    let fixture: Fixture = serde_json::from_str(&text).unwrap();
    for Expansion {
        id,
        rules,
        years: (first, last),
        expect,
    } in fixture.expansions
    {
        let actual = rules.build().map(|rules| rules.expand(first..=last));
        match expect {
            Expect::Dates(dates) => assert_eq!(actual, Ok(Holidays::new(parse(&dates))), "{id}"),
            Expect::Error(kind) => {
                assert_eq!(kind, "invalid_holiday_rule", "{id}");
                assert!(
                    matches!(actual, Err(Error::InvalidHolidayRule { .. })),
                    "{id}: {actual:?}"
                );
            }
        }
    }
}

struct EasterTable {
    western: Vec<Date>,
    orthodox: Vec<Date>,
}

fn easter_table() -> EasterTable {
    let text = fs::read_to_string(format!("{FIXTURES}easter.json")).unwrap();
    let table: BTreeMap<String, Vec<String>> = serde_json::from_str(&text).unwrap();
    let column = |name| parse(&table[name]);
    EasterTable {
        western: column("western"),
        orthodox: column("orthodox"),
    }
}

#[test]
fn easter_matches_the_table() {
    let table = easter_table();
    let expand = |holiday| HolidayRules::new([holiday]).expand(1700..=2200);
    assert_eq!(table.western.len(), 501);
    assert_eq!(table.orthodox.len(), 501);
    assert_eq!(
        expand(RecurringHoliday::easter(0).unwrap()),
        Holidays::new(table.western)
    );
    assert_eq!(
        expand(RecurringHoliday::orthodox_easter(0).unwrap()),
        Holidays::new(table.orthodox)
    );
}

/// The latest full moon stays put in the first years of the golden cycle that
/// have it, which no year of the table shows. From python-dateutil.
#[test]
fn easter_after_the_latest_full_moon() {
    let easter = HolidayRules::new([RecurringHoliday::easter(0).unwrap()]);
    let expected = [date(7515, 4, 25), date(7610, 4, 25)];
    assert!(easter.expand([7515, 7610]).dates().eq(expected));
}

#[test]
fn easter_is_a_sunday_in_every_year() {
    for easter in [
        RecurringHoliday::easter(0),
        RecurringHoliday::orthodox_easter(0),
    ] {
        let dates: Vec<Date> = HolidayRules::new([easter.unwrap()])
            .expand(-9999..=9999)
            .dates()
            .collect();
        assert_eq!(dates.len(), 19_999);
        assert!(dates.iter().all(|d| d.weekday() == Weekday::Sunday));
    }
}

#[test]
fn limits_are_inclusive() {
    for offset in [-100, 100] {
        assert!(RecurringHoliday::easter(offset).is_ok());
        assert!(RecurringHoliday::orthodox_easter(offset).is_ok());
    }
    for offset in [-101, 101, i16::MIN, i16::MAX] {
        assert!(RecurringHoliday::easter(offset).is_err());
        assert!(RecurringHoliday::orthodox_easter(offset).is_err());
    }
    for month in [0, 13, i8::MIN] {
        assert!(RecurringHoliday::fixed(month, 1).is_err());
        assert!(RecurringHoliday::nth_weekday(month, 1, Weekday::Monday).is_err());
        assert!(RecurringHoliday::last_weekday(month, Weekday::Monday).is_err());
        assert!(RecurringHoliday::weekday_after(month, 1, Weekday::Monday).is_err());
    }
    for n in [0, 6, -1] {
        assert!(RecurringHoliday::nth_weekday(1, n, Weekday::Monday).is_err());
    }
    assert!(RecurringHoliday::weekday_before(4, 31, Weekday::Monday).is_err());
}

#[test]
fn the_ends_of_the_calendar_have_holidays_and_nothing_beyond_them() {
    let rules = HolidayRules::new([
        RecurringHoliday::fixed(1, 1).unwrap(),
        RecurringHoliday::fixed(12, 31).unwrap(),
        RecurringHoliday::orthodox_easter(-100).unwrap(),
    ]);
    let last = rules.expand([9999, i16::MAX]);
    assert!(last.dates().any(|d| d == date(9999, 12, 31)));
    assert_eq!(last, rules.expand([9999]));
    assert_eq!(rules.expand([i16::MIN, i16::MAX]), Holidays::new([]));

    // 9999-12-31 is a Friday and -9999-01-01 a Monday, so with these weekends
    // neither has a free day on its far side.
    let ends = HolidayRules::new([
        RecurringHoliday::fixed(1, 1).unwrap(),
        RecurringHoliday::fixed(12, 31).unwrap(),
    ]);
    let weekend = |day: Weekday| [day].into_iter().collect();
    let next = ends.clone().observed(Observed::Next);
    let next = next.weekend(weekend(Weekday::Friday)).unwrap();
    assert_eq!(next.expand([9999]), Holidays::new([date(9999, 1, 2)]));
    let previous = ends.observed(Observed::Previous);
    let previous = previous.weekend(weekend(Weekday::Monday)).unwrap();
    assert_eq!(
        previous.expand([-9999]),
        Holidays::new([date(-9999, 12, 30)])
    );
}

/// Whether `d` is the holiday of rule year `year`, by looking at `d` alone.
fn falls_on(holiday: &HolidaySpec, year: i16, d: Date, easter: &EasterTable) -> bool {
    let in_years = holiday.first_year.is_none_or(|first| first <= year)
        && holiday.last_year.is_none_or(|last| year <= last);
    let days_from = |month, day| Date::new(year, month, day).map(|anchor| (d - anchor).get_days());
    let days_after = |sundays: &[Date]| {
        let sunday = sundays[usize::try_from(year - 1700).unwrap()];
        (d - sunday).get_days()
    };
    in_years
        && match holiday.kind {
            Kind::Fixed { month, day } => (d.year(), d.month(), d.day()) == (year, month, day),
            Kind::NthWeekday { month, n, weekday } => {
                (d.year(), d.month(), (d.day() - 1) / 7 + 1) == (year, month, n)
                    && d.weekday() == weekday.weekday()
            }
            Kind::LastWeekday { month, weekday } => {
                (d.year(), d.month()) == (year, month)
                    && d.day() + 7 > d.days_in_month()
                    && d.weekday() == weekday.weekday()
            }
            Kind::WeekdayBefore {
                month,
                day,
                weekday,
            } => {
                d.weekday() == weekday.weekday()
                    && days_from(month, day).is_ok_and(|days| (-7..=-1).contains(&days))
            }
            Kind::WeekdayAfter {
                month,
                day,
                weekday,
            } => {
                d.weekday() == weekday.weekday()
                    && days_from(month, day).is_ok_and(|days| (1..=7).contains(&days))
            }
            Kind::Easter { offset } => days_after(&easter.western) == i32::from(offset),
            Kind::OrthodoxEaster { offset } => days_after(&easter.orthodox) == i32::from(offset),
        }
}

fn model(rules: &RulesSpec, year: i16, easter: &EasterTable) -> BTreeSet<Date> {
    let near = date(year - 2, 1, 1)
        .series(1.day())
        .take_while(|d| d.year() <= year + 2);
    let dates: Vec<Date> = near
        .filter(|&d| {
            (year - 1..=year + 1).any(|y| rules.holidays.iter().any(|h| falls_on(h, y, d, easter)))
        })
        .collect();
    let on_weekend = |d: Date| rules.weekend().contains(d.weekday());
    let mut taken: BTreeSet<Date> = dates.iter().copied().filter(|&d| !on_weekend(d)).collect();
    for &d in dates.iter().filter(|&&d| on_weekend(d)) {
        let moves: Vec<i64> = match rules.observed {
            ObservedSpec::None => vec![0],
            ObservedSpec::Next => (1..400).collect(),
            ObservedSpec::Previous => (1..400).map(|n| -n).collect(),
            ObservedSpec::Nearest => (1..400).flat_map(|n| [n, -n]).collect(),
        };
        let observed = moves
            .into_iter()
            .map(|n| d + n.days())
            .find(|&to| to == d || !(on_weekend(to) || taken.contains(&to)));
        taken.extend(observed);
    }
    taken.retain(|d| d.year() == year);
    taken
}

fn day() -> impl Strategy<Value = DaySpec> {
    prop::sample::select(&DAYS[..])
}

fn month_day() -> impl Strategy<Value = (i8, i8)> {
    (0..366i64).prop_map(|n| {
        let d = date(2000, 1, 1) + n.days();
        (d.month(), d.day())
    })
}

fn kind() -> impl Strategy<Value = Kind> {
    prop_oneof![
        3 => month_day().prop_map(|(month, day)| Kind::Fixed { month, day }),
        // Around New Year, where holidays collide and change year.
        3 => prop::sample::select(vec![(12, 25), (12, 26), (12, 30), (12, 31), (1, 1), (1, 2)])
            .prop_map(|(month, day)| Kind::Fixed { month, day }),
        1 => (1..=12i8, 1..=5i8, day())
            .prop_map(|(month, n, weekday)| Kind::NthWeekday { month, n, weekday }),
        1 => (1..=12i8, day()).prop_map(|(month, weekday)| Kind::LastWeekday { month, weekday }),
        1 => (month_day(), day())
            .prop_map(|((month, day), weekday)| Kind::WeekdayBefore { month, day, weekday }),
        1 => (month_day(), day())
            .prop_map(|((month, day), weekday)| Kind::WeekdayAfter { month, day, weekday }),
        1 => (-100..=100i16).prop_map(|offset| Kind::Easter { offset }),
        1 => (-100..=100i16).prop_map(|offset| Kind::OrthodoxEaster { offset }),
    ]
}

prop_compose! {
    fn holiday()(
        kind in kind(),
        first_year in prop::option::weighted(0.2, 1990..2010i16),
        last_year in prop::option::weighted(0.2, 1990..2010i16),
    ) -> HolidaySpec {
        HolidaySpec { kind, first_year, last_year }
    }
}

prop_compose! {
    fn rules()(
        holidays in prop::collection::vec(holiday(), 1..12),
        observed in prop::sample::select(vec![
            ObservedSpec::None,
            ObservedSpec::Nearest,
            ObservedSpec::Next,
            ObservedSpec::Previous,
        ]),
        weekend in prop_oneof![
            Just(saturday_and_sunday()),
            prop::sample::subsequence(DAYS.to_vec(), 0..7),
        ],
    ) -> RulesSpec {
        RulesSpec { holidays, observed, weekend }
    }
}

proptest! {
    #![proptest_config(property_config(256))]

    #[test]
    fn expansion_matches_a_day_by_day_model(
        spec in rules(),
        year in prop_oneof![1995..2010i16, 1703..2197i16],
    ) {
        let expected = model(&spec, year, &easter_table());
        prop_assert_eq!(spec.build().unwrap().expand([year]), Holidays::new(expected));
    }

    #[test]
    fn a_range_is_its_years_one_by_one(spec in rules(), first in 1995..2010i16, len in 0..6i16) {
        let rules = spec.build().unwrap();
        let easter = easter_table();
        let each = (first..first + len).flat_map(|year| model(&spec, year, &easter));
        prop_assert_eq!(rules.expand(first..first + len), Holidays::new(each));
    }
}
