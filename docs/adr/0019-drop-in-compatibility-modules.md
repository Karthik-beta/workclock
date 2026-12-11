# 0019. Drop-in compatibility modules

- Status: Accepted
- Date: 2026-12-11

## Context

Three dormant libraries still carry most of the downloads in this space:
dayjs-business-time (about 791,000 a month, last released 2021),
moment-business-days (about 1.0 million a month, last released 2020) and,
for Python, business-duration (about 44,000 a month). Their open issues
report the same bugs workclock's tests already cover: DST, midnight and
overnight shifts, and searches that never end. Their users have to rewrite
every call to move to workclock, so most stay.

`workclock.compat` already mirrors businesstimedelta 1.0.1
([ADR 0007](0007-businesstimedelta-compatibility-strategy.md)): the same
names and arguments, backed by the engine, with documented differences. The
open question is where the new modules live:

1. **Inside the existing packages**, as subpath exports (`workclock/dayjs`)
   and Python modules (`workclock.compat.business_duration`).
2. **Separate packages** (`workclock-dayjs`) that depend on `workclock`, so
   they show up in npm searches for the original name.

## Decision

Accepted for 0.5.0:

- Each drop-in lives in the existing package: `workclock/dayjs` and
  `workclock/moment-business-days` in npm, and
  `workclock.compat.business_duration` in Python. One version, one release,
  one provenance attestation and one SBOM cover them.
- dayjs and moment are optional peer dependencies of the npm package, used
  only by their subpath. Importing `workclock` alone never loads them.
- Each module keeps the original's public names, argument order and defaults,
  and installs the same way (a dayjs plugin, a moment extension, a function).
  Configuration the original keeps in global state stays global in the
  module, because that is what users' code calls.
- Where the original gives a wrong answer (a DST, overnight or holiday-edge
  bug), the module gives the engine's answer and the migration guide lists the
  difference with the original's issue link. Where the original's behaviour
  is a choice rather than a bug, the module keeps it.
- Each module's tests run the original's own test suite against it. Every
  failing case is fixed or listed as a known difference; none is skipped
  silently.

## Consequences

- Users change one import; no workclock concepts are needed to start.
- npm search for "dayjs-business-time" will not find `workclock`; the README,
  the website's migration pages and answers on the originals' issue trackers
  carry the link instead.
- The npm package declares peer dependencies for the first time, marked
  optional in `peerDependenciesMeta`, so installs without dayjs or moment do
  not warn.
- The original packages and their test suites become development
  dependencies, which need the maintainer's approval before the PR that adds
  them.
- The modules are public API from 0.5.0 and are frozen with the rest at 1.0.
