# SPDX-FileCopyrightText: 2026 Karthik P
# SPDX-License-Identifier: MIT

"""Compare the benchmark outputs from the two pinned release checkouts."""

import subprocess
import sys
from pathlib import Path

from report import RUST_CASES, Row, duration, javascript, machine, python, rust

BUSINESS_DAYS = {
    "business_days": [
        "business_days/is_business_day",
        "business_days/year",
        "business_days/add_20",
    ]
}
BASELINE_CASES = {case: RUST_CASES[case] for case in ("single", "year", "batch")}


def read_rows(
    checkout: Path, cases: dict[str, list[str]]
) -> dict[tuple[str, str], Row]:
    rows = (
        rust(checkout, cases | BUSINESS_DAYS)
        + python(checkout / "python.json")
        + javascript(checkout / "js.json")
    )
    return {(r.case, r.implementation): r for r in rows}


def comparison(baseline: Path, candidate: Path) -> str:
    before = read_rows(baseline, BASELINE_CASES)
    after = read_rows(candidate, RUST_CASES)
    lines = [
        "# v0.4.1 to v0.5.0-rc.1 benchmark comparison",
        "",
        "| Run detail | |",
        "|---|---|",
    ]
    for checkout in (baseline, candidate):
        revision = subprocess.check_output(
            ["git", "-C", str(checkout), "rev-parse", "HEAD"], text=True
        ).strip()
        lines.append(f"| {checkout.name} | `{revision}` |")
    lines += [f"| {k} | {v} |" for k, v in machine()]
    lines += [
        "",
        "Ratios divide the RC median by the v0.4.1 median. Above 1.000 is slower.",
        "The hosted runner's timing variation can affect small differences.",
        "",
        "## Shared cases",
        "",
        "| Case | Implementation | v0.4.1 median | RC median | RC / v0.4.1 |",
        "|---|---|---:|---:|---:|",
    ]
    for key, old in before.items():
        new = after[key]
        lines.append(
            f"| {old.case} | {old.implementation} | {duration(old.median)} "
            f"| {duration(new.median)} | {new.median / old.median:.3f} |"
        )
    lines += [
        "",
        "## RC-only cases",
        "",
        "| Case | Implementation | RC median |",
        "|---|---|---:|",
    ]
    for key, new in after.items():
        if key not in before:
            lines.append(
                f"| {new.case} | {new.implementation} | {duration(new.median)} |"
            )
    return "\n".join(lines) + "\n"


if __name__ == "__main__":
    baseline, candidate = map(Path, sys.argv[1:])
    sys.stdout.reconfigure(encoding="utf-8")  # type: ignore[union-attr]
    print(comparison(baseline, candidate), end="")
