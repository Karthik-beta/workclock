# Assurance case

Why workclock meets the security expectations in
[SECURITY.md](../SECURITY.md#what-to-expect).

## Threat model

workclock is a library. It runs inside the host program with that program's
privileges and holds no secrets. The realistic threats are:

- **Hostile inputs.** Schedules, instants, durations and dates that come from
  users of the host program, for example an SLA set up in a web form. They
  could try to crash the host, hang it or exhaust its memory.
- **Supply chain.** A compromised dependency, build step or release that ships
  code the maintainer did not write.

Out of scope: a host program that is already compromised, and a host time zone
database that has been tampered with.

## Trust boundaries

1. **The public API** of each language. Everything that crosses it is
   untrusted.
2. **The binding layer.** Python and JavaScript values are converted to the
   engine's types in `crates/workclock-py` and `crates/workclock-wasm`; the
   engine itself only sees validated, typed values.
3. **The C ABI.** The caller owns pointer validity and the lifetime of each
   handle and result buffer. Raw-pointer access and ownership transfers are
   confined to `crates/workclock-ffi/src/abi.rs`. Schedule and request byte
   limits are checked before the ABI borrows input. Safe Rust then validates
   and decodes JSON before calling the engine. The
   [contract](../spec/contract-v1.md#ownership-and-safety) defines the caller's
   obligations for memory, concurrency and unloading the library.
4. **The release pipeline.** Code crosses from the repository to crates.io,
   PyPI and npm only through `release.yml`.

## Secure design principles applied

- **Fail-safe defaults.** Invalid rules fail at `build()` and invalid inputs
  fail at the call, with typed errors (`Error` in Rust, `WorkclockError`
  subclasses in Python and JavaScript). Nothing falls back to a guess: naive
  `datetime`s are rejected, and unknown zone names are errors.
- **Economy of mechanism.** One engine serves every language, so there is one
  implementation of each rule to review. The bindings convert types, and in
  Python and JavaScript `periods` also collects its results into a list.
- **Least privilege.** The library opens no files except the time zone
  database (found through the `TZDIR` variable), and has no network or process
  access. Release jobs
  get only the permissions they need, and publish with short-lived trusted
  publishing tokens instead of stored credentials.
- **Complete mediation.** Each value is checked where it enters the engine;
  `Schedule` is immutable once built, so a check cannot be bypassed later.
- **Open design.** The specification ([DESIGN.md](../DESIGN.md)), source and
  tests are public.

## Common weaknesses countered

| Weakness | Countermeasure |
|---|---|
| Memory safety (CWE-119, CWE-416) | The engine is safe Rust (`#![forbid(unsafe_code)]`). The PyO3 and wasm-bindgen glue uses `unsafe` inside those libraries. The C ABI encapsulates pointer conversion and uses the same allocator for allocation and deallocation. |
| Uncontrolled resource consumption, infinite loops (CWE-400, CWE-835) | Every loop ends: a search for working time gives up after 366 days plus seven per holiday and special date without any, and no walk goes past the supported date range. Work still grows with the range or amount asked for, and `periods` in Python and JavaScript returns every period at once, so callers limit untrusted ranges ([security review](security-review-2026-12.md)). |
| Integer overflow (CWE-190) | Durations and instants use jiff's checked arithmetic, and results outside the supported range return `OutOfRange`. |
| Panics as denial of service | The crate documents that no operation panics, and the review found no input-driven `unwrap`, indexing or unchecked arithmetic. Fuzz targets run generated rule sets (up to six zones, holidays and special days, within ±60 days) against the time functions and the business-day functions on every pull request and nightly. In Python and JavaScript, fuzz tests pass arbitrary arguments to every public entry point and accept only the documented exceptions. |
| Improper input validation (CWE-20) | Rules, zones, dates and durations are validated against what the engine can represent, and rejected otherwise. |
| Vulnerable dependencies (CWE-1395) | `cargo deny` checks RustSec advisories on every pull request; Dependabot alerts and security updates are on. |
| Compromised CI or releases | Actions are pinned by commit SHA and checked by zizmor; CodeQL and OpenSSF Scorecard run on the repository; release tags are signed and verified, and release files carry build provenance signed by a reusable build workflow and checked before publishing (SLSA Build Level 3 from 0.5). |

## Evidence

- CI on every pull request: tests in three languages against the shared
  examples, property tests against a brute-force oracle, fuzzing, `cargo deny`,
  clippy (pedantic), CodeQL and a 90% line coverage floor.
- C ABI CI builds the header and runs a C client against the static and shared
  libraries. Miri checks Rust calls across the ABI boundary, including shared
  handles, and AddressSanitizer instruments the static Rust library and C
  client together. Fuzzing exercises the schedule and request JSON decoders.
  Full byte-identical C conformance replay is tracked in
  [#296](https://github.com/Karthik-beta/workclock/issues/296).
- [OpenSSF Scorecard](https://scorecard.dev/viewer/?uri=github.com/Karthik-beta/workclock)
  and the [OpenSSF Best Practices badge](https://www.bestpractices.dev/projects/17767).
