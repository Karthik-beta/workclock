# Architecture

workclock is one Rust engine with two thin bindings. Every language gives the
same answer because every language runs the same code.

```text
DESIGN.md + tests/fixtures (the specification and its examples)
                 │
        crates/workclock (engine, crates.io)
           │                        │
crates/workclock-py (PyO3)   crates/workclock-wasm (wasm-bindgen)
           │                        │
python/workclock (PyPI)      js (npm: Node, web and bundler builds)
```

## Engine: `crates/workclock`

- **Rules** (`WorkDay`, `Break`, `Holidays`, special days) describe working
  time per weekday or date, each in an IANA time zone. `Schedule::builder()`
  validates them once, in `build()`, and returns an immutable `Schedule`.
- **Blocks.** For any query, the schedule expands its rules into blocks of
  working time on the timeline, in UTC. Overnight shifts and DST transitions
  are resolved here, with [jiff](https://docs.rs/jiff) doing the time zone
  arithmetic.
- **Queries** (`between`, `add`, `is_working`, `status`, `periods` and the
  business-day functions) are interval arithmetic over those blocks (`engine.rs`).
- **Combinations.** `intersect`, `union` and `minus` give a `CombinedSchedule`,
  which combines the blocks of its schedules. The searches over instants are
  written once, over any source of blocks (`search.rs`).
- **Bounds.** Every search stops after 366 days plus seven per holiday and
  special date, returning an error, or no change from `next_change`,
  instead of looping. The crate forbids `unsafe` code and documents that no
  operation panics.

## Bindings

- **Python.** `crates/workclock-py` exposes the engine as the extension module
  `workclock._workclock`, passing instants and durations as integer
  microseconds. `python/workclock` converts `datetime`, `date` and NumPy
  arrays, raises Python exceptions, and holds `workclock.compat`, the
  businesstimedelta compatibility layer. Wheels are abi3, plus abi3t for
  free-threaded Python.
- **JavaScript.** `crates/workclock-wasm` accepts `Date`, ISO strings and
  Temporal values. `js` wraps the three wasm-pack builds into one npm
  package with TypeScript declarations.

## Verification

- Each example in DESIGN.md has an ID and lives in
  `tests/fixtures/design_examples.json`, which the Rust, Python and JavaScript
  suites all run.
- Rust property tests compare the engine with a brute-force, minute-by-minute
  oracle (`crates/workclock/tests/support`).
- `relations.rs`, `test_relations.py` and `relations.test.ts` check relations
  between the operations' own answers, such as that a holiday never adds
  working time. Without the oracle they run at each language's full
  resolution and over the years 1900 to 2200.
- Fuzz targets and a line coverage floor run in CI; the ADRs in
  [`docs/adr/`](docs/adr/) record each decision and its reasons.

## Website

`website` is the documentation site at <https://workclock.karthik.nz>, a
static Next.js export whose playground runs the npm package in the browser.
