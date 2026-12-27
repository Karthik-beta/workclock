# Benchmarks

The Rust, Python and JavaScript suites share three cases, all with
one schedule: Europe/London, Monday to Friday 09:00–17:00, a 12:00–13:00
break, and the bank holidays of England in 2026 and 2027. The 2027 ones are
there because businesstimedelta 1.0.1 raises `TypeError` for instants after
its last holiday (upstream issue 8).

| Case | Call |
|---|---|
| `single` | `between` Tuesday 2026-03-10 10:15 and 15:45 UTC |
| `year` | `between` 2026-01-01 and 2027-01-01 UTC |
| `batch` | `between` for 1,000,000 pairs: pair `i` starts `i * 7919 mod 525600` minutes into 2026 and lasts `i * 104729 mod 10080` minutes |

Building the schedule and the pairs is not timed.

The Python suite has one more case, `business_duration`: `businessDuration` in
hours over the `single` interval as naive datetimes, 09:00–17:00 Monday to
Friday with the same holidays and no lunch break. It times
`workclock.compat.business_duration` against business-duration 0.68.

## Rust core operations

Criterion measures wall-clock time and Gungraun counts instructions for the
following Rust cases. Schedule, combination and holiday-rule construction runs
before measurement.

| Group | Calls and inputs |
|---|---|
| `changes` | `status`, `next_change` and `previous_change` on the London schedule at 10:15 (open) and 12:30 (lunch break) UTC on Tuesday 2026-03-10. All transitions are within the same workweek. |
| `holiday_expansion` | `HolidayRules::expand` for 2027 alone and for 2027–2056 inclusive. The eight England and Wales rules use next-free-day observance and include fixed dates, Easter offsets and weekday rules. Each measurement includes freeing the expanded dates. |
| `combinations` | `between` for 2026-03-23 to 2026-03-30 UTC on the intersection, union and London-minus-New York difference. The New York schedule works 09:00–17:00 on weekdays. The interval crosses London's spring clock change. |

