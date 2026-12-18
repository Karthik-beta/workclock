// SPDX-FileCopyrightText: 2026 Karthik P
// SPDX-License-Identifier: MIT

//! Checks the engine against every DESIGN.md example in the shared fixture.

mod support {
    pub mod engine;
    pub mod fixture;
    pub mod operations;
    pub mod spec;
}

use support::engine::error_name;
use support::fixture;
use support::operations::run;

#[test]
fn engine_matches_every_design_example() {
    let fixture = fixture::load();
    let mut failures = Vec::new();
    for case in &fixture.cases {
        let actual = run(&fixture.schedules[&case.schedule], &case.op).map_err(|e| error_name(&e));
        let expected = case.expected();
        if actual != expected {
            failures.push(format!(
                "{}: expected {expected:?}, got {actual:?}",
                case.id
            ));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
