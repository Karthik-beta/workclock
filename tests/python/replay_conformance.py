# SPDX-FileCopyrightText: 2026 Karthik P
# SPDX-License-Identifier: MIT

import json
import sys
from datetime import UTC, date, datetime, timedelta
from pathlib import Path
from typing import Any

from support.expansion import build_holiday_rules
from support.fixture import ScheduleSpec, parse_op
from support.operations import run
from support.typed import build
from workclock import CombinedSchedule, Schedule

RESULT_KEYS = {
    "add": "instant",
    "sub": "instant",
    "next_period": "period",
    "previous_period": "period",
    "is_working": "working",
    "next_change": "change",
    "previous_change": "change",
    "periods": "periods",
    "hours_on": "periods",
    "is_business_day": "business_day",
    "business_days": "count",
    "add_business_days": "date",
    "business_date_of": "date",
}


def schedule(node: dict[str, Any]) -> Schedule | CombinedSchedule:
    if node["type"] == "rules":
        return build(ScheduleSpec.from_json(node))
    assert node["type"] == "combined", node["type"]
    op = node["op"]
    a, b = schedule(node["left"]), schedule(node["right"])
    if op == "intersect":
        return a & b
    if op == "union":
        return a | b
    if op == "minus":
        return a - b
    raise ValueError(f"unknown operator {op!r}")


def serialize(value: object) -> object:
    if isinstance(value, datetime):
        return (
            value.astimezone(UTC)
            .isoformat(timespec="milliseconds")
            .replace("+00:00", "Z")
        )
    if isinstance(value, date):
        return value.isoformat()
    if isinstance(value, (tuple, list)):
        return [serialize(item) for item in value]
    return value


def worked(value: timedelta) -> dict[str, object]:
    """Seconds and nanoseconds, neither with the opposite sign of ``value``."""
    sign = -1 if value < timedelta(0) else 1
    seconds, rest = divmod(abs(value), timedelta(seconds=1))
    result: dict[str, object] = {"seconds": sign * seconds}
    if rest:
        result["nanoseconds"] = sign * rest.microseconds * 1000
    return result


def replay(record: dict[str, Any]) -> dict[str, object]:
    op = record["op"]
    inputs = record["input"]
    if op == "expand_holidays":
        first, last = inputs["years"]
        try:
            rules = build_holiday_rules(inputs)
        except ValueError as error:
            if not str(error).startswith("invalid holiday rule: "):
                raise
            return {"error": "invalid_holiday_rule"}
        dates = rules.expand(range(first, last + 1)).dates
        return {"dates": [day.isoformat() for day in sorted(dates)]}
    document = record["schedule"]
    if document["spec"] != 1:
        raise ValueError(f"unsupported schedule spec {document['spec']!r}")
    actual = run(lambda: schedule(document["schedule"]), parse_op({**inputs, "op": op}))
    if isinstance(actual, str):
        return {"error": actual}
    if op == "build":
        return {"built": True}
    if op == "status":
        assert isinstance(actual, tuple), actual
        is_open, change = actual
        return {"status": {"is_open": is_open, "change": serialize(change)}}
    if op == "between":
        assert isinstance(actual, timedelta), actual
        return worked(actual)
    return {RESULT_KEYS[op]: serialize(actual)}


def main(source: Path, target: Path) -> None:
    with (
        source.open(encoding="utf-8") as stream,
        target.open("w", encoding="utf-8", newline="\n") as transcript,
    ):
        for line in stream:
            record = json.loads(line)
            try:
                actual = replay(record)
            except Exception as error:
                error.add_note(f"Conformance case: {line.rstrip()}")
                raise
            result = {"id": record["id"], "result": actual}
            transcript.write(json.dumps(result, sort_keys=True, separators=(",", ":")))
            transcript.write("\n")


if __name__ == "__main__":
    main(Path(sys.argv[1]), Path(sys.argv[2]))
