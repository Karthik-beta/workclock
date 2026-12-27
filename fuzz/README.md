# Fuzzing workclock

The `operations` target checks business-time operations and period
invariants. The `business_days` target checks business-date counting,
rolling, and cutoffs. The `schedule_build` target parses versioned JSON
schedule documents. The `ffi_requests` target runs JSON requests against
a rule schedule, a combined schedule, and no schedule. All targets use
cargo-fuzz and libFuzzer.

## Seeds and CI

`corpus/<target>/*.hex` holds the checked-in seeds. The filenames of fixture
seeds match case IDs in [design_examples.json](../tests/fixtures/design_examples.json).
The seed script checks those bytes against the fixture and decodes all seeds
into `evolved/<target>/`, where libFuzzer also writes new inputs. Run
`python3 fuzz/seed_corpus.py --update` after changing a selected case or
updating the fuzz input layout.

Pull requests and pushes to `main` fuzz each target for 60 seconds. The
[Fuzz workflow](../.github/workflows/fuzz.yml) runs each target for 15 minutes
nightly and saves the evolved corpus after a successful run. The Sunday run
minimizes the evolved corpus before saving it. PR jobs restore the cache
without saving to it. Checked-in seeds are loaded even after a cache miss.
Both workflows read target names from the `[[bin]]` entries in
`fuzz/Cargo.toml`. JSON targets can check in `corpus/<target>/*.json`
directly. The seed script copies these documents byte for byte.

Each run caps RSS at 2,048 MB and starts with a 10-second per-input timeout.
Use the slow-input messages and replay timings from the instrumented build
to review the timeout on the runner. [ADR 0018](../docs/adr/0018-fuzzing-limits-and-release-hours.md)
sets it to ten times the slowest legitimate seed, rounded up to seconds,
with a 10-second minimum.

## Findings

Failed jobs upload any saved inputs as `fuzz-findings-<target>`. Replay the
input on Linux or macOS with nightly Rust and cargo-fuzz.

```sh
cargo +nightly fuzz run operations /path/to/input -- -timeout=10 -rss_limit_mb=2048
```

For each reproducible crash, timeout, or out-of-memory finding, add a
regression test and commit a hex encoding of the minimized input to the
target's corpus in the fixing PR.

## Release evidence

Dispatch **Fuzz** on the release candidate tag with `release_run=true`.
Each target gets a four-hour wall-time budget per dispatch, on every core of
the runner. Wait for the run
to finish before dispatching again so the next run can restore its corpus.
Use the same candidate tag and verify the reported commit for every run.

For each target, sum the successful runs' user and system CPU seconds
reported by **Fuzz and record CPU time**, then divide by 3,600. Continue
until the total reaches at least 24 CPU hours and the logs show flat
`cov:` for at least the last quarter of the measured time. Whole runs
whose initial and final coverage match can establish that interval. Record
the final `cov:`, the linked runs, and any findings below. Resolve
reproducible findings before counting the release gate as passed.

| Release | Target | Commit | CPU hours | Final coverage | Findings and run links |
| --- | --- | --- | ---: | ---: | --- |
| 0.5.0-rc.2 | `operations` | `810ce14` | 31.5 | 2,800 | None; runs [1](https://github.com/Karthik-beta/workclock/actions/runs/51752905808), [2](https://github.com/Karthik-beta/workclock/actions/runs/51981685831) |
| 0.5.0-rc.2 | `business_days` | `810ce14` | 31.5 | 2,648 | None; runs [1](https://github.com/Karthik-beta/workclock/actions/runs/51752905808), [2](https://github.com/Karthik-beta/workclock/actions/runs/51981685831) |
| 0.5.0-rc.2 | `schedule_build` | `810ce14` | 31.3 | 5,974 | None; runs [1](https://github.com/Karthik-beta/workclock/actions/runs/51752905808), [2](https://github.com/Karthik-beta/workclock/actions/runs/51981685831) |
| 0.5.0-rc.2 | `ffi_requests` | `810ce14` | 31.0 | 5,964 | None; runs [1](https://github.com/Karthik-beta/workclock/actions/runs/51752905808), [2](https://github.com/Karthik-beta/workclock/actions/runs/51981685831) |

0.5.0 is released with an exception to the coverage rule. In the last quarter
of the measured time, `business_days` found no new coverage, `operations` went
from 2,799 to 2,800, `schedule_build` from 5,890 to 5,974 and `ffi_requests`
from 5,895 to 5,964. The maintainer accepted this because every target passed
24 CPU hours with no crash, timeout or out-of-memory finding. The nightly
fuzzing continues.

A [third run](https://github.com/Karthik-beta/workclock/actions/runs/52051185627)
on the same commit finished on 2026-12-27, after v0.5.0 was tagged, with no
findings. It added 15.6 to 15.7 CPU hours per target. Coverage was still not
flat at its end: `operations` reached 2,803, `business_days` 2,649,
`schedule_build` 6,184 and `ffi_requests` 6,073.
