#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Karthik P
# SPDX-License-Identifier: MIT
"""Fails when cargo-mutants missed a mutant docs/mutants-equivalent.md does not list.

The release gate of ADR 0017. Mutants are compared without their line and
column, so an edit elsewhere in a file does not move them off the list; a
mutant that appears twice in one function is listed twice. Run from the
repository root with the mutants.out directory of every shard:
python3 .github/scripts/mutants-gate.py shards/*
"""

import re
import sys
from collections import Counter
from pathlib import Path


def key(name: str) -> str:
    """Return a mutant's name without its line and column."""
    return re.sub(r":\d+:\d+: ", ": ", name.strip(), count=1)


text = Path("docs/mutants-equivalent.md").read_text(encoding="utf-8")
listed = Counter(key(line) for line in text.splitlines() if line.startswith("crates/"))
# A shard without missed.txt did not finish, so the gate fails on it.
missed = Counter(
    key(line)
    for shard in sys.argv[1:]
    for line in (Path(shard) / "missed.txt").read_text(encoding="utf-8").splitlines()
    if line.strip()
)
if not sys.argv[1:]:
    sys.exit("no shard directories given")
for name in sorted((listed - missed).elements()):
    print(f"listed but no longer missed, remove it: {name}")
new = sorted((missed - listed).elements())
for name in new:
    print(f"::error::missed mutant not in docs/mutants-equivalent.md: {name}")
print(f"{sum(missed.values())} missed, {len(new)} not listed")
sys.exit(1 if new else 0)
