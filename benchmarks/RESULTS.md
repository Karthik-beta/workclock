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

Measured on 2026-12-19 and 2026-12-20, before the 0.5.0 release. The tables
above are from 2026-10-26. Rust times in the next two tables are Criterion's
point estimate, not the median used above. The logs of these two runs do not
print the CPU or memory.

### v0.4.1 comparison

| Detail | |
|---|---|
| Date | 2026-12-19 |
| Run | [50511045458](https://github.com/Karthik-beta/workclock/actions/runs/50511045458) |
| v0.4.1 | [`68bb66f`](https://github.com/Karthik-beta/workclock/commit/68bb66f81789f3e06eae27ec6490f4853acf51b3) |
| Release candidate | [`d45e92e`](https://github.com/Karthik-beta/workclock/commit/d45e92ee987b03715e292c3d517a9237d25aa1a2), the RC1 preparation commit |
| Runner | GitHub-hosted ubuntu-26.04, image 20261214.36.1 |
| Rust | rustc 1.100.1 (20ddd0171 2026-11-25) |
| Python | 3.15.3 |
| Node.js | v26.15.0 |

Ratios divide the RC time by the v0.4.1 time. Above 1.000 is slower.

| Case | Implementation | v0.4.1 | RC | RC / v0.4.1 |
|---|---|---:|---:|---:|
| single | Rust | 1.09 µs | 1.09 µs | 1.001 |
| year | Rust | 75.5 µs | 75.4 µs | 0.999 |
| batch | Rust | 1.77 s | 1.76 s | 0.997 |
| business_days | Rust, is_business_day | 784 ns | 774 ns | 0.988 |
| business_days | Rust, year | 110 µs | 109 µs | 0.992 |
| business_days | Rust, add_20 | 14.7 µs | 14.6 µs | 0.991 |
| batch | Python, workclock | 3.84 s | 3.82 s | 0.996 |
| batch | Python, workclock.compat | 6.4 s | 6.38 s | 0.997 |
| batch | Python, stdlib | 7.72 s | 7.67 s | 0.993 |
| single | Python, stdlib | 2.92 µs | 2.88 µs | 0.990 |
| single | Python, workclock | 3.2 µs | 3.21 µs | 1.000 |
| single | Python, workclock.compat | 5.28 µs | 5.24 µs | 0.992 |
| single_python_holidays | Python, compat | 5.3 µs | 5.27 µs | 0.994 |
| single | Python, businesstimedelta | 121 µs | 121 µs | 0.997 |
| single_python_holidays | Python, btd | 145 µs | 144 µs | 0.994 |
| year | Python, workclock | 78.4 µs | 78.1 µs | 0.996 |
| year | Python, workclock.compat | 80.9 µs | 80.5 µs | 0.995 |
| year | Python, stdlib | 509 µs | 507 µs | 0.997 |
| year | Python, businesstimedelta | 39 ms | 37.2 ms | 0.954 |
| single | JavaScript | 1.81 µs | 1.83 µs | 1.011 |
| single | JavaScript, stdlib | 7.23 µs | 7.16 µs | 0.990 |
| year | JavaScript | 93.2 µs | 92.8 µs | 0.996 |
| year | JavaScript, stdlib | 1.38 ms | 1.37 ms | 0.990 |
| batch | JavaScript, between in a loop | 2.64 s | 2.64 s | 1.002 |
| batch | JavaScript, betweenMany, Dates | 2.59 s | 2.57 s | 0.993 |
| batch | JavaScript, betweenMany, Float64Array | 2.22 s | 2.21 s | 0.996 |
| batch | JavaScript, stdlib | 27.6 s | 27.8 s | 1.008 |

### New operations

The same run, release candidate only.

| Group | Call | Time |
|---|---|---:|
| changes | status_open | 4.51 µs |
| changes | next_change_open | 3.5 µs |
| changes | previous_change_open | 3.97 µs |
| changes | status_closed | 3.49 µs |
| changes | next_change_closed | 2.48 µs |
| changes | previous_change_closed | 3.51 µs |
| holiday_expansion | one_year | 1.73 µs |
| holiday_expansion | thirty_years | 21.5 µs |
| combinations | intersection | 3.39 µs |
| combinations | union | 3.43 µs |
| combinations | difference | 3.34 µs |

### Drop-in adapter overhead

JavaScript, from a later run than the comparison. Each adapter call is set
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
