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
3. **The release pipeline.** Code crosses from the repository to crates.io,
   PyPI and npm only through `release.yml`.

## Secure design principles applied

- **Fail-safe defaults.** Invalid rules fail at `build()` and invalid inputs
  fail at the call, with typed errors (`Error` in Rust, `WorkclockError`
  subclasses in Python and JavaScript). Nothing falls back to a guess: naive
  `datetime`s are rejected, and unknown zone names are errors.
- **Economy of mechanism.** One engine serves every language, so there is one
  implementation of each rule to review, and the bindings only convert types.
- **Least privilege.** The library opens no files except the time zone
  database, and has no network, process or environment access. Release jobs
  get only the permissions they need, and publish with short-lived trusted
  publishing tokens instead of stored credentials.
- **Complete mediation.** Each value is checked where it enters the engine;
  `Schedule` is immutable once built, so a check cannot be bypassed later.
- **Open design.** The specification ([DESIGN.md](../DESIGN.md)), source and
  tests are public.

## Common weaknesses countered

| Weakness | Countermeasure |
|---|---|
| Memory safety (CWE-119, CWE-416) | The engine is safe Rust: `#![forbid(unsafe_code)]`. |
| Uncontrolled resource consumption, infinite loops (CWE-400, CWE-835) | Every search is bounded to 366 days plus seven per holiday and special date; batch functions do work in proportion to their input. |
| Integer overflow (CWE-190) | Durations and instants use jiff's checked arithmetic, and results outside the supported range return `OutOfRange`. |
| Panics as denial of service | The crate documents that no operation panics; fuzz targets run arbitrary rule sets and instants on every pull request and nightly. |
| Improper input validation (CWE-20) | Rules, zones, dates and durations are validated against what the engine can represent, and rejected otherwise. |
| Vulnerable dependencies (CWE-1395) | `cargo deny` checks RustSec advisories on every pull request; Dependabot alerts and security updates are on. |
| Compromised CI or releases | Actions are pinned by commit SHA and checked by zizmor; CodeQL and OpenSSF Scorecard run on the repository; release tags are signed and verified, and release files carry build provenance attestations. |

## Evidence

- CI on every pull request: tests in three languages against the shared
  examples, property tests against a brute-force oracle, fuzzing, `cargo deny`,
  clippy (pedantic), CodeQL and a 90% line coverage floor.
- [OpenSSF Scorecard](https://scorecard.dev/viewer/?uri=github.com/Karthik-beta/workclock)
  and the [OpenSSF Best Practices badge](https://www.bestpractices.dev/projects/17767).
