# Assurance case

Why workclock meets the security expectations in
[SECURITY.md](../SECURITY.md#what-to-expect).

## Threat model

workclock is a library. It runs inside the host program with that program's
privileges and holds no secrets. The realistic threats are:

- **Hostile inputs.** Users of the host program can supply schedules,
  instants, durations and dates, including raw JSON. Malformed inputs can
  reach decoders, and expensive valid inputs can consume CPU or memory in
  the host.
- **Supply chain.** A compromised dependency, build step or release that ships
  code the maintainer did not write.

Out of scope: a host program that is already compromised, and a host time zone
database that has been tampered with.

## Trust boundaries

1. **The public API** of each language. User-controlled values are
   untrusted.
2. **The binding layer.** Python and JavaScript values are converted to the
   engine's types in `crates/workclock-py` and `crates/workclock-wasm`; the
   engine itself only sees validated, typed values.
3. **The JSON boundary.** The schedule and request decoders in
   `crates/workclock-ffi` cap input bytes before decoding. Safe Rust
   checks the wire shape and values and applies aggregate schedule limits
   before construction and expansion. The engine resolves zone names
   through the host time zone database. Each request has a fixed work budget.
   Hosts limit how many untrusted requests they accept.
4. **The C ABI.** The caller supplies valid, initialized memory and owns
   the lifetime of each handle and result buffer. Raw-pointer access and
   ownership transfers are confined to `crates/workclock-ffi/src/abi.rs`.
   The ABI checks nulls and input byte counts before borrowing input.
   Live handles can be shared by concurrent readers. The owning caller
   waits for those readers before freeing the handle. The
   [contract](../spec/contract-v1.md#ownership-and-safety) specifies alignment,
   non-overlap, matching deallocation and library lifetime.
5. **The release pipeline.** Code crosses from the repository to crates.io,
   PyPI, npm, NuGet, RubyGems and Maven Central only through `release.yml`.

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
  publishing tokens. Maven Central does not offer them, so its token and
  signing key are secrets that only its publishing job can read.
- **Complete mediation.** Each value is checked where it enters the engine;
  `Schedule` is immutable once built, so a check cannot be bypassed later.
- **Open design.** The specification ([DESIGN.md](../DESIGN.md)), source and
  tests are public.

## Common weaknesses countered

| Weakness | Countermeasure |
|---|---|
| Memory safety (CWE-119, CWE-416) | The engine is safe Rust (`#![forbid(unsafe_code)]`). The PyO3 and wasm-bindgen glue uses `unsafe` inside those libraries. The C ABI checks nulls and byte limits, borrows input for a call and pairs Rust allocations with their corresponding free functions. Pointer validity and live ownership remain caller obligations. |
| Uncontrolled resource consumption, infinite loops (CWE-400, CWE-835) | Engine walks stay within the supported date range and searches use schedule-dependent bounds. Python and JavaScript collect every period when asked for a list ([engine and binding review](security-review-2026-12.md)). The C ABI caps JSON inputs, schedule growth and the `periods` result count. It also stops a request that passes a fixed amount of work ([ADR 0027](adr/0027-work-budget-per-call.md)). The Rust, Python and JavaScript APIs have no such limit, so there the work grows with range, amount and search cost, and hosts limit untrusted workloads ([JSON and C ABI review](security-review-2026-12-ffi.md#findings)). |
| Integer overflow (CWE-190) | Durations and instants use jiff's checked arithmetic, and results outside the supported range return `OutOfRange`. |
| Panics as denial of service | The 0.4.1 review found no input-driven panic in its scope. Fuzz targets exercise generated rule sets (up to six zones, holidays and special days, within ±60 days) against the time and business-day functions nightly and on pull requests that change the engine. In Python and JavaScript, fuzz tests pass arbitrary arguments to public entry points and accept documented exceptions. The C constructor and request evaluation catch unwinding panics and return null. Aborting panics and allocation failure can terminate the host. |
| Improper input validation (CWE-20) | JSON decoders validate object shape, fields and value types. Construction checks the schedule version, aggregate tree, rule and date budgets, and the number of recurring holiday candidates before expansion. Typed rules, zones, dates, instants and durations are validated against what the engine can represent. |
| Vulnerable dependencies (CWE-1395) | `cargo deny` checks RustSec advisories on every pull request; Dependabot alerts and security updates are on. |
| Compromised CI or releases | Actions are pinned by commit SHA and checked by zizmor; CodeQL and OpenSSF Scorecard run on the repository; release tags are signed and verified, and release files carry build provenance signed by a reusable build workflow and checked before publishing (SLSA Build Level 3 from 0.5). |

## Evidence

- CI every night, before each release and on every change to the engine:
  tests in three languages against the shared examples, property tests against
  a brute-force oracle, fuzzing, clippy (pedantic) and a 90% line coverage
  floor. The nightly and release runs cover every supported platform; a change
  runs on a part of them ([ADR 0032](adr/0032-reduced-and-full-ci-runs.md)), and
  only the checks its files can affect
  ([`ci_jobs.py`](../.github/scripts/ci_jobs.py)). `cargo deny` and CodeQL run
  on every pull request.
- C ABI CI is configured to generate the header and exercise the static and
  shared libraries with a C client on Linux, and to replay the fixed
  conformance cases through them from C. The Miri job covers Rust calls
  across the ABI boundary, including shared handles. AddressSanitizer is
  configured for the static Rust library and both C programs together. The two
  fuzz targets exercise the schedule parser and request decoder. See the
  [JSON and C ABI review](security-review-2026-12-ffi.md#follow-up) for
  check status at the reviewed revisions, fuzz integration, and the open
  C conformance and release evidence.
- [OpenSSF Scorecard](https://scorecard.dev/viewer/?uri=github.com/Karthik-beta/workclock)
  and the [OpenSSF Best Practices badge](https://www.bestpractices.dev/projects/17767).
