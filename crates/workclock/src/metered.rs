// SPDX-FileCopyrightText: 2026 Karthik P
// SPDX-License-Identifier: MIT

//! Searches that stop once they have done a fixed amount of work, for the C
//! ABI (docs/adr/0027). Not public API.
//!
//! The walks are the ones of `Search`. Only the source they read differs: once
//! the budget is spent it has no working time left, at a small constant cost
//! per read, so the walk ends. Its result then means nothing, and the caller
//! must check [`Budget::is_spent`] before using it.

#![allow(
    missing_docs,
    clippy::missing_errors_doc,
    clippy::must_use_candidate,
    reason = "not public API"
)]

use std::cell::Cell;
use std::ops::Range;

use jiff::civil::{Date, Time};
use jiff::{SignedDuration, Timestamp};

use crate::engine::Block;
use crate::search::{Periods, Search, Source};
use crate::{CombinedSchedule, Error, Roll, Schedule, Status};

/// The work that one call may still do, or `None` once it has asked for more.
/// The unit is one rule read on one local date.
#[derive(Debug)]
pub struct Budget(Cell<Option<u64>>);

impl Budget {
    pub fn new(work: u64) -> Self {
        Self(Cell::new(Some(work)))
    }

    pub fn is_spent(&self) -> bool {
        self.0.get().is_none()
    }

    /// Whether `work` fits into the budget. It is spent for good if not.
    pub(crate) fn charge(&self, work: u64) -> bool {
        self.0
            .set(self.0.get().and_then(|left| left.checked_sub(work)));
        !self.is_spent()
    }

    pub fn schedule<'a>(&'a self, schedule: &'a Schedule) -> Metered<'a> {
        Metered {
            source: Source::Schedule(schedule),
            budget: self,
        }
    }

    pub fn combined<'a>(&'a self, schedule: &'a CombinedSchedule) -> Metered<'a> {
        Metered {
            source: Source::Combined(schedule),
            budget: self,
        }
    }

    pub fn business_days(&self, schedule: &Schedule, a: Date, b: Date) -> i64 {
        schedule.business_days_within(a, b, Some(self))
    }

    pub fn add_business_days(
        &self,
        schedule: &Schedule,
        date: Date,
        n: i64,
        roll: Roll,
    ) -> Result<Date, Error> {
        schedule.add_business_days_within(date, n, roll, Some(self))
    }

    pub fn business_date_of(
        &self,
        schedule: &Schedule,
        t: Timestamp,
        cutoff: Option<Time>,
    ) -> Result<Date, Error> {
        schedule.business_date_of_within(t, cutoff, Some(self))
    }
}

/// A schedule read within a [`Budget`], with the operations on instants.
#[derive(Debug)]
pub struct Metered<'a> {
    source: Source<'a>,
    budget: &'a Budget,
}

impl Search for Metered<'_> {
    fn working_time(&self, lo: Timestamp, hi: Timestamp) -> Vec<Block> {
        // Shifts that reach the range can start up to two local dates before
        // it, and both of its ends can lie within a date.
        let dates = hi.duration_since(lo).as_hours().unsigned_abs() / 24 + 4;
        if self.budget.charge(self.source.work(dates)) {
            self.source.working_time(lo, hi)
        } else {
            Vec::new()
        }
    }

    fn repeats(&self, at: Timestamp) -> bool {
        self.budget.charge(self.source.work(1)) && self.source.repeats(at)
    }

    fn search_limit(&self) -> SignedDuration {
        self.source.search_limit()
    }

    fn irregular(&self) -> Range<Timestamp> {
        if self.budget.is_spent() {
            // Lets a walk skip the cycles that are left.
            return Timestamp::MIN..Timestamp::MIN;
        }
        self.source.irregular()
    }
}

