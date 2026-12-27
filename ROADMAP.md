# Roadmap

Where workclock is heading over the next year. Plans change; the
[CHANGELOG](CHANGELOG.md) records what shipped, and every feature starts as a
[DESIGN.md](DESIGN.md) section and an ADR before it is built.

## 0.5: migration

Make workclock a one-import change for users of dormant libraries.

- Drop-in modules for dayjs-business-time and moment-business-days, and
  `workclock.compat.business_duration` for Python.
- `status(t)`: open with the time it closes, or closed with the time it opens.
- The cross-language contract: a stable C ABI (`workclock.h`) that takes a
  schedule as JSON and returns JSON, written up in `spec/contract-v1.md`. The
  schedule format is the one in `tests/fixtures/README.md`, made public as
  spec version 1.
- A published conformance suite: the shared fixtures flattened into one JSON
  Lines stream that every binding replays, and a checker that requires
  byte-identical transcripts across languages.
- Recurring holiday rules and schedule algebra's combined schedules in the
  schedule format, so both are part of spec version 1.
- Differential tests against each drop-in's original test suite, and tests
  under unusual host time zones.

Each feature is decided in an ADR before it is built: drop-ins
([0019](docs/adr/0019-drop-in-compatibility-modules.md)), the schedule format
and the C ABI ([0020](docs/adr/0020-schedule-format-and-c-abi.md)), holiday
rules ([0021](docs/adr/0021-recurring-holiday-rules.md)), combined schedules
([0022](docs/adr/0022-combined-schedules.md)) and `status`
([0023](docs/adr/0023-status-and-next-change.md)).

0.5 is planned as the highest-quality release so far, and it is released only
when these hold, several of them 1.0 gates pulled forward:

- A release candidate on crates.io, PyPI and npm, installed and tested from
  the registries at least a week before 0.5.0. The week is counted from
  0.5.0-rc.1, published on 2026-12-20.
- 24 CPU hours of fuzzing per target on the candidate
  ([ADR 0018](docs/adr/0018-fuzzing-limits-and-release-hours.md)), and no
  open crash or hang. Coverage was still rising in three targets,
  [accepted as an exception](fuzz/README.md#release-evidence).
- No untriaged missed mutants in code added in 0.5.
- `unsafe` only in the C ABI crate, which runs under Miri and
  AddressSanitizer.
- Every drop-in passes its original's test suite, or each difference is
  documented with the original's issue link.
- No existing operation slower than in 0.4.1, and a written security review
  of the new JSON input and C ABI.
- Release files with SLSA Build Level 3 provenance: signed by the reusable
  `build.yml`, verified with `--signer-workflow` before publishing, and
  checked first on the release candidate. The README badge moves to SLSA 3
  once 0.5.0 verifies.

If the C ABI misses a gate, it moves to 0.6, which needs it first; the gate
stays.

## 0.6: languages

workclock in the languages where business-hours code is written today.
Every package wraps the C ABI and passes the full conformance stream on
Linux (x86_64 and arm64), macOS (arm64) and Windows (x86_64).

- C and C++: header, static and shared libraries and a pkg-config file,
  on GitHub Releases.
- .NET on NuGet, Java and Kotlin on Maven Central, Ruby on RubyGems and
  PHP on Packagist.
- Go from a separate workclock-go repository, so that no binaries enter
  this one.
- Every package carries the core's version number, and checks the C ABI
  version when it loads.
- Machine-checked proofs of the engine's block arithmetic with Kani, for
  inputs up to a stated size. Proofs with Verus that skipping weeks and
  400-year cycles never changes an answer ship here only if they are
  complete; otherwise they move to a later release
  ([ADR 0025](docs/adr/0025-machine-checked-proofs.md)).

## 0.7: release candidate

Settle everything that cannot change after 1.0. No new features.

- Final JavaScript return types (Temporal) and Python array handling.
- Remove everything deprecated in 0.x and audit the public API for
  extensibility (`#[non_exhaustive]`, stub and `.d.ts` snapshots).
- Written support policies: Rust MSRV, the minimum version for every
  language, deprecation.
- 1.0 release candidates on every registry.

## 1.0

Freeze the API, the C ABI (version 1) and the JSON contract (spec version 1):
semver checks, the `.d.ts` report, the stub snapshot and the generated C
header become blocking, and the conformance stream passes in full and byte for
byte in every language.

## After 1.0

New features in 1.x minor releases, starting with an `Sla` clock (pauses,
remaining time, breach) and a Polars plugin, then `explain` and the
schedule algebra operations. R, Swift, Elixir and Dart bindings follow in
1.x releases.

## Not planned

- Bundled country holiday data. The `holidays` (Python) and `date-holidays`
  (JavaScript) packages do this well; pass their dates in.
- OpenStreetMap `opening_hours` strings as the schedule format.
