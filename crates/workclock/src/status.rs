// SPDX-FileCopyrightText: 2026 Karthik P
// SPDX-License-Identifier: MIT

use jiff::Timestamp;

/// Whether a schedule is open at an instant, and until when, returned by
/// [`Schedule::status`](crate::Schedule::status).
///
/// The instant is `None` if the status does not change within the search
/// bound or the range of [`Timestamp`].
///
/// Open and closed are the only states, so a `match` needs no wildcard arm.
///
/// # Examples
///
/// ```
/// use jiff::civil::time;
/// use jiff::Timestamp;
/// use workclock::{Schedule, Status, Weekdays, WorkDay};
///
/// let schedule = Schedule::builder()
///     .rule(WorkDay::new(time(9, 0, 0, 0), time(17, 0, 0, 0), Weekdays::MON_TO_FRI))
///     .build()?;
/// let now: Timestamp = "2026-01-05T10:00:00Z".parse()?;
/// let sign = match schedule.status(now) {
///     Status::Open { closes_at: Some(t) } => format!("Open until {t}"),
///     Status::Open { closes_at: None } => "Always open".to_owned(),
///     Status::Closed { opens_at: Some(t) } => format!("Closed until {t}"),
///     Status::Closed { opens_at: None } => "Closed".to_owned(),
/// };
/// assert_eq!(sign, "Open until 2026-01-05T17:00:00Z");
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Status {
    /// The instant is working time.
    Open {
        /// When working time ends.
        closes_at: Option<Timestamp>,
    },
    /// The instant is not working time.
    Closed {
        /// When working time starts.
        opens_at: Option<Timestamp>,
    },
}