impl Metered<'_> {
    pub fn between(&self, a: Timestamp, b: Timestamp) -> SignedDuration {
        Search::between(self, a, b)
    }

    pub fn add(&self, t: Timestamp, d: SignedDuration) -> Result<Timestamp, Error> {
        Search::add(self, t, d)
    }

    pub fn sub(&self, t: Timestamp, d: SignedDuration) -> Result<Timestamp, Error> {
        Search::sub(self, t, d)
    }

    pub fn next_period(&self, t: Timestamp) -> Result<Range<Timestamp>, Error> {
        Search::next_period(self, t)
    }

    pub fn previous_period(&self, t: Timestamp) -> Result<Range<Timestamp>, Error> {
        Search::previous_period(self, t)
    }

    pub fn is_working(&self, t: Timestamp) -> bool {
        Search::is_working(self, t)
    }

    pub fn status(&self, t: Timestamp) -> Status {
        Search::status(self, t)
    }

    pub fn next_change(&self, t: Timestamp) -> Option<Timestamp> {
        Search::next_change(self, t)
    }

    pub fn previous_change(&self, t: Timestamp) -> Option<Timestamp> {
        Search::previous_change(self, t)
    }

    /// The first `max` periods in `[a, b)`.
    pub fn periods(&self, a: Timestamp, b: Timestamp, max: usize) -> Vec<Range<Timestamp>> {
        let mut periods = Periods::new(self.source, a, b);
        std::iter::from_fn(|| periods.next_from(self))
            .take(max)
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use jiff::civil::{date, time};
    use jiff::{SignedDuration, Timestamp};

    use super::{Budget, Metered};
    use crate::search::{Search, CHUNK};
    use crate::{Break, Holidays, Roll, Schedule, SpecialDay, Weekdays, WorkDay};

    /// One shift rule, two breaks, one group of holidays and one special day:
    /// 3 units for each date read and 2 for the dates looked up.
    fn schedule() -> Schedule {
        let days = Weekdays::MON_TO_FRI;
        Schedule::builder()
            .rule(WorkDay::new(time(9, 0, 0, 0), time(17, 0, 0, 0), days))
            .rule(Break::new(time(10, 0, 0, 0), time(10, 15, 0, 0), days))
            .rule(Break::new(time(12, 0, 0, 0), time(13, 0, 0, 0), days))
            .rule(Holidays::new([date(2026, 3, 18)]))
            .rule(SpecialDay::new(
                time(8, 0, 0, 0),
                time(12, 0, 0, 0),
                [date(2026, 3, 21)],
            ))
            .build()
            .unwrap()
    }

    fn at(s: &str) -> Timestamp {
        s.parse().unwrap()
    }

    /// Checks that `call` finishes with exactly `work` and not with less.
    fn assert_work(name: &str, work: u64, call: &dyn Fn(&Budget)) {
        for (budget, spent) in [(work, false), (work - 1, true)] {
            let budget = Budget::new(budget);
            call(&budget);
            assert_eq!(budget.is_spent(), spent, "{name}");
        }
    }

    #[test]
    fn work_is_counted_by_rule_and_date() {
        let schedule = schedule();
        let both = schedule.union(&schedule);
        let monday = at("2026-01-05T00:00:00Z");
        let (first, week) = (date(2026, 1, 5), date(2026, 1, 12));

        // Eleven dates: 11 * 3 + 2.
        assert_work("a week", 35, &|budget| {
            let _ = budget.schedule(&schedule).between(monday, monday + CHUNK);
        });
        assert_work("a week, combined", 70, &|budget| {
            let _ = budget.combined(&both).between(monday, monday + CHUNK);
        });
        // The second week is compared with the first and reused: 3 + 2.
        assert_work("two weeks", 40, &|budget| {
            let _ = budget
                .schedule(&schedule)
                .between(monday, monday + CHUNK * 2);
        });
        // Four dates: 4 * 3 + 2.
        assert_work("an instant", 14, &|budget| {
            let _ = budget.schedule(&schedule).is_working(monday);
        });
        // On each date the two breaks are read on four more dates: 5 + 8.
        assert_work("seven dates", 7 * 13, &|budget| {
            let _ = budget.business_days(&schedule, first, week);
        });
        assert_work("fourteen dates", 7 * 13 + 5, &|budget| {
            let _ = budget.business_days(&schedule, first, date(2026, 1, 19));
        });
        assert_work("the next business day", 13, &|budget| {
            let _ = budget.add_business_days(&schedule, first, 1, Roll::Following);
        });
        assert_work("a business date", 13, &|budget| {
            let _ = budget.business_date_of(&schedule, monday, None);
        });
    }

    #[test]
    fn answers_within_the_budget_are_the_same() {
        let schedule = schedule();
        let both = schedule.union(&schedule);
        let budget = Budget::new(1_000_000);
        // The holiday and the special day fall between the two.
        let (a, b) = (at("2026-02-27T15:00:00Z"), at("2026-04-10T11:00:00Z"));
        let long = SignedDuration::from_hours(200);

        let check = |metered: &Metered, name: &str| {
            assert_eq!(metered.between(a, b), schedule.between(a, b), "{name}");
            assert_eq!(metered.add(a, long), schedule.add(a, long), "{name}");
            assert_eq!(metered.sub(b, long), schedule.sub(b, long), "{name}");
            assert_eq!(
                metered.periods(a, b, 1_000),
                schedule.periods(a, b).collect::<Vec<_>>(),
                "{name}"
            );
            assert_eq!(metered.periods(a, b, 3).len(), 3, "{name}");
            for t in [a, b, at("2026-03-01T00:00:00Z")] {
                assert_eq!(metered.next_period(t), schedule.next_period(t), "{name}");
                assert_eq!(
                    metered.previous_period(t),
                    schedule.previous_period(t),
                    "{name}"
                );
                assert_eq!(metered.is_working(t), schedule.is_working(t), "{name}");
                assert_eq!(metered.status(t), schedule.status(t), "{name}");
                assert_eq!(metered.next_change(t), schedule.next_change(t), "{name}");
                assert_eq!(
                    metered.previous_change(t),
                    schedule.previous_change(t),
                    "{name}"
                );
            }
            assert_eq!(metered.irregular(), schedule.irregular(), "{name}");
        };
        check(&budget.schedule(&schedule), "schedule");
        check(&budget.combined(&both), "combined");

        let (first, last) = (date(2026, 3, 1), date(2026, 5, 1));
        assert_eq!(
            budget.business_days(&schedule, first, last),
            schedule.business_days(first, last)
        );
        assert_eq!(
            budget.business_days(&schedule, last, first),
            schedule.business_days(last, first)
        );
        for (n, roll) in [
            (40, Roll::Following),
            (-40, Roll::Following),
            (0, Roll::ModifiedPreceding),
        ] {
            assert_eq!(
                budget.add_business_days(&schedule, first, n, roll),
                schedule.add_business_days(first, n, roll)
            );
        }
        let cutoff = Some(time(15, 0, 0, 0));
        assert_eq!(
            budget.business_date_of(&schedule, a, cutoff),
            schedule.business_date_of(a, cutoff)
        );
        assert!(!budget.is_spent());
    }

    #[test]
    fn a_spent_budget_stays_spent_and_reads_nothing() {
        let schedule = schedule();
        let budget = Budget::new(10);
        assert!(budget.charge(10));
        assert!(!budget.charge(1));
        assert!(!budget.charge(0));

        let metered = budget.schedule(&schedule);
        let monday = at("2026-01-05T00:00:00Z");
        assert_eq!(metered.working_time(monday, monday + CHUNK), Vec::new());
        assert!(!metered.repeats(monday));
        assert_eq!(metered.irregular(), Timestamp::MIN..Timestamp::MIN);
        // Both ends of the range, so that a wrong skip would overflow.
        let (min, max) = (Timestamp::MIN, Timestamp::MAX);
        assert_eq!(metered.between(min, max), SignedDuration::ZERO);
        for d in [SignedDuration::from_hours(1), SignedDuration::MAX] {
            assert!(metered.add(min, d).is_err());
            assert!(metered.sub(max, d).is_err());
        }
    }
}
