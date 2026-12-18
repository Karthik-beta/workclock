// SPDX-FileCopyrightText: 2026 Karthik P
// SPDX-License-Identifier: MIT

use std::ffi::{c_char, CString};
use std::panic::{catch_unwind, UnwindSafe};
use std::{ptr, slice};

use serde_json::{json, Value};

use crate::request::{execute_request, Failure, MAX_REQUEST_BYTES};
use crate::{parse_schedule, ParsedSchedule, MAX_DOCUMENT_BYTES};

/// Opaque, immutable schedule owned by the caller until freed.
pub struct WorkclockSchedule(ParsedSchedule);

/// Returns the ABI version, currently 1.
// SAFETY: The workclock-prefixed ABI symbols are reserved for this library.
#[unsafe(no_mangle)]
pub extern "C" fn workclock_abi_version() -> u32 {
    1
}

/// Builds a schedule and returns an owned JSON result. A null result signals
/// an internal failure. On success `out` receives an owned handle.
///
/// # Safety
/// If `out` is non-null it must point to writable, aligned storage for a
/// handle pointer and must not overlap the input. If `data` is non-null and
/// `len` is within the document limit, it must be readable and immutable for
/// `len` bytes within one allocation until this function returns.
// SAFETY: The workclock-prefixed ABI symbols are reserved for this library.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn workclock_schedule_new(
    data: *const u8,
    len: usize,
    out: *mut *mut WorkclockSchedule,
) -> *mut c_char {
    if !out.is_null() {
        // SAFETY: The caller supplies a writable, aligned output slot.
        unsafe { out.write(ptr::null_mut()) };
    }
    reply(|| {
        if out.is_null() || data.is_null() {
            return Err(Failure("invalid_argument"));
        }
        if len > MAX_DOCUMENT_BYTES {
            return Err(Failure("limit_exceeded"));
        }
        // SAFETY: The caller supplies the readable input and the length is bounded.
        let bytes = unsafe { slice::from_raw_parts(data, len) };
        let schedule = Box::new(WorkclockSchedule(parse_schedule(bytes)?));
        let response = json_buffer(&json!({ "built": true }));
        // SAFETY: The caller supplies a writable output slot. Ownership is
        // transferred only after the success response has been allocated.
        unsafe { out.write(Box::into_raw(schedule)) };
        Ok(response)
    })
}

/// Evaluates a JSON request and returns an owned JSON result. A null result
/// signals an internal failure. Holiday expansion takes a null handle.
///
/// # Safety
/// A non-null handle must come from this library and remain live throughout
/// the call. If `data` is non-null and `len` is within the request limit, it
/// must be readable and immutable for `len` bytes within one allocation until
/// this function returns. Concurrent calls may share the same live handle.
// SAFETY: The workclock-prefixed ABI symbols are reserved for this library.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn workclock_call(
    handle: *const WorkclockSchedule,
    data: *const u8,
    len: usize,
) -> *mut c_char {
    reply(|| {
        if data.is_null() {
            return Err(Failure("invalid_argument"));
        }
        if len > MAX_REQUEST_BYTES {
            return Err(Failure("limit_exceeded"));
        }
        // SAFETY: The caller guarantees the handle is live if non-null and
        // supplies a readable input allocation for the bounded length.
        let (handle, bytes) = unsafe { (handle.as_ref(), slice::from_raw_parts(data, len)) };
        Ok(json_buffer(&execute_request(
            handle.map(|handle| &handle.0),
            bytes,
        )))
    })
}

/// Releases a schedule handle. Null is accepted.
///
/// # Safety
/// A non-null handle must come from this library, must be freed exactly once,
/// and must have no concurrent or future users.
// SAFETY: The workclock-prefixed ABI symbols are reserved for this library.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn workclock_schedule_free(handle: *mut WorkclockSchedule) {
    if !handle.is_null() {
        // SAFETY: The caller transfers the single ownership of this allocation back.
        drop(unsafe { Box::from_raw(handle) });
    }
}

/// Releases a JSON result. Null is accepted.
///
/// # Safety
/// A non-null pointer must be an unchanged result pointer from this library.
/// The bytes must remain unchanged. Free it exactly once after all readers finish.
// SAFETY: The workclock-prefixed ABI symbols are reserved for this library.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn workclock_buffer_free(buffer: *mut c_char) {
    if !buffer.is_null() {
        // SAFETY: The caller returns the original CString allocation and bytes.
        drop(unsafe { CString::from_raw(buffer) });
    }
}

fn json_buffer(value: &Value) -> CString {
    CString::new(value.to_string()).expect("JSON escapes NUL bytes")
}

fn reply(work: impl FnOnce() -> Result<CString, Failure> + UnwindSafe) -> *mut c_char {
    match catch_unwind(|| work().unwrap_or_else(|error| json_buffer(&error.json()))) {
        Ok(response) => response.into_raw(),
        Err(_) => ptr::null_mut(),
    }
}

#[cfg(test)]
mod tests;
