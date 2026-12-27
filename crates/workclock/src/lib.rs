// SPDX-FileCopyrightText: 2026 Karthik P
// SPDX-License-Identifier: MIT

//! Business-time arithmetic: how much working time lies between two instants,
//! which instant is reached after adding or subtracting working time, whether
//! an instant is working time, which periods of working time lie in a range,
//! and which dates are business days.
//!
//! Working time is defined by composable rules (working days and hours,
//! breaks, holidays and special days) evaluated in IANA time zones, including
//! overnight shifts. The exact semantics, with an example for every edge
//! case, are in [DESIGN.md](https://github.com/Karthik-beta/workclock/blob/main/DESIGN.md).
//!
//! # Examples
//!
//! ```
//! use jiff::civil::{date, time};
//! use jiff::{SignedDuration, ZonedDateTime};
//! use workclock::{Break, Holidays, Schedule, Weekdays, WorkDay};
//!
//! let schedule = Schedule::builder()
//!     .time_zone("Europe/London")
//!     .rule(WorkDay::new(time(9, 0, 0, 0), time(17, 0, 0, 0), Weekdays::MON_TO_FRI))
//!     .rule(Break::new(time(12, 0, 0, 0), time(13, 0, 0, 0), Weekdays::MON_TO_FRI))
//!     .rule(Holidays::new([date(2026, 12, 25), date(2026, 12, 28)]))
//!     .build()?;
//!
//! // A ticket opened late on Christmas Eve with an 8-hour SLA.
//! let opened: ZonedDateTime = "2026-12-24T16:30[Europe/London]".parse()?;
//! let due = schedule.add(&opened, SignedDuration::from_hours(8))?;
//! assert_eq!(due.to_string(), "2026-12-30T09:30:00Z");
//! assert_eq!(schedule.between(&opened, due), SignedDuration::from_hours(8));
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! Schedules can be combined: [`Schedule::intersect`], [`Schedule::union`] and
//! [`Schedule::minus`] give a [`CombinedSchedule`].
//!
//! Every fallible operation returns [`Error`], and no operation panics or
//! loops forever: searches give up after crossing 366 days, plus seven days
//! per holiday date and per special date, without finding working time.

#![forbid(unsafe_code)]
#![deny(missing_docs)]

#[cfg(test)]
mod assumptions;
mod combined;
mod engine;
mod error;
mod holiday;
mod kernel;
mod metered;
#[cfg(kani)]
mod proofs;
mod recurring;
mod roll;
mod rule;
mod schedule;
mod search;
mod special;
mod status;
mod weekdays;
mod workday;

pub use combined::CombinedSchedule;
pub use error::Error;
pub use holiday::Holidays;
pub use recurring::{HolidayRules, Observed, RecurringHoliday};
pub use roll::Roll;
pub use rule::Rule;
pub use schedule::{Schedule, ScheduleBuilder};
pub use search::Periods;
pub use special::SpecialDay;
pub use status::Status;
pub use weekdays::Weekdays;
pub use workday::{Break, WorkDay};

/// Not public API: only the C ABI crate in this repository uses it, and any
/// release may change or remove it.
#[doc(hidden)]
pub mod __private {
    pub use crate::metered::{Budget, Metered};
}

#[cfg(test)]
const _: () = {
    use std::panic::{RefUnwindSafe, UnwindSafe};

    const fn assert_auto_traits<T: Send + Sync + Unpin + UnwindSafe + RefUnwindSafe>() {}
    const fn assert_std_error<T: std::error::Error + 'static>() {}

    assert_auto_traits::<Break>();
    assert_auto_traits::<CombinedSchedule>();
    assert_auto_traits::<Error>();
    assert_auto_traits::<HolidayRules>();
    assert_auto_traits::<Holidays>();
    assert_auto_traits::<Observed>();
    assert_auto_traits::<Periods<'static>>();
    assert_auto_traits::<RecurringHoliday>();
    assert_auto_traits::<Roll>();
    assert_auto_traits::<Rule>();
    assert_auto_traits::<Schedule>();
    assert_auto_traits::<ScheduleBuilder>();
    assert_auto_traits::<SpecialDay>();
    assert_auto_traits::<Status>();
    assert_auto_traits::<Weekdays>();
    assert_auto_traits::<WorkDay>();

    assert_std_error::<Error>();
};

#[doc = include_str!("../README.md")]
#[cfg(doctest)]
pub struct ReadmeDoctests;
