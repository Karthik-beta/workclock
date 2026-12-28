#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Karthik P
# SPDX-License-Identifier: MIT
"""Checks answers.py without building the engine.

Run from the repository root: python3 .github/scripts/answers_test.py
"""

import hashlib
import json
import re
import sys
from collections import Counter
from datetime import datetime
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent))
from answers import (
    BACK,
    CASES,
    CAUSES,
    CLOSED,
    ENDS,
    EXAMPLES,
    EXPANSION,
    LIMIT,
    ORDINARY,
    PANIC,
    Case,
    cases,
    cause,
    compact,
    compare,
    declared,
    describe,
    judge,
    markdown,
    stamp,
)

COUNT = 10_000
some = list(cases(COUNT))
assert len(some) == COUNT
assert CASES >= 300_000


def digest(asked: list[Case]) -> str:
    """Return a hash of the cases."""
    text = "\n".join(
        compact([case.schedule and case.schedule.text, case.op, case.input])
        for case in asked
    )
    return hashlib.sha256(text.encode()).hexdigest()


# The numbers of the cases stay valid, on every system.
assert digest(some) == digest(list(cases(COUNT)))

# Every operation of the C ABI is asked about.
request = Path("crates/workclock-ffi/src/request.rs").read_text(encoding="utf-8")
names = re.findall(r"^    (\w+)\(Object<", request, re.MULTILINE)
known = {re.sub(r"(?<!^)(?=[A-Z])", "_", name).lower() for name in names}
assert known
assert {case.op for case in some} == known | {"build"}

# Every cause has cases, and those about the edges of the range and the clocks
# keep their share. The answers are not known here, which only moves a few.
shares = Counter(cause(case, "") for case in some)
assert set(shares) == set(CAUSES), set(CAUSES) - set(shares)
assert min(shares.values()) >= COUNT // 200, shares
assert shares[ENDS] >= COUNT // 25
assert shares[BACK] >= COUNT // 20
assert shares[CLOSED] >= COUNT // 50

assert stamp(datetime(1, 1, 2, 3)) == "-009999-01-02T03:00:00Z"
assert stamp(datetime(2, 1, 2, 3)) == "-009998-01-02T03:00:00Z"
assert stamp(datetime(2024, 1, 2, 3, 0, 0, 1000)) == "2024-01-02T03:00:00.001Z"

RULES = {"type": "rules", "zone": "Europe/London", "holidays": []}
RULES |= {"workdays": [{"start": "09:00", "end": "17:00", "days": ["sun", "mon"]}]}
OFFICE = describe(RULES)


def add(t: str) -> Case:
    """Return a case about the office."""
    return Case(OFFICE, "add", {"t": t, "seconds": 3600})


# A change is counted under the days that its input and its answer touch.
IN_JUNE = [add(f"2024-06-{day:02}T10:00:00Z") for day in range(1, 31)]
IN_OCTOBER = [add(f"2024-10-{day:02}T10:00:00Z") for day in (26, 27)]
asked = IN_JUNE + IN_OCTOBER
old = [compact({"instant": case.input["t"]}) for case in IN_JUNE]
old += ['{"instant":"2024-10-27T11:00:00Z"}'] * 2
same = compare(asked, old, list(old))
assert (same["status"], same["changed"], same["cases"]) == ("unchanged", 0, 32)
assert same["summary"] == "0 of 32 answers changed"
assert same["examples"] == []

new = [*old[:30], '{"instant":"2024-10-27T12:00:00Z"}', '{"error":"out_of_range"}']
found = compare(asked, old, new)
assert found["summary"] == f"2 of 32 answers changed, all {BACK}"
assert found["operations"] == {"add": 2}
# An error counts as an answer.
assert found["examples"][1]["new"] == '{"error":"out_of_range"}'
assert json.loads(found["examples"][0]["case"])["input"] == IN_OCTOBER[0].input

# Examples come from every cause, and there are few of them.
found = compare(asked, old, ["{}"] * 32)
assert found["changed"] == 32
assert found["summary"].endswith(f", 30 of them {ORDINARY}")
assert len(found["examples"]) == EXAMPLES
assert {example["cause"] for example in found["examples"]} == {ORDINARY, BACK}

# An input that reaches the work limit is counted and not shown.
found = compare(asked, old, [LIMIT, *old[1:]])
assert (found["changed"], found["examples"]) == (1, [])
assert "work limit" in found["notes"][0]
assert "panics on 1 case" in compare(asked, old, [PANIC, *old[1:]])["notes"][0]

# A refused request is never an unchanged answer, even if both versions refuse.
refused = ['{"error":"invalid_json"}', *old[1:]]
found = compare(asked, refused, refused)
assert found["status"] == "not comparable"
assert found["summary"].startswith("Not comparable: a version refuses requests (add 1)")
assert found["cases"] == 31

assert cause(Case(None, "expand_holidays", {}), "{}") == EXPANSION
assert cause(add("-009999-01-02T10:00:00Z"), "{}") == ENDS

# What the job does about it.
assert declared(["- Faster.\n", "- Answers\n  change when clocks go back.\n"])
assert not declared(["- Searches are faster. The answers are the same.\n"])
assert not declared(["- Searches are faster, and no answers change.\n"])


def verdict(status: str, **more: object) -> tuple[str, str]:
    """Return the verdict and the notes."""
    facts = {"status": status, "notes": []}
    given = {"fragments": [], "subjects": [], "fork": False} | more
    return judge(facts, **given), " ".join(facts["notes"])


assert verdict("unchanged", subjects=["perf: faster", "docs: fix"]) == ("ok", "")
for subject in ("fix: a", "fix(core): a", "fix(core)!: a", "Fix: a"):
    result, note = verdict("unchanged", subjects=["docs: b", subject])
    assert result == "ok"
    assert "miss the bug" in note
for status in ("changed", "not comparable"):
    assert verdict(status)[0] == "error"
    assert verdict(status, fragments=["- Faster.\n"])[0] == "error"
    assert verdict(status, fragments=["- The answers change.\n"])[0] == "ok"
    result, note = verdict(status, fork=True)
    assert result == "notice"
    assert "maintainer adds" in note

# The answers are text that the pull request controls.
found = compare(asked, old, ["</pre>\x1b[31m<b>\n::error::", *old[1:]])
found["examples"][0]["reproduce"] = "ask"
shown = markdown(found)
assert "<b>" not in shown
assert "\x1b" not in shown
assert "\n::" not in shown
assert shown.count("</pre>") == 1

print(f"answers: {COUNT:,} cases ok")
