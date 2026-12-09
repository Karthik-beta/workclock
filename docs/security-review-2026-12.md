# Security review, December 2026

A review of workclock 0.4.1 (commit `68bb66f`) against its security
requirements in [SECURITY.md](../SECURITY.md#what-to-expect) and the threat
model and trust boundaries in [the assurance case](assurance-case.md).
Done on 2026-12-09 by reading the code; nothing was run, so the costs below
are estimates.

## Scope

- The engine, `crates/workclock/src`, without its tests.
- The bindings and the code that handles their input:
  `crates/workclock-py/src/lib.rs`, `python/workclock/_schedule.py`,
  `_zones.py` and `_arrays.py`, `crates/workclock-wasm/src/lib.rs` and the
  `js/*.js` wrappers.
- The fuzz targets, every workflow, and how jiff 1.1.0 finds time zones and
  reads the environment.

## Findings

1. **Medium: `periods` in Python and JavaScript returns every period at
   once.** The Rust `Periods` iterator is lazy, but both bindings collect it
   (`crates/workclock-py/src/lib.rs` `periods`, `crates/workclock-wasm/src/lib.rs`
   `periods`). A range from year 1 to 9999 on a 9–17 weekday schedule is about
   2.6 million periods; a schedule with hundreds of breaks multiplies that. An
   allocation that size can fail, and a failed allocation aborts the process.
2. **Low to medium: work grows with the range or amount.** Every loop ends at
   the edge of the supported date range, but `between`, `add`, `sub`,
   `business_days` and `add_business_days` walk the whole range they are
   given. Schedules whose zones change offset often enough turn off the
   week-at-a-time shortcut, so one call over the full range could take
   seconds or more, and the Python methods hold the GIL while they run.
3. **Low, to confirm: JavaScript holiday dates are parsed loosely.**
   Holiday and special-day dates go through jiff's `Date` parser rather than
   the strict date parser used for other dates, which may accept a date-time
   string and drop its time.
4. **No panic found.** Every addition and subtraction on instants and
   durations is checked, the casts in the bindings are range-checked first,
   and there is no input-driven `unwrap`, `expect` or indexing outside tests.
5. **No file, network or process access** beyond the time zone database.
   Zone names are matched against the names jiff lists, so a name cannot
   reach the file system. jiff reads the `TZDIR` variable (and two Android
   variables) to find the database.
6. **Supply chain: no issue found.** Actions are pinned by SHA with read-only
   default permissions, there is no `pull_request_target`, publishing is
   trusted publishing from signed tags on `main`, and npm releases also need
   a maintainer's approval with two-factor authentication. A manual run can
   upload a branch to TestPyPI only, which a later release's TestPyPI install
   check might pick up; production uploads use the tag's own builds.

## Statements corrected

The review found that some claims in SECURITY.md and the assurance case said
more than the code does. They now mention the `TZDIR` variable, say that
bounded searches still do work in proportion to the range, describe the fuzz
targets' actual input limits, and note the `unsafe` code inside the binding
libraries.

## Follow-up

- Finding 1: Python's `iter_periods` and JavaScript's `iterPeriods` yield
  periods a batch at a time, so memory stays bounded; `periods` still
  returns them all at once for callers who want a list.
- Finding 2: [Inputs and precision](https://workclock.karthik.nz/docs/concepts/inputs-and-precision/#supported-range)
  says how work grows with the range and that untrusted ranges should be
  capped. The single-call Python methods keep the GIL, since they usually
  take microseconds.
- Finding 3: JavaScript holiday and special-day dates now go through the
  strict date parser.

The review also noted that fuzzing missed the business-day functions and the
bindings. A `business_days` fuzz target now checks the business-day functions
against a count by date, and fuzz tests in Python (Hypothesis) and JavaScript
(fast-check) pass arbitrary arguments to every public entry point of each
binding.
