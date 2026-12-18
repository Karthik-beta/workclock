// SPDX-FileCopyrightText: 2026 Karthik P
// SPDX-License-Identifier: MIT

use std::ffi::CStr;

use super::*;

const OFFICE: &[u8] = br#"{"spec":1,"schedule":{"type":"rules","zone":"UTC","workdays":[{"start":"09:00","end":"17:00","days":["mon","tue","wed","thu","fri"]}]}}"#;

fn read(buffer: *mut c_char) -> Value {
    assert!(!buffer.is_null());
    // SAFETY: Every caller passes a fresh response from the ABI. The borrowed
    // bytes are parsed into an owned value before freeing the response.
    unsafe {
        let result = serde_json::from_slice(CStr::from_ptr(buffer).to_bytes());
        workclock_buffer_free(buffer);
        result.unwrap()
    }
}

fn build(bytes: &[u8], out: &mut *mut WorkclockSchedule) -> Value {
    // SAFETY: The input slice is live and cannot overlap the separate output slot.
    let response =
        unsafe { workclock_schedule_new(bytes.as_ptr(), bytes.len(), ptr::from_mut(out)) };
    read(response)
}

#[test]
fn round_trip_and_share_a_handle() {
    assert_eq!(workclock_abi_version(), 1);
    let mut handle = ptr::null_mut();
    let built = build(OFFICE, &mut handle);
    assert_eq!(built, json!({"built": true}));
    // SAFETY: Only the constructor can replace null with a live schedule.
    // Both readers join before the owning handle is freed.
    let schedule = unsafe { handle.as_ref() }.expect("successful build returned a null handle");
    std::thread::scope(|scope| {
        for _ in 0..2 {
            scope.spawn(move || {
                let request =
                    br#"{"op":"add","input":{"t":"2026-01-09T16:00:00Z","seconds":7200}}"#;
                // SAFETY: Both the input and the borrowed handle are live.
                let result = unsafe { workclock_call(schedule, request.as_ptr(), request.len()) };
                assert_eq!(read(result), json!({"instant": "2026-01-12T10:00:00Z"}));
            });
        }
    });
    // SAFETY: The readers finished and the handle is freed exactly once.
    unsafe { workclock_schedule_free(handle) };
}

#[test]
fn build_errors_clear_output() {
    for (input, code) in [
        (&b""[..], "invalid_json"),
        (&b"\xff"[..], "invalid_json"),
        (
            &br#"{"spec":2,"schedule":{"type":"rules","zone":"UTC"}}"#[..],
            "unsupported_version",
        ),
        (
            &br#"{"spec":1,"schedule":{"type":"rules","zone":"UTC"}}"#[..],
            "no_working_time",
        ),
    ] {
        // A non-null initial value proves the constructor cleared the slot.
        let mut handle = ptr::dangling_mut();
        let error = build(input, &mut handle);
        assert!(handle.is_null());
        assert_eq!(error, json!({"error": code}));
    }
}

#[test]
fn null_and_oversized_arguments() {
    let mut handle = ptr::dangling_mut();
    let data = b" ";
    // SAFETY: The limit is checked before reading the input. The output slot
    // is writable. Null input, output, and free arguments are permitted.
    unsafe {
        let error = read(workclock_schedule_new(
            data.as_ptr(),
            MAX_DOCUMENT_BYTES + 1,
            &raw mut handle,
        ));
        assert_eq!(error, json!({"error": "limit_exceeded"}));
        assert!(handle.is_null());
        let error = read(workclock_schedule_new(ptr::null(), 0, &raw mut handle));
        assert_eq!(error, json!({"error": "invalid_argument"}));
        let error = read(workclock_schedule_new(
            data.as_ptr(),
            data.len(),
            ptr::null_mut(),
        ));
        assert_eq!(error, json!({"error": "invalid_argument"}));
        let error = read(workclock_call(ptr::null(), data.as_ptr(), usize::MAX));
        assert_eq!(error, json!({"error": "limit_exceeded"}));
        let error = read(workclock_call(ptr::null(), ptr::null(), 0));
        assert_eq!(error, json!({"error": "invalid_argument"}));
        workclock_buffer_free(ptr::null_mut());
        workclock_schedule_free(ptr::null_mut());
    }
}

#[test]
fn catches_unwinding_panics_at_reply_boundary() {
    assert!(reply(|| panic!("test panic containment")).is_null());
}
