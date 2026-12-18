// SPDX-FileCopyrightText: 2026 Karthik P
// SPDX-License-Identifier: MIT

use proptest::test_runner::Config;

pub fn property_config(default_cases: u32) -> Config {
    if std::env::var_os("PROPTEST_CASES").is_some() {
        Config::default()
    } else if std::env::var("WORKCLOCK_DEEP_PROPERTIES").as_deref() == Ok("1") {
        Config::with_cases(default_cases * 10)
    } else {
        Config::with_cases(default_cases)
    }
}
