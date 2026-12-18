# SPDX-FileCopyrightText: 2026 Karthik P
# SPDX-License-Identifier: MIT

"""Check and decode fixture seeds, or regenerate them with --update."""

import argparse
import json
import tomllib
from collections.abc import Iterable
from datetime import UTC, date, datetime, time
from pathlib import Path
from struct import pack

FUZZ = Path(__file__).resolve().parent
EPOCH = date(1900, 1, 1)
EPOCH_UTC = datetime.combine(EPOCH, time(), UTC)
ZONES = (
    "UTC",
    "America/New_York",
    "Europe/London",
    "Asia/Kolkata",
    "Australia/Lord_Howe",
    "Pacific/Apia",
)
WEEKDAYS = ("mon", "tue", "wed", "thu", "fri", "sat", "sun")
ROLLS = ("following", "preceding", "modified_following", "modified_preceding")
CASES = {
    "operations": ("B1", "D1", "D3", "D4", "D5", "HO1", "K3", "S1", "Z1"),
    "business_days": ("BN2", "BN8", "AD6", "RL3", "RL4", "BO3"),
}


# Arbitrary encodes integers as little-endian and uses a boolean before each
# Option value and Vec element. Field order comes from the Rust input structs.
def _vector(items: Iterable[bytes]) -> bytes:
    return b"".join(b"\x01" + item for item in items) + b"\x00"


def _zone(rule: dict) -> bytes:
    return pack("<BB", 1, ZONES.index(rule["zone"])) if "zone" in rule else b"\x00"


def _minute(text: str) -> int:
    clock = time.fromisoformat(text)
    return clock.hour * 60 + clock.minute


def _day(text: str) -> int:
    return (date.fromisoformat(text) - EPOCH).days


def _instant(text: str) -> int:
    return int((datetime.fromisoformat(text) - EPOCH_UTC).total_seconds())


def _hours(rule: dict) -> bytes:
    mask = sum(1 << WEEKDAYS.index(name) for name in rule["days"])
    return pack("<HHB", _minute(rule["start"]), _minute(rule["end"]), mask) + _zone(
        rule
    )


def _special(rule: dict) -> bytes:
    bounds = pack("<HH", _minute(rule["start"]), _minute(rule["end"]))
    return bounds + _vector(pack("<I", _day(d)) for d in rule["dates"]) + _zone(rule)


def _schedule(spec: dict) -> bytes:
    holidays = spec.get("holidays", [{"dates": []}])
    (holiday,) = holidays
    return (
        _zone(spec)
        + _vector(_hours(rule) for rule in spec["workdays"])
        + _vector(_hours(rule) for rule in spec.get("breaks", []))
        + _vector(pack("<I", _day(d)) for d in holiday["dates"])
        + _zone(holiday)
        + _vector(_special(rule) for rule in spec.get("specialdays", []))
    )


def _arguments(target: str, case: dict) -> bytes:
    if target == "operations":
        start = _instant(case["a"] if "a" in case else case["t"])
        window = _instant(case["b"]) - start if "b" in case else 0
        return pack("<Bqiq", 2, start, window, abs(case.get("seconds", 0)))

    if case["op"] == "business_date_of":
        start = _day(case["expect"]["date"])
        return pack(
            "<IbhBBqBH",
            start,
            0,
            0,
            0,
            2,
            _instant(case["t"]),
            1,
            _minute(case["cutoff"]),
        )

    start = _day(case["a"] if "a" in case else case["date"])
    span = _day(case["b"]) - start if "b" in case else 0
    roll = ROLLS.index(case.get("roll", "following"))
    return pack("<IbhBBqB", start, span, case.get("n", 0), roll, 2, start * 86400, 0)


def main() -> None:
    """Check fixture seeds and populate the working corpora."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--update", action="store_true")
    parser.add_argument("--list-targets", action="store_true")
    args = parser.parse_args()
    manifest = tomllib.loads((FUZZ / "Cargo.toml").read_text(encoding="utf-8"))
    targets = [binary["name"] for binary in manifest["bin"]]
    if not targets or not all(name.isidentifier() for name in targets):
        parser.error("expected fuzz target names to be identifiers")
    if args.list_targets:
        print(json.dumps(targets))
        return
    fixture = FUZZ.parent / "tests/fixtures/design_examples.json"
    examples = json.loads(fixture.read_text(encoding="utf-8"))
    cases = {case["id"]: case for case in examples["cases"]}
    for target in targets:
        sources = FUZZ / "corpus" / target
        sources.mkdir(parents=True, exist_ok=True)
        for case_id in CASES.get(target, ()):
            case = cases[case_id]
            payload = _schedule(examples["schedules"][case["schedule"]]) + _arguments(
                target, case
            )
            source = sources / f"{case_id}.hex"
            if args.update:
                source.write_text(payload.hex() + "\n", encoding="ascii", newline="\n")
            elif bytes.fromhex(source.read_text(encoding="ascii")) != payload:
                parser.error(
                    f"{source} differs from its fixture case. Run with --update."
                )

        evolved = FUZZ / "evolved" / target
        evolved.mkdir(parents=True, exist_ok=True)
        for source in sources.glob("*.json"):
            (evolved / source.name).write_bytes(source.read_bytes())
        for source in sources.glob("*.hex"):
            (evolved / source.stem).write_bytes(
                bytes.fromhex(source.read_text(encoding="ascii"))
            )


if __name__ == "__main__":
    main()
