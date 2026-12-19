# SPDX-FileCopyrightText: 2026 Karthik P
# SPDX-License-Identifier: MIT

"""Export the shared fixture and check byte-identical replay transcripts."""

import argparse
import json
import shutil
from datetime import UTC, datetime
from itertools import zip_longest
from pathlib import Path
from typing import Any

HERE = Path(__file__).parent


def json_line(record: object) -> bytes:
    return (json.dumps(record, sort_keys=True, separators=(",", ":")) + "\n").encode()


def utc(value: str | None) -> str | None:
    if value is None:
        return None
    stamp = datetime.fromisoformat(value).astimezone(UTC)
    return stamp.isoformat(timespec="milliseconds").replace("+00:00", "Z")


def normalize(result: dict[str, Any]) -> dict[str, Any]:
    if "instant" in result:
        return {**result, "instant": utc(result["instant"])}
    if "period" in result:
        return {**result, "period": [utc(stamp) for stamp in result["period"]]}
    if "periods" in result:
        return {**result, "periods": [[utc(a), utc(b)] for a, b in result["periods"]]}
    if "status" in result:
        status = result["status"]
        return {**result, "status": {**status, "change": utc(status["change"])}}
    if "change" in result:
        return {**result, "change": utc(result["change"])}
    return result


def flatten(directory: Path) -> None:
    fixture = json.loads((HERE / "design_examples.json").read_text(encoding="utf-8"))

    def schedule_node(name: str) -> dict[str, Any]:
        if name in fixture["combined_schedules"]:
            left, operator, right = fixture["combined_schedules"][name]
            return {
                "type": "combined",
                "op": operator,
                "left": schedule_node(left),
                "right": schedule_node(right),
            }
        return {"type": "rules", **fixture["schedules"][name]}

    directory.mkdir(parents=True, exist_ok=True)
    with (directory / "workclock-conformance.jsonl").open("wb") as stream:
        for case in fixture["cases"] + fixture["combinations"]:
            fields = dict(case)
            fields.pop("upstream_issue", None)
            schedule = schedule_node(fields.pop("schedule"))
            record = {
                "id": fields.pop("id"),
                "schedule": {"spec": 1, "schedule": schedule},
                "op": fields.pop("op"),
                "expected": normalize(fields.pop("expect")),
                "input": fields,
            }
            stream.write(json_line(record))
        for case in fixture["expansions"]:
            fields = dict(case)
            fields.pop("upstream_issue", None)
            record = {
                "id": fields.pop("id"),
                "schedule": None,
                "op": "expand_holidays",
                "expected": fields.pop("expect"),
                "input": fields,
            }
            stream.write(json_line(record))
    shutil.copyfile(HERE / "conformance.md", directory / "workclock-conformance.md")


def check(stream: Path, transcripts: list[Path], count: int | None) -> None:
    records = stream.read_bytes().splitlines(keepends=True)
    if not records or (count is not None and len(records) != count):
        required = count if count is not None else "at least one"
        raise SystemExit(f"{stream}: expected {required} case(s), got {len(records)}")
    expected = []
    ids = set()
    for line in records:
        record = json.loads(line)
        if record["id"] in ids:
            raise SystemExit(f"{stream}: duplicate case {record['id']}")
        ids.add(record["id"])
        expected.append(json_line({"id": record["id"], "result": record["expected"]}))
    for path in transcripts:
        actual = path.read_bytes().splitlines(keepends=True)
        for index, (want, got) in enumerate(zip_longest(expected, actual)):
            if want != got:
                case = (
                    records[index].decode().rstrip()
                    if index < len(records)
                    else "<extra row>"
                )
                raise SystemExit(
                    f"{path}:{index + 1}: transcript differs\n"
                    f"case: {case}\nexpected bytes: {want!r}\nactual bytes:   {got!r}"
                )
    print(
        f"{len(transcripts)} transcripts match all {len(records)} cases byte for byte."
    )


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    commands = parser.add_subparsers(dest="command", required=True)
    export = commands.add_parser("flatten")
    export.add_argument("directory", type=Path)
    compare = commands.add_parser("check")
    compare.add_argument("stream", type=Path)
    compare.add_argument("transcripts", type=Path, nargs="+")
    compare.add_argument("--count", type=int)
    args = parser.parse_args()
    if args.command == "flatten":
        flatten(args.directory)
    else:
        check(args.stream, args.transcripts, args.count)


if __name__ == "__main__":
    main()
