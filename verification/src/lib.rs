// SPDX-FileCopyrightText: 2026 Karthik P
// SPDX-License-Identifier: MIT

//! Checks the annotations in the engine's `kernel.rs` with Verus.

#![cfg_attr(verus_only, feature(proc_macro_hygiene))]

#[path = "../../crates/workclock/src/kernel.rs"]
pub mod kernel;
pub mod spec;
