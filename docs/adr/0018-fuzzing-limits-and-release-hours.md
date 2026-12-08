# 0018. Fuzzing limits and release hours

- Status: Proposed
- Date: 2026-12-08

## Context

DESIGN.md promises that library code does not panic and that every search is
bounded. 0.4.0 added a cargo-fuzz target run for 60 seconds on each pull
request and 15 minutes nightly, with `-max_total_time` only. libFuzzer's
defaults then allow 1,200 seconds per input, longer than the pull-request
run, so a hang ends as a cancelled job with no saved input. The corpus is
not kept between runs, and nothing records how much fuzzing a release had.

## Decision

- Every fuzz run passes `-timeout` and `-rss_limit_mb`. The timeout is ten
  times the slowest legitimate seed in the fuzz build, at least 10 seconds;
  the memory limit is 2,048 MB. A slow but finite search is then reported as
  a `timeout-*` input.
- Seed inputs generated from `tests/fixtures/design_examples.json` are
  committed under `fuzz/corpus/<target>/`. The evolved corpus is kept in an
  Actions cache and minimised weekly.
- Every crash, timeout or out-of-memory input becomes a regression test, and
  its minimised input a corpus seed, in the pull request that fixes it.
- `fuzz/README.md` logs, per release and target, the commit, CPU hours,
  final coverage and findings.
- A release candidate for 1.0 and every later release requires at least 24
  CPU hours per target on the candidate's commit, with no new coverage in the
  last quarter of the run, and no open reproducible crash, timeout or
  out-of-memory finding.

## Consequences

- Hangs become reproducible findings instead of job timeouts.
- 24 CPU hours fits one six-hour job on a four-core hosted runner per target,
  so a release candidate's fuzzing costs a few hours of wall time.
- The CPU-hour figure records effort, not correctness; the plateau rule keeps
  a run that is still finding new paths from counting as complete.
