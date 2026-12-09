// SPDX-FileCopyrightText: 2026 Karthik P
// SPDX-License-Identifier: MIT

/// How [`Schedule::add_business_days`](crate::Schedule::add_business_days)
/// adjusts a date that is not a business day when it moves by zero days.
///
/// The names are the ISDA business day conventions, as in `NumPy` and
/// `QuantLib`. A roll applies only when the number of business days is zero.
///
/// # Examples
///
/// ```
/// use jiff::civil::{date, time};
/// use workclock::{Roll, Schedule, Weekdays, WorkDay};
///
/// let schedule = Schedule::builder()
///     .rule(WorkDay::new(time(9, 0, 0, 0), time(17, 0, 0, 0), Weekdays::MON_TO_FRI))
///     .build()?;
/// let saturday = date(2026, 1, 31);
/// let roll = |roll| schedule.add_business_days(saturday, 0, roll);
/// assert_eq!(roll(Roll::Following)?, date(2026, 2, 2));
/// assert_eq!(roll(Roll::ModifiedFollowing)?, date(2026, 1, 30));
/// # Ok::<(), workclock::Error>(())
/// ```
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Roll {
    /// The date if it is a business day, otherwise the next business day.
    #[default]
    Following,
    /// The date if it is a business day, otherwise the previous business day.
    Preceding,
    /// As [`Following`](Self::Following), unless that lands in another month;
    /// then as [`Preceding`](Self::Preceding).
    ModifiedFollowing,
    /// As [`Preceding`](Self::Preceding), unless that lands in another month;
    /// then as [`Following`](Self::Following).
    ModifiedPreceding,
}