The transition cases give typical single-week costs with a reused schedule.
The engine currently rebuilds working blocks for each query. Verifying the
cached-week target in [#311](https://github.com/Karthik-beta/workclock/issues/311)
requires a cached query path.

## C ABI overhead

The standalone **C ABI benchmark** workflow times `between` on an
Ubuntu runner. The C client links the release shared library and sends a fixed
JSON request to `workclock_call` on one reused schedule handle. Each call
includes decoding, evaluation, producing the JSON response and freeing it with
`workclock_buffer_free`. The release Rust control calls `Schedule::between`
on the same weekday 09:00–17:00 UTC rules with timestamps parsed before timing.
Both check for 5,400 working seconds on Monday 2026-01-05 from 09:00 to 10:30 UTC.

The run summary reports the minimum, median and nearest-rank p95 of 21 batch
averages in ns/call. Each batch makes 10,000 calls after one untimed warm-up
batch. Schedule construction and the result check are outside the measurement.
The difference estimates the extra cost of the C/JSON path on that runner.

The workflow runs on pull requests that change the benchmark or its workflow
and supports manual dispatch from the Actions tab once on the default branch.
Timing is informational and has no threshold.

## Standard-library baselines

Neither Python nor JavaScript can compute working time out of the box, so each
suite also times `stdlib`: the loop a developer would write for this one
schedule with the standard library alone. It walks the local dates from the
first instant to the second, skips weekends and holidays, and adds the
overlap with 09:00–12:00 and 13:00–17:00 London time.

| Language | Baseline | Built on |
|---|---|---|
| Python | `benchmarks/python/stdlib.py` | `datetime` and `zoneinfo` |
| JavaScript | `js/bench/stdlib.ts` | `Temporal`, on by default from Node.js 26 |

Tests check both against workclock on the `single` and `year` cases, both
daylight saving changes, Easter, a reversed pair and 10,000 `batch` pairs, so
every speed-up compares code that gives the same answers. RESULTS.md divides
each language's `stdlib` median by every row's median in its "vs stdlib"
column. Rust's standard library has no time zones, so Rust has no baseline.

## Running

```sh
cargo bench -p workclock --bench workclock
uv run pytest benchmarks/python
cd js && npm run build:node && npm run bench
```

The JavaScript suite needs Node.js 26, for `Temporal`.

The Python suite also measures workclock's `compat` API, `between_many` on
lists and on NumPy arrays, and businesstimedelta 1.0.1. It runs the single case
on `compat` and businesstimedelta a second time with a python-holidays object
for England in place of the list; `compat` fills it in for 1970 to 2100. One
round of the batch case takes businesstimedelta about half an hour; add
`-k "not (test_batch and businesstimedelta)"` to skip it.

The JavaScript suite runs the batch case three ways: `between` in a loop, and
`betweenMany` on arrays of `Date`s and on `Float64Array`s.

## Instruction counts

The Rust and Python suites can also count the instructions each case executes,
under Valgrind. Unlike a time, the count repeats from run to run of the same
build, so it can catch a small slowdown in a pull request. `batch` uses 10,000
pairs here instead of 1,000,000: code under Valgrind runs far slower, and the
cost per pair is what matters. More than 3% extra instructions counts as a
regression in `single`, `year`, `business_duration` and the `changes`,
`holiday_expansion` and `combinations` groups. A change in `batch` or in the
business-day cases is only reported. Valgrind does not run on Windows; WSL
works.

### Rust

[gungraun](https://crates.io/crates/gungraun) runs the Rust suite under
Callgrind. It needs Rust 1.88 or later. Install `gungraun-runner` at the
version of `gungraun` in `Cargo.lock`; the runner refuses any other version.

```sh
cargo install --locked --version <gungraun version in Cargo.lock> gungraun-runner
cargo bench -p workclock --bench instructions
```

Each run compares itself with the previous one. To compare two commits, run
the first with `-- --save-baseline=base` and the second with
`-- --baseline=base`; a regression makes the run exit with status 3.
The gates compare against the pull request base. The release comparison below
uses wall-clock timings for both releases.

### Python

The Python suite runs under cachegrind. Each case runs twice, once with a
warm-up call only and once with N more calls, and the difference divided by N
is the count per call. That leaves out start-up, imports and building the
inputs, but keeps the cost of crossing from Python into Rust. It covers
`workclock` and `workclock.compat` on `single` (N = 1,000) and `year`
(N = 100), `between_many` for `batch`, and `business_duration` on
`workclock.compat` (N = 1,000). businesstimedelta is too slow under
Valgrind.

To compare two commits, count on each and compare the two files. `uv run`
rebuilds the extension after a checkout that changes the Rust sources.

```sh
git checkout main
uv run python benchmarks/python/count.py base.json
git checkout my-branch
uv run python benchmarks/python/count.py head.json
uv run python benchmarks/compare_instructions.py base.json head.json
```

`compare_instructions.py` prints a table and exits with status 1 on a
regression.

## Results

[RESULTS.md](RESULTS.md) has the latest numbers and the machine they ran on.

The Benchmarks workflow (`.github/workflows/benchmarks.yml`) runs all three
suites on a GitHub-hosted Ubuntu runner and builds RESULTS.md from them. It
runs for every `v*` tag, and anyone with write access can start it from the
Actions tab, or with:

```sh
gh workflow run benchmarks.yml
gh workflow run benchmarks.yml -f businesstimedelta-batch=true
```

businesstimedelta's batch case only runs when that input is on, which adds
about half an hour. RESULTS.md appears on the run's summary page and, with the
raw JSON and Criterion's output, in its `benchmark-results` artifact. The
workflow never commits; to update the file in the repository, download it
from the run and open a pull request.

To regenerate it locally, run the three suites with their JSON output and
combine them:

```sh
cargo bench -p workclock --bench workclock
uv run pytest benchmarks/python --benchmark-json=python.json
cd js && npm run build:node && node bench/bench.ts ../js.json && cd ..
uv run python benchmarks/report.py python.json js.json > benchmarks/RESULTS.md
```

### v0.5 release comparison

```sh
gh workflow run benchmarks.yml -f compare-v0-5-rc=true
```

This option runs the existing Criterion, pytest-benchmark and Tinybench suites
sequentially on one hosted runner with the same Rust, Python, and Node.js
toolchains. It checks out the exact v0.4.1 and v0.5.0-rc.2 preparation commits
listed in the workflow and uses each revision's lockfiles. The run summary and
the `release-benchmark-comparison` artifact include the commit SHAs, runner and
toolchain versions, shared-case medians and RC / v0.4.1 ratios, and the absolute
timings for RC-only cases. The artifact preserves both sets of suite outputs.
Ratios above 1 indicate higher latency. Repeat the comparison before drawing a
conclusion from small differences on a hosted runner.

[RESULTS.md](RESULTS.md#050-release-candidate) has the candidate's results,
including the drop-in and C ABI overhead.
[#311](https://github.com/Karthik-beta/workclock/issues/311) still needs cache-hit
timings for `status` and `next_change` once a cached-week path exists.
