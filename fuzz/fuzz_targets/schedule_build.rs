// SPDX-FileCopyrightText: 2026 Karthik P
// SPDX-License-Identifier: MIT

#![no_main]

use arbitrary::{Arbitrary, Unstructured};
use libfuzzer_sys::fuzz_target;
use workclock_ffi::parse_schedule;
use workclock_fuzz::ScheduleInput;

fuzz_target!(|bytes: &[u8]| {
    let _ = parse_schedule(bytes);
    if let Ok(input) = ScheduleInput::arbitrary(&mut Unstructured::new(bytes)) {
        let _ = input.build();
    }
});
