# 0016. Coverage scope and floors

- Status: Proposed
- Date: 2026-12-08

## Context

[ADR 0008](0008-coverage-in-github-actions.md) gates the `workclock` crate on
90% line coverage and leaves the bindings unmeasured as thin wrappers. Two
parts of that no longer hold:

- The Python package holds about 1,600 lines of its own logic: input
  validation and error mapping in `_schedule.py`, NumPy handling in
  `_arrays.py`, and the businesstimedelta layer in `compat.py`, which has its
  own holiday search and caches.
- A line counts as covered when it runs, even if only one side of a
  condition on it ever does. The search-bound comparisons in
  `schedule.rs` are such lines.

The JavaScript wrapper files are re-exports plus `errors.js`; the
JavaScript-facing logic is Rust in `crates/workclock-wasm`, which the
JavaScript tests exercise through the compiled WebAssembly.

## Decision

- Keep the 90% line floor on the `workclock` crate.
- Add a region floor on the same crate, measured with cargo-llvm-cov
  (`--fail-under-regions`), which reports regions on stable Rust. Branch
  coverage is not used while it needs nightly.
- Measure the Python package with coverage.py branch coverage in the
  `python-test` job on one platform, and fail below its floor.
- Both new figures are reported without a gate until the 0.5.0 release. Each
  floor is then set to the figure measured on the 0.5.0 release commit,
  rounded down to a whole percent, and written in CONTRIBUTING.md.
- The WebAssembly crate and the JavaScript files are not measured; the
  WebAssembly parsers are covered by fuzzing and mutation testing instead
  ([ADR 0017](0017-mutation-testing-gate.md),
  [ADR 0018](0018-fuzzing-limits-and-release-hours.md)).
- Coverage stays inside GitHub Actions, as ADR 0008 decided.

When accepted, this record supersedes ADR 0008.

## Consequences

- Untested logic in the Python layer can no longer land unnoticed.
- A floor can be raised by a later change but not lowered without a new
  record.
- Coverage still shows only that code ran. Mutation testing and properties
  check that a test noticed what it did.
