// SPDX-FileCopyrightText: 2026 Karthik P
// SPDX-License-Identifier: MIT

//! Parses [schedule format v1](https://github.com/Karthik-beta/workclock/blob/main/spec/schedule-v1.md)
//! and implements the [C ABI v1](https://github.com/Karthik-beta/workclock/blob/main/spec/contract-v1.md).

#![deny(unsafe_code, unsafe_op_in_unsafe_fn)]
#![deny(missing_docs)]

use std::fmt;

use workclock::{CombinedSchedule, Schedule};

#[allow(unsafe_code)]
mod abi;
mod document;
mod request;

pub use abi::{
    workclock_abi_version, workclock_buffer_free, workclock_call, workclock_schedule_free,
    workclock_schedule_new, WorkclockSchedule,
};
#[doc(hidden)]
pub use request::execute_request;

/// The maximum length of a schedule document in bytes.
pub const MAX_DOCUMENT_BYTES: usize = 65_536;

/// The schedule built from a versioned document.
#[derive(Debug)]
pub enum ParsedSchedule {
    /// A schedule built from rules, with time-based and day-based operations.
    Schedule(Schedule),
    /// A combination of schedules, with time-based operations.
    Combined(CombinedSchedule),
}

impl From<ParsedSchedule> for CombinedSchedule {
    fn from(schedule: ParsedSchedule) -> Self {
        match schedule {
            ParsedSchedule::Schedule(schedule) => schedule.into(),
            ParsedSchedule::Combined(schedule) => schedule,
        }
    }
}

/// An error from decoding, validating or building a schedule document.
#[derive(Debug)]
#[non_exhaustive]
pub enum ParseError {
    /// The JSON syntax or document structure is invalid.
    Json(serde_json::Error),
    /// The document requests an unsupported specification version.
    UnsupportedVersion(i64),
    /// A fixed limit was exceeded. The message identifies the limit.
    Limit(&'static str),
    /// A field has an invalid value. The message identifies the field or value.
    Invalid(&'static str),
    /// The engine rejected the schedule or a recurring holiday rule.
    Schedule(workclock::Error),
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Json(error) => write!(f, "invalid schedule JSON: {error}"),
            Self::UnsupportedVersion(version) => {
                write!(f, "unsupported schedule spec version {version}; expected 1")
            }
            Self::Limit(message) | Self::Invalid(message) => f.write_str(message),
            Self::Schedule(error) => write!(f, "{error}"),
        }
    }
}

impl std::error::Error for ParseError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Json(error) => Some(error),
            Self::Schedule(error) => Some(error),
            _ => None,
        }
    }
}

impl From<workclock::Error> for ParseError {
    fn from(error: workclock::Error) -> Self {
        Self::Schedule(error)
    }
}

/// Parses and builds a schedule from a UTF-8 JSON document.
///
/// # Errors
///
/// Returns a parse error for malformed documents, unsupported versions,
/// exceeded limits and schedules rejected by the engine.
pub fn parse_schedule(bytes: &[u8]) -> Result<ParsedSchedule, ParseError> {
    if bytes.len() > MAX_DOCUMENT_BYTES {
        return Err(ParseError::Limit("schedule document exceeds 65536 bytes"));
    }
    let document = serde_json::from_slice::<document::Object<document::Document>>(bytes)
        .map_err(ParseError::Json)?;
    document.0.build()
}
