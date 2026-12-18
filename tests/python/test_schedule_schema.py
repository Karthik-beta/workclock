# SPDX-FileCopyrightText: 2026 Karthik P
# SPDX-License-Identifier: MIT

"""Validate the shared fixture against the public schedule schema."""

import json
from pathlib import Path

from jsonschema import Draft202012Validator

ROOT = Path(__file__).parents[2]
FIXTURE_PATH = ROOT / "tests" / "fixtures" / "design_examples.json"
SCHEMA_PATH = ROOT / "spec" / "schedule-v1.schema.json"


def test_schedule_schema_covers_the_shared_fixture() -> None:
    schema = json.loads(SCHEMA_PATH.read_text(encoding="utf-8"))
    Draft202012Validator.check_schema(schema)
    validator = Draft202012Validator(schema)
    fixture = json.loads(FIXTURE_PATH.read_text(encoding="utf-8"))
    schedules = fixture["schedules"]
    combinations = fixture["combined_schedules"]

    def node(name: str) -> dict[str, object]:
        if name in schedules:
            return {"type": "rules", **schedules[name]}
        left, op, right = combinations[name]
        return {"type": "combined", "left": node(left), "op": op, "right": node(right)}

    for name in schedules.keys() | combinations.keys():
        assert validator.is_valid({"spec": 1, "schedule": node(name)}), name
    for entry in fixture["expansions"]:
        if "dates" in entry["expect"]:
            group = {
                k: v
                for k, v in entry.items()
                if k not in ("expect", "id", "upstream_issue")
            }
            schedule = {**node("mf_9_17"), "holiday_rules": [group]}
            assert validator.is_valid({"spec": 1, "schedule": schedule}), entry["id"]


def test_schedule_schema_rejects_fields_from_a_different_rule_variant() -> None:
    schema = json.loads(SCHEMA_PATH.read_text(encoding="utf-8"))
    validator = Draft202012Validator(schema)
    schedule = {
        "type": "rules",
        "zone": "UTC",
        "holiday_rules": [
            {
                "years": [2026, 2026],
                "holidays": [{"type": "fixed", "month": 1, "day": 1, "offset": 0}],
            }
        ],
    }
    assert not validator.is_valid({"spec": 1, "schedule": schedule})
