# 0020. Schedule format version 1 and the C ABI

- Status: Accepted
- Date: 2026-12-11

## Context

The roadmap puts workclock in C, C++, .NET, Java, Ruby, PHP and Go in 0.6.0.
Writing each of those against the Rust API would mean a hand-made binding
per language, each with its own way to describe a schedule and its own
chances to disagree. The Python and JavaScript bindings already agree because
one shared fixture (`tests/fixtures/design_examples.json`) runs in all three
test suites, and that fixture already describes schedules as JSON
(`tests/fixtures/README.md`).

## Decision

Accepted for 0.5.0:

- **Schedule format version 1.** The fixture's schedule format becomes a
  public specification, `spec/schedule-v1.md`, with a JSON Schema. It covers
  everything a schedule can hold in 0.5.0, including recurring holiday rules
  ([ADR 0021](0021-recurring-holiday-rules.md)) and combined schedules
  ([ADR 0022](0022-combined-schedules.md)). Unknown fields are errors, and
  documents carry `"spec": 1`.
- **The C ABI.** A new crate, `workclock-ffi`, builds static and shared
  libraries and `workclock.h`. The ABI takes a schedule document and a
  request as JSON and returns JSON: build a schedule handle once, call
  operations on it, free it. Instants are RFC 3339 strings and durations are
  whole seconds, as in the fixture (amended below). `spec/contract-v1.md`
  documents every call, its error codes and who frees which memory.
- `workclock_abi_version()` returns 1; bindings check it when they load.
- **Durations keep nanoseconds** (amended 2026-12-27, for 0.6.0). Whole seconds
  lost what Rust, Python and JavaScript keep: 1.5 s of working time came back
  as 1 s, and two parts of 0.6 s added up to 0. `add` and `sub` take an
  optional `nanoseconds` next to `seconds`, and `between` returns it when it is
  not 0. Both members have the same sign and |`nanoseconds`| is below one
  second, as in jiff's `SignedDuration`, so `seconds` alone still means what it
  did and every earlier request stays valid. The ABI version stays 1. Rejected:
  a single count of nanoseconds, because 64 bits hold only 292 years of them;
  a decimal fraction or an ISO 8601 string, because each binding would need
  its own exact parser; and a `nanoseconds` that is always positive, as in
  Java's `Duration`, because it would change `seconds` for negative results.
- **Limits.** The parser rejects documents above fixed sizes (document
  bytes, rules, dates) with an error, so untrusted input cannot exhaust
  memory.
- **One answer.** The conformance stream (the fixture flattened into JSON
  Lines) is replayed through Rust, Python, JavaScript and the C ABI, and their
  transcripts must be byte-identical.
- The core crate stays `#![forbid(unsafe_code)]` with jiff as its only
  dependency. `unsafe` and the JSON dependencies (serde, serde_json, and
  cbindgen to generate the header) live only in `workclock-ffi`.

## Consequences

- New bindings in 0.6.0 wrap one small C surface and inherit the
  conformance stream as their test suite.
- `unsafe` code enters the repository for the first time. The FFI crate runs
  under Miri and AddressSanitizer in CI, has its own fuzz target for JSON
  input, and the assurance case gains a trust boundary for it.
- The format and the ABI are frozen at 1.0. Until then a change to either is
  listed in the CHANGELOG under "Changed".
- The new dependencies need the maintainer's approval before the PR that adds
  them.
- If the C ABI is not ready when everything else is, 0.5.0 ships the format,
  the schema and the conformance stream, and the ABI moves to 0.6.0, which
  needs it first.
