#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Karthik P
# SPDX-License-Identifier: MIT
"""Check contract_check.py against this tree and against broken copies of it.

Run from anywhere: python3 .github/scripts/contract_check_test.py
"""

import json
import shutil
import sys
import tempfile
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent))
from contract_check import BASELINE, FFI, ROOT, problems, surface

ABI = f"{FFI}/abi.rs"
REQUEST = f"{FFI}/request.rs"
DOCUMENT = f"{FFI}/document.rs"
SCHEMA = "spec/schedule-v1.schema.json"
FIXTURE = "tests/fixtures/design_examples.json"

# (file, old text, new text, words the report must hold)
BROKEN = [
    (ABI, "fn workclock_buffer_free", "fn workclock_free", "buffer_free: removed"),
    (ABI, "    len: usize,\n    out:", "    len: u32,\n    out:", "_new: changed"),
    (ABI, "-> u32 {\n    1\n}", "-> u32 {\n    2\n}", "ABI version"),
    (REQUEST, 'Self("unknown_zone")', 'Self("bad_zone")', "unknown_zone removed"),
    (REQUEST, 'Self("out_of_range")', 'Self("limit_exceeded")', "OutOfRange"),
    ("spec/contract-v1.md", "| `invalid_json` |", "| `bad_json` |", "documented"),
    (REQUEST, "    PreviousChange(Object<At>),\n", "", "PreviousChange: removed"),
    (REQUEST, "    t: String,\n}", "    t: String,\n    x: i64,\n}", "At.x: new"),
    (REQUEST, "    #[serde(default)]\n    roll", "    roll", "roll: now required"),
    (
        DOCUMENT,
        "    zone: String,",
        "    zone: String,\n    name: String,",
        ".name: new",
    ),
    (DOCUMENT, "        op: Operator,\n", "", "op: field removed"),
    (DOCUMENT, "    Minus,\n", "", "Operator::Minus: removed"),
    (DOCUMENT, "MAX_RULES: usize = 128", "MAX_RULES: usize = 64", "MAX_RULES"),
    (SCHEMA, '["spec", "schedule"]', '["spec", "schedule", "x"]', "now required"),
    (SCHEMA, '"intersect", "union", "minus"', '"intersect", "union"', "minus removed"),
    (SCHEMA, '"maximum": 100 }', '"maximum": 50 }', "narrowed"),
    (SCHEMA, '"zone": { "type": "string" },', "", "zone: removed"),
    (FIXTURE, '"seconds": ', '"seconds": 1', "shared fixture case"),
]

# Changes that only add, or only accept more.
NEW_FUNCTION = """#[unsafe(no_mangle)]
pub extern "C" fn workclock_new_thing() -> u32 {
    0
}

"""
NEW_CASE = (
    '{"id": "new", "schedule": "mf_9_17", "op": "build", "expect": {"built": true}},'
)
ADDED = [
    (
        ABI,
        "/// Releases a JSON result.",
        NEW_FUNCTION + "/// Releases a JSON result.",
    ),
    (
        REQUEST,
        "    PreviousChange(Object<At>),\n",
        "    PreviousChange(Object<At>),\n    Later(Object<At>),\n",
    ),
    (REQUEST, "    t: String,\n}", "    t: String,\n    x: Option<i64>,\n}"),
    (DOCUMENT, "MAX_RULES: usize = 128", "MAX_RULES: usize = 256"),
    (
        SCHEMA,
        '"zone": { "type": "string" },',
        '"zone": { "type": "string" },\n"name": { "type": "string" },',
    ),
    (SCHEMA, '"intersect", "union", "minus"', '"intersect", "union", "minus", "xor"'),
    (
        FIXTURE,
        '"cases": [',
        f'"cases": [\n{NEW_CASE}',
    ),
]


def changed(path: str, old: str, new: str) -> list[str]:
    """Report the problems of a copy of the tree with one edit."""
    with tempfile.TemporaryDirectory() as scratch:
        root = Path(scratch)
        shutil.copytree(ROOT / FFI, root / FFI)
        for file in [SCHEMA, FIXTURE, "spec/contract-v1.md"]:
            (root / file).parent.mkdir(parents=True, exist_ok=True)
            shutil.copyfile(ROOT / file, root / file)
        for file in ["conformance.py", "conformance.md"]:
            shutil.copyfile(
                ROOT / "tests/fixtures" / file, root / "tests/fixtures" / file
            )
        text = (root / path).read_text(encoding="utf-8")
        assert old in text, (path, old)
        (root / path).write_text(text.replace(old, new, 1), encoding="utf-8")
        return problems(baseline, surface(root))


baseline = json.loads((ROOT / BASELINE).read_text(encoding="utf-8"))
current = surface(ROOT)
assert problems(baseline, current) == [], problems(baseline, current)
# The patterns still find everything.
assert len(current["functions"]) == 5, current["functions"]
assert current["error_codes"] == current["documented_codes"]
assert {"Document", "Node", "Request", "Recurring", "Easter"} <= set(current["inputs"])

for path, old, new, words in BROKEN:
    found = changed(path, old, new)
    assert any(words in line for line in found), (words, found)

for path, old, new in ADDED:
    found = changed(path, old, new)
    assert found == [], (new, found)

print(
    f"contract_check.py catches {len(BROKEN)} breaks and passes {len(ADDED)} additions."
)
