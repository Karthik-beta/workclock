#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Karthik P
# SPDX-License-Identifier: MIT
"""Fails when an OpenSSF Scorecard check scores below its baseline.

Usage: scorecard-ratchet.py RESULTS_JSON

The baseline, .github/scorecard-baseline.json, only moves up: when a check
scores higher, raise its baseline in a pull request so the gain is kept.
"""

import json
import sys
from pathlib import Path

results = json.loads(Path(sys.argv[1]).read_text(encoding="utf-8"))
baseline = json.loads(
    Path(".github/scorecard-baseline.json").read_text(encoding="utf-8")
)
scores = {check["name"]: check["score"] for check in results["checks"]}

failed = False
for name, floor in sorted(baseline.items()):
    score = scores.get(name)
    if score is None or score < floor:
        if score is None:
            reason = "missing"
        elif score < 0:
            reason = f"{score} (inconclusive)"
        else:
            reason = str(score)
        print(f"::error::Scorecard {name}: {reason}, baseline {floor}")
        failed = True
    elif score > floor:
        print(
            f"::notice::Scorecard {name}: {score}, above baseline {floor};"
            " raise the baseline"
        )
for name in sorted(scores.keys() - baseline.keys()):
    print(f"::notice::Scorecard {name}: {scores[name]}, not in the baseline; add it")
print(f"Scorecard aggregate: {results.get('score')}")
sys.exit(1 if failed else 0)
