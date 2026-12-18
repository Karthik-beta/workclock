// SPDX-FileCopyrightText: 2026 Karthik P
// SPDX-License-Identifier: MIT

#![no_main]

use std::sync::OnceLock;

use libfuzzer_sys::fuzz_target;
use workclock_ffi::{execute_request, parse_schedule, ParsedSchedule};

fuzz_target!(|bytes: &[u8]| {
    static SCHEDULE: OnceLock<ParsedSchedule> = OnceLock::new();
    static COMBINED: OnceLock<ParsedSchedule> = OnceLock::new();
    let schedule = SCHEDULE.get_or_init(|| {
        parse_schedule(br#"{"spec":1,"schedule":{"type":"rules","zone":"UTC","workdays":[{"start":"09:00","end":"17:00","days":["mon","tue","wed","thu","fri"]}]}}"#)
            .expect("fixed fuzzer schedule is valid")
    });
    let combined = COMBINED.get_or_init(|| {
        parse_schedule(
            br#"{"spec":1,"schedule":{
                "type":"combined","op":"minus",
                "left":{"type":"rules","zone":"UTC","workdays":[{"start":"09:00","end":"17:00","days":["mon","tue","wed","thu","fri"]}]},
                "right":{"type":"rules","zone":"UTC","workdays":[{"start":"12:00","end":"13:00","days":["mon"]}]}
            }}"#,
        )
        .expect("fixed combined fuzzer schedule is valid")
    });
    let _ = execute_request(Some(schedule), bytes);
    let _ = execute_request(Some(combined), bytes);
    let _ = execute_request(None, bytes);
});
