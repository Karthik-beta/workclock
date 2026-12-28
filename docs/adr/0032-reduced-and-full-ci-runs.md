# 0032. Reduced and full CI runs

- Status: Accepted
- Date: 2026-12-28

## Context

The account runs 20 jobs at once, 5 of them on macOS, across all its
repositories. A change to the engine started 56 jobs, and so did every push to
`main`. The 40 successful runs before this change took a median of 34 minutes,
although no job in them ran for more than 12. The rest was waiting for a runner.

`main` accepts only up-to-date branches, merged by rebase, so a push to it holds
the same files that the pull request just tested.

## Decision

- A pull request and a push to `main` run the jobs their files can affect, on
  Linux with the oldest and newest supported versions and on one macOS and one
  Windows runner. `ci_jobs_test.py` keeps a change to the engine within 20 jobs
  at once.
- A full run has every job on every platform. It runs every night on `main`, and
  by hand on any branch or tag. If it fails on `main`, it opens or updates one
  issue.
- `release.yml` stops at a tag whose commit has no green full run, before it
  builds or publishes anything.
- The quick checks run first, and nothing else starts until they pass. On a pull
  request from a fork everything starts anyway, so that a new contributor sees
  the test results next to a formatting mistake.
- External links are checked weekly, not on pull requests, because other sites
  break and slow down without a change here.

## Consequences

- A failure on only one of the platforms left out appears the next morning
  instead of on the pull request. It cannot reach a release.
- A release needs one more step: a full run of its commit, unless the nightly run
  covered it.
- A pull request can add a link to a page that does not exist yet.
