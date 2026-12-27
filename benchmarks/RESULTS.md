# Benchmark results

Cases and commands are in [README.md](https://github.com/Karthik-beta/workclock/blob/main/benchmarks/README.md).

| Machine | |
|---|---|
| Date | 2026-12-27 |
| Run | [52085968766](https://github.com/Karthik-beta/workclock/actions/runs/52085968766) |
| Runner | GitHub-hosted ubuntu26, image 20261214.36.1 |
| CPU | Intel(R) Xeon(R) Platinum 8370C CPU @ 2.80GHz, 4 logical cores |
| Memory | 16 GiB |
| OS | Linux-7.0.0-1024-azure-x86_64-with-glibc2.43 |
| Rust | rustc 1.101.0 (4fe83d837 2026-12-22) |
| Python | 3.15.3 |
| Node.js | v26.15.0 |

## single

| Implementation | Median | p95 | Samples | vs businesstimedelta | vs stdlib |
|---|---|---|---|---|---|
| Rust | 1.22 µs | 1.23 µs | 100 | 140× | |
| JavaScript | 2.2 µs | 2.31 µs | 894627 | 76× | 4.6× |
| Python, stdlib | 3.91 µs | 4 µs | 38222 | 43× | 1× |
| Python, workclock | 3.94 µs | 4.1 µs | 41146 | 42× | 0.99× |
| Python, workclock.compat | 6.84 µs | 7.09 µs | 7139 | 24× | 0.57× |
| Python, workclock.compat, python-holidays | 6.97 µs | 42.6 µs | 855 | 24× | 0.56× |
| JavaScript, stdlib | 10 µs | 11.1 µs | 159820 | 17× | 1× |
| Python, businesstimedelta | 166 µs | 174 µs | 3623 | 1× | 0.023× |
| Python, businesstimedelta, python-holidays | 191 µs | 207 µs | 2057 | 0.87× | 0.02× |

## year

| Implementation | Median | p95 | Samples | vs businesstimedelta | vs stdlib |
|---|---|---|---|---|---|
| Rust | 85 µs | 86.1 µs | 100 | 610× | |
| Python, workclock | 86.8 µs | 92.2 µs | 6561 | 600× | 8.2× |
| Python, workclock.compat | 89.8 µs | 96 µs | 3941 | 580× | 8× |
| JavaScript | 111 µs | 118 µs | 17810 | 470× | 17× |
| Python, stdlib | 715 µs | 734 µs | 1347 | 73× | 1× |
| JavaScript, stdlib | 1.94 ms | 1.99 ms | 802 | 27× | 1× |
| Python, businesstimedelta | 52.3 ms | 52.5 ms | 20 | 1× | 0.014× |

## batch

| Implementation | Median | p95 | Samples | vs businesstimedelta | vs stdlib |
|---|---|---|---|---|---|
| Rust | 1.98 s | 1.98 s | 10 | 300× | |
| Python, workclock between_many, NumPy | 2.14 s | 2.14 s | 5 | 280× | 4.9× |
| JavaScript, betweenMany, Float64Array | 2.66 s | 2.68 s | 5 | 220× | 14× |
| JavaScript, betweenMany, Dates | 3.14 s | 3.15 s | 5 | 190× | 12× |
| JavaScript, between in a loop | 3.21 s | 3.24 s | 5 | 190× | 12× |
| Python, workclock between_many | 3.47 s | 3.48 s | 5 | 170× | 3× |
| Python, workclock | 4.61 s | 4.62 s | 3 | 130× | 2.3× |
| Python, workclock.compat | 7.98 s | 8.07 s | 3 | 74× | 1.3× |
| Python, stdlib | 10.4 s | 10.4 s | 3 | 57× | 1× |
| JavaScript, stdlib | 38.3 s | 38.8 s | 5 | 15× | 1× |
| Python, businesstimedelta | 9.9 min | 9.9 min | 1 | 1× | 0.018× |

## changes

| Implementation | Median | p95 | Samples |
|---|---|---|---|
| Rust, next_change_closed | 2.76 µs | 2.79 µs | 100 |
| Rust, next_change_open | 3.85 µs | 3.89 µs | 100 |
| Rust, previous_change_closed | 3.88 µs | 3.91 µs | 100 |
| Rust, status_closed | 4.2 µs | 4.23 µs | 100 |
| Rust, previous_change_open | 4.37 µs | 4.4 µs | 100 |
| Rust, status_open | 5.3 µs | 5.32 µs | 100 |

## holiday_expansion

| Implementation | Median | p95 | Samples |
|---|---|---|---|
| Rust, one_year | 2.06 µs | 2.1 µs | 100 |
| Rust, thirty_years | 22.8 µs | 23.6 µs | 100 |

## combinations

| Implementation | Median | p95 | Samples |
|---|---|---|---|
| Rust, union | 3.79 µs | 3.8 µs | 100 |
| Rust, intersection | 3.79 µs | 3.8 µs | 100 |
| Rust, difference | 3.79 µs | 3.83 µs | 100 |

## 0.5.0 release candidate

Measured between 2026-12-19 and 2026-12-23, before the 0.5.0 release. The
tables above are from the released 0.5.0, on another runner.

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
