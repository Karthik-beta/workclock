# Benchmark results

Cases and commands are in [README.md](https://github.com/Karthik-beta/workclock/blob/main/benchmarks/README.md).

| Machine | |
|---|---|
| Date | 2026-10-26 |
| Run | [40285792116](https://github.com/Karthik-beta/workclock/actions/runs/40285792116) |
| Runner | GitHub-hosted ubuntu24, image 20261023.334.3 |
| CPU | AMD EPYC 7763 64-Core Processor, 4 logical cores |
| Memory | 16 GiB |
| OS | Linux-6.17.0-1022-azure-x86_64-with-glibc2.39 |
| Rust | rustc 1.99.1 (58cf8f9c3 2026-10-13) |
| Python | 3.15.1 |
| Node.js | v26.12.1 |

## single

| Implementation | Median | p95 | Samples | vs businesstimedelta | vs stdlib |
|---|---|---|---|---|---|
| Rust | 1.19 µs | 1.2 µs | 100 | 140× | |
| JavaScript | 1.77 µs | 1.81 µs | 1109598 | 95× | 5.1× |
| Python, workclock | 3.96 µs | 4.08 µs | 50564 | 43× | 1× |
| Python, stdlib | 4.01 µs | 4.12 µs | 41903 | 42× | 1× |
| Python, workclock.compat, python-holidays | 6.93 µs | 7.33 µs | 1829 | 24× | 0.58× |
| Python, workclock.compat | 7.24 µs | 14 µs | 9427 | 23× | 0.55× |
| JavaScript, stdlib | 9.06 µs | 9.6 µs | 173166 | 19× | 1× |
| Python, businesstimedelta | 169 µs | 182 µs | 3879 | 1× | 0.024× |
| Python, businesstimedelta, python-holidays | 196 µs | 210 µs | 2790 | 0.86× | 0.02× |

## year

| Implementation | Median | p95 | Samples | vs businesstimedelta | vs stdlib |
|---|---|---|---|---|---|
| Rust | 84.5 µs | 86.9 µs | 100 | 630× | |
| Python, workclock | 85.4 µs | 96.1 µs | 8093 | 620× | 8.4× |
| Python, workclock.compat | 88.7 µs | 100 µs | 5481 | 600× | 8.1× |
| JavaScript | 106 µs | 114 µs | 18747 | 500× | 16× |
| Python, stdlib | 719 µs | 747 µs | 1256 | 74× | 1× |
| JavaScript, stdlib | 1.71 ms | 1.74 ms | 891 | 31× | 1× |
| Python, businesstimedelta | 53 ms | 54.7 ms | 19 | 1× | 0.014× |

## batch

| Implementation | Median | p95 | Samples | vs businesstimedelta | vs stdlib |
|---|---|---|---|---|---|
| Rust | 1.96 s | 1.97 s | 10 | 300× | |
| Python, workclock between_many, NumPy | 2.13 s | 2.15 s | 5 | 280× | 4.7× |
| JavaScript, betweenMany, Float64Array | 2.54 s | 2.55 s | 5 | 230× | 15× |
| JavaScript, between in a loop | 2.68 s | 2.68 s | 5 | 220× | 14× |
| JavaScript, betweenMany, Dates | 2.68 s | 2.71 s | 5 | 220× | 14× |
| Python, workclock between_many | 3.42 s | 3.45 s | 5 | 170× | 2.9× |
| Python, workclock | 4.6 s | 4.62 s | 3 | 130× | 2.2× |
| Python, workclock.compat | 7.99 s | 8.01 s | 3 | 74× | 1.2× |
| Python, stdlib | 9.95 s | 9.95 s | 3 | 60× | 1× |
| JavaScript, stdlib | 38.3 s | 39 s | 5 | 16× | 1× |
| Python, businesstimedelta | 9.9 min | 9.9 min | 1 | 1× | 0.017× |

## 0.5.0 release candidate

Measured between 2026-12-19 and 2026-12-23, before the 0.5.0 release. The
tables above are from 2026-10-26, on another runner.

### v0.4.1 comparison

| Detail | |
|---|---|
| Date | 2026-12-23 |
| Run | [51283372563](https://github.com/Karthik-beta/workclock/actions/runs/51283372563) |
| v0.4.1 | [`68bb66f`](https://github.com/Karthik-beta/workclock/commit/68bb66f81789f3e06eae27ec6490f4853acf51b3) |
| Release candidate | [`b48bf3a`](https://github.com/Karthik-beta/workclock/commit/b48bf3a84185bfa52d38df8bf4f1ce11a918f954), the RC2 preparation commit |
| Runner | GitHub-hosted ubuntu-26.04, image 20261214.36.1 |
| CPU | Intel Xeon Platinum 8573C, 4 logical cores |
| Memory | 16 GiB |
| Rust | rustc 1.100.1 (20ddd0171 2026-11-25) |
| Python | 3.15.3 |
| Node.js | v26.15.0 |

Ratios divide the RC median by the v0.4.1 median. Above 1.000 is slower.

A single `between` call in JavaScript is a few percent slower: 1.054 here and
1.035 in [a repeat](https://github.com/Karthik-beta/workclock/actions/runs/51293518459)
on another CPU, about 0.1 µs a call. No other workclock case was more than 3%
slower in either run.

| Case | Implementation | v0.4.1 median | RC median | RC / v0.4.1 |
|---|---|---:|---:|---:|
| single | Rust | 1.07 µs | 1.06 µs | 0.996 |
| year | Rust | 77.5 µs | 77.9 µs | 1.005 |
| batch | Rust | 1.85 s | 1.85 s | 1.000 |
| business_days | Rust, is_business_day | 781 ns | 767 ns | 0.982 |
| business_days | Rust, year | 115 µs | 114 µs | 0.996 |
| business_days | Rust, add_20 | 15 µs | 15 µs | 1.002 |
| single | Python, workclock | 3.52 µs | 3.57 µs | 1.016 |
| single | Python, workclock.compat | 6.49 µs | 6.6 µs | 1.017 |
| single | Python, businesstimedelta | 150 µs | 147 µs | 0.978 |
| single | Python, stdlib | 3.5 µs | 3.54 µs | 1.009 |
| single | Python, workclock.compat, python-holidays | 6.62 µs | 6.68 µs | 1.008 |
| single | Python, businesstimedelta, python-holidays | 173 µs | 174 µs | 1.007 |
| year | Python, workclock | 81.2 µs | 82.8 µs | 1.020 |
| year | Python, workclock.compat | 84.4 µs | 85.9 µs | 1.017 |
| year | Python, businesstimedelta | 47.1 ms | 46.5 ms | 0.987 |
| year | Python, stdlib | 618 µs | 604 µs | 0.978 |
| batch | Python, workclock | 4.24 s | 4.23 s | 0.997 |
| batch | Python, workclock.compat | 7.98 s | 7.9 s | 0.990 |
| batch | Python, stdlib | 9.31 s | 9.17 s | 0.985 |
| batch | Python, workclock between_many | 3.18 s | 3.21 s | 1.009 |
| batch | Python, workclock between_many, NumPy | 2.05 s | 2.07 s | 1.010 |
| single | JavaScript | 1.96 µs | 2.07 µs | 1.054 |
| single | JavaScript, stdlib | 9.6 µs | 9.69 µs | 1.010 |
| year | JavaScript | 109 µs | 112 µs | 1.024 |
| year | JavaScript, stdlib | 1.78 ms | 1.81 ms | 1.016 |
| batch | JavaScript, between in a loop | 3.06 s | 3.09 s | 1.009 |
| batch | JavaScript, betweenMany, Dates | 3.06 s | 3.07 s | 1.002 |
| batch | JavaScript, betweenMany, Float64Array | 2.62 s | 2.65 s | 1.009 |
| batch | JavaScript, stdlib | 37.8 s | 37.4 s | 0.989 |

### New operations

The same run, release candidate only.

| Case | Implementation | RC median |
|---|---|---:|
| changes | Rust, status_open | 4.53 µs |
| changes | Rust, status_closed | 3.53 µs |
| changes | Rust, next_change_open | 3.53 µs |
| changes | Rust, next_change_closed | 2.51 µs |
| changes | Rust, previous_change_open | 4.01 µs |
| changes | Rust, previous_change_closed | 3.55 µs |
| holiday_expansion | Rust, one_year | 2.07 µs |
| holiday_expansion | Rust, thirty_years | 24.5 µs |
| combinations | Rust, intersection | 3.55 µs |
| combinations | Rust, union | 3.53 µs |
| combinations | Rust, difference | 3.49 µs |

### Drop-in adapter overhead

JavaScript, from a separate run on RC1. Each adapter call is set
against the direct workclock call that gives the same answer.

| Detail | |
|---|---|
| Date | 2026-12-20 |
| Run | [50639422327](https://github.com/Karthik-beta/workclock/actions/runs/50639422327) |
| Commit | [`d783c1c`](https://github.com/Karthik-beta/workclock/commit/d783c1cd8387c24ec786ad94f3d9a4052d078e1d), tag v0.5.0-rc.1 |
| Runner | GitHub-hosted ubuntu-26.04, image 20261214.36.1 |
| Node.js | v26.15.0 |

| Operation | Call | Median | p95 | Samples | vs direct |
|---|---|---:|---:|---:|---:|
| add business time | direct | 1.02 µs | 1.14 µs | 1810373 | 1× |
| add business time | Day.js | 3.32 µs | 3.94 µs | 579846 | 3.3× |
| add business day | direct | 632 ns | 676 ns | 3072223 | 1× |
| add business day | Day.js | 5.85 µs | 6.95 µs | 324782 | 9.3× |
| add business day | Moment | 14.7 µs | 16.6 µs | 129649 | 23× |

### C ABI overhead

`between` through `workclock_call`, including JSON decoding, the response and
`workclock_buffer_free`, against `Schedule::between` in Rust. Each row
summarizes 21 batch averages of 10,000 calls.

| Detail | |
|---|---|
| Date | 2026-12-19 |
| Run | [50512498568](https://github.com/Karthik-beta/workclock/actions/runs/50512498568) |
| Commit | [`82c0d00`](https://github.com/Karthik-beta/workclock/commit/82c0d00c9212ae4dded7adf7a480a4114aeb5967) |
| Runner | GitHub-hosted ubuntu-24.04, image 20261129.29.1 |
| CPU | AMD EPYC 9V74 80-Core Processor |
| Rust | rustc 1.100.1 (20ddd0171 2026-11-25) |
| C compiler | gcc 13.3.0 |

| Path | Min | Median | p95 |
|---|---:|---:|---:|
| C ABI, JSON and buffer free | 814 ns | 817 ns | 821 ns |
| Rust, typed | 146 ns | 148 ns | 151 ns |
