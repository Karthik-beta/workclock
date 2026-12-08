# Roadmap

Where workclock is heading over the next year. Plans change; the
[CHANGELOG](CHANGELOG.md) records what shipped, and every feature starts as a
[DESIGN.md](DESIGN.md) section and an ADR before it is built.

## 0.5: migration

Make workclock a one-import change for users of dormant libraries.

- Drop-in modules for dayjs-business-time and moment-business-days, and
  `workclock.compat.business_duration` for Python.
- `status(t)`: open with the time it closes, or closed with the time it opens.
- A published conformance suite: the shared JSON fixtures every binding runs.
- Differential tests against each drop-in's original test suite, and tests
  under unusual host time zones.

## 0.6: release candidate

Settle everything that cannot change after 1.0. No new features.

- Final JavaScript return types (Temporal) and Python array handling.
- Remove everything deprecated in 0.x and audit the public API for
  extensibility (`#[non_exhaustive]`, stub and `.d.ts` snapshots).
- Written support policies: Rust MSRV, Python and Node versions, deprecation.
- 1.0 release candidates on all three registries.

## 1.0

Freeze the API: semver checks, the `.d.ts` report and the stub snapshot
become blocking, and the conformance suite passes in full in every binding.

## After 1.0

New features in 1.x minor releases, starting with an `Sla` clock (pauses,
remaining time, breach) and a Polars plugin, then recurring holiday rules,
`explain`, schedules as JSON and schedule algebra.

## Not planned

- Bundled country holiday data. The `holidays` (Python) and `date-holidays`
  (JavaScript) packages do this well; pass their dates in.
- OpenStreetMap `opening_hours` strings as the schedule format.
