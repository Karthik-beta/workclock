# Upstream bug study

`cases.json` lists business-time defects reported against other libraries, one
entry per distinct defect. Sources are the reports linked from
[docs/upstream-regressions.md](../docs/upstream-regressions.md). `fixtures`
names cases in `tests/fixtures/design_examples.json`.

Verdicts:

- `bug`: the latest release still gives the wrong result.
- `fixed since`: the latest release gives the expected result.
- `documented choice`: the maintainer or the documentation states the behavior.
- `not retested`: nobody has run it on the latest release for this study. A
  `note` records a fix the maintainer reported.

Reports with no reproducible example are left out: dayjs-business-time #7,
moment-business-days #98, luxon-business-days #70 and business-duration #10.

## Rerun

The Python cases run against businesstimedelta 1.0.1 and business-duration 0.68
and take a few minutes. From the repository root:

```sh
uv run --no-project --python 3.13 --with businesstimedelta==1.0.1 \
  --with business-duration==0.68 --with holidays --with pandas \
  python study/run_python.py
python3 study/report.py
python3 .github/scripts/study_test.py
```

The runner writes `results_python.json`, with the versions it ran. Do not edit
that file by hand. A probe with no result after 60 seconds is recorded as such.
`report.py` turns it and `cases.json` into [RESULTS.md](RESULTS.md).
