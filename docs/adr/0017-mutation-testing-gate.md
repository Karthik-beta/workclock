# 0017. Mutation testing gate

- Status: Accepted
- Date: 2026-12-08

## Context

workclock's answers feed SLA deadlines and payroll, so a test suite that runs
a comparison without checking its result is a real risk: a `>` that should be
`>=` at the search bound gives a plausible wrong answer, not a crash. Line
coverage cannot show this. The roadmap placed mutation testing in 1.3 as a
non-blocking job, after the API freeze.

cargo-mutants changes one expression at a time, runs the tests, and reports
each change the tests did not notice. Some changes cannot alter behaviour
(equivalent mutants) and can only be recorded, not killed.

## Decision

- Run cargo-mutants on `crates/workclock/src` weekly from 0.5.0, sharded, and
  publish the missed and timed-out mutants as an artifact.
- Run mutmut on `python/workclock` weekly. Its results are triaged the same
  way but do not gate releases.
- Every missed mutant is either killed by a new test or listed in
  `mutants-equivalent.md` with a one-line reason. Source attributes that skip
  mutants are not used, so the core crate gains no dependency.
- A release candidate for 1.0 and every later release requires a full run with
  no missed mutant outside that list. No percentage threshold is set; the
  score is reported for information.
- Pull requests that change `crates/workclock/src` may run cargo-mutants on
  the diff as an advisory job.

## Implementation

`.github/workflows/mutants.yml` runs cargo-mutants on the `workclock` crate
every Sunday, in eight shards, and lists the missed mutants in each shard's
job summary and `mutants.out` artifact. The first run's missed mutants are
killed by tests or listed in [`docs/mutants-equivalent.md`](../mutants-equivalent.md).
A second job runs mutmut on `python/workclock` and lists its survivors the
same way. Its first run had 135 survivors and 22 mutants no test reached;
after triage, every survivor is killed or listed in the same file.

The release workflow calls the mutants workflow before it publishes anything.
Its `gate` job runs `.github/scripts/mutants-gate.py`, which fails on a missed
mutant not in the gate list at the end of `docs/mutants-equivalent.md`,
compared without line and column. The weekly run runs the same gate. The gate
applies from 0.5.0, earlier than the release candidate the decision names.

## Consequences

- Mutation testing moves before 1.0 and becomes a release gate.
- Triage takes maintainer time, most of it once, after the first baseline.
- The equivalents list is reviewed like code; adding to it needs a reason a
  reviewer can check.
