#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Karthik P
# SPDX-License-Identifier: MIT
"""Checks that study/cases.json is well formed and agrees with the results.

Run from anywhere: python3 .github/scripts/study_test.py
"""

import json
import runpy
from pathlib import Path

ROOT = Path(__file__).parents[2]
FIELDS = {"id", "cause", "library", "reports", "fixtures", "verdict"}
VERDICTS = {"bug", "documented choice", "fixed since", "not retested"}


def load(path: str) -> object:
    """Read a JSON file relative to the repository root."""
    return json.loads((ROOT / path).read_text(encoding="utf-8"))


design = load("tests/fixtures/design_examples.json")
known = {
    case["id"]
    for group in ("cases", "expansions", "combinations")
    for case in design[group]
}
cases = load("study/cases.json")
by_id = {case["id"]: case for case in cases}
assert len(by_id) == len(cases), "duplicate case id"
for case in cases:
    name = case["id"]
    assert set(case) - {"note"} == FIELDS, f"{name}: wrong fields"
    assert case["verdict"] in VERDICTS, f"{name}: unknown verdict"
    assert case["reports"], f"{name}: no report"
    assert set(case["fixtures"]) <= known, f"{name}: unknown fixture id"

results = load("study/results_python.json")["results"]
for result in results:
    assert result["case"] in by_id, f"{result['case']}: result without a case"
for name in {result["case"] for result in results}:
    matches = all(r["matches"] for r in results if r["case"] == name)
    verdict = by_id[name]["verdict"]
    allowed = {"fixed since"} if matches else {"bug", "documented choice"}
    assert verdict in allowed, f"{name}: verdict {verdict!r} disagrees with results"

page = runpy.run_path(str(ROOT / "study/report.py"))["render"]()
written = (ROOT / "study/RESULTS.md").read_text(encoding="utf-8")
assert written == page, "study/RESULTS.md is stale: run python study/report.py"

print(f"study cases: {len(cases)} ok")
