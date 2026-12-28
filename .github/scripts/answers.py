#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Karthik P
# SPDX-License-Identifier: MIT
"""Shows which answers of the engine a change alters.

`compare BASE` builds the C ABI of the commit BASE and of the files here, asks
both the same generated cases, and writes what differs to answers.json and the
job summary. It fails if answers changed and no changelog fragment says so.
`ask CASE BASE` prints one case with both answers.

The C ABI is the driver because its JSON requests stay the same when the Rust
API changes. The cases come from SEED alone, so a case keeps its number until
this file changes.
"""

import argparse
import html
import json
import os
import re
import subprocess
import sys
import tarfile
from collections import Counter
from collections.abc import Iterable, Iterator
from ctypes import byref, c_void_p, string_at
from datetime import UTC, date, datetime, timedelta
from functools import cache
from pathlib import Path
from random import Random
from shutil import copyfile
from typing import Any, NamedTuple
from zoneinfo import ZoneInfo

from ci_report import ask_command, clean

SEED = 1
CASES = 300_000
BLOCK = 100  # Cases in a row that share a schedule.
EXAMPLES = 10
WORK = Path("target/answers")
REPORT = WORK / "answers.json"
ENGINE = ("crates/workclock/src", "crates/workclock-ffi/src")

# Each zone with the years its cases fall in. They are past, so that a newer
# time zone database does not change the cases.
ZONES = {
    "UTC": (2024, 2025),
    "America/New_York": (2020, 2025),
    "Europe/London": (2020, 2025),
    "Asia/Kolkata": (2024, 2025),
    "Asia/Kathmandu": (2024, 2025),
    "Australia/Adelaide": (2020, 2025),
    "Australia/Lord_Howe": (2020, 2025),  # Moves its clocks by 30 minutes.
    "America/St_Johns": (2020, 2025),
    "America/Havana": (2020, 2025),  # Moves its clocks at midnight.
    "Africa/Casablanca": (2020, 2025),
    "America/Sao_Paulo": (2017, 2020),  # Last changed its clocks in 2019.
    "Etc/GMT+3": (2017, 2020),  # Its standard time.
    "Pacific/Apia": (2010, 2012),  # Skipped 2011-12-30.
    "Pacific/Kwajalein": (1992, 1994),  # Skipped 1993-08-21.
}
UNEVEN = {"Asia/Kolkata", "Asia/Kathmandu", "America/St_Johns"} | {
    zone for zone in ZONES if zone.startswith("Australia/")
}
WEEK = ["mon", "tue", "wed", "thu", "fri", "sat", "sun"]

# What a case is about. Each case counts once, under the first that fits.
EXPANSION = "in expanding recurring holidays"
BUILD = "in building a schedule"
ENDS = "at the ends of the supported range"
SKIP = "on days that clocks skip"
BACK = "on days when clocks go back"
FORWARD = "on days when clocks go forward"
CLOSED = "in schedules that are closed on most days or all"
REVERSED = "where the start is after the end"
LISTED = "near holidays or special days"
LONG = "over more than a year"
SHORT = "over less than a minute"
OVERNIGHT = "in overnight shifts"
SPLIT = "in split shifts"
HALF_HOUR = "in zones off the full hour"
ORDINARY = "in ordinary weeks"
CAUSES = [EXPANSION, BUILD, ENDS, SKIP, BACK, FORWARD, CLOSED, REVERSED, LISTED]
CAUSES += [LONG, SHORT, OVERNIGHT, SPLIT, HALF_HOUR, ORDINARY]

# The kinds of schedule and of instant, in fixed shares.
SHAPES = ["expansion", "build", *["office"] * 4, *["split"] * 3, *["overnight"] * 4]
SHAPES += [*["mixed"] * 3, *["combined"] * 3, "closed"]
INSTANTS = [*["edge"] * 6, *["clocks"] * 4, "end", *["any"] * 9]

TIMED = ["between", "add", "sub", "periods", "is_working", "status"]
TIMED += ["next_period", "previous_period", "next_change", "previous_change"]
DATED = ["hours_on", "is_business_day", "business_days", "add_business_days"]
DATED += ["business_date_of"]
HOLIDAYS = ["fixed", "fixed", "nth_weekday", "last_weekday", "weekday_before"]
HOLIDAYS += ["weekday_after", "easter", "orthodox_easter"]
ROLLS = ["following", "preceding", "modified_following", "modified_preceding"]

# The driver writes only valid requests, so these mean that the request format
# changed, not the answer.
REFUSALS = {
    f'{{"error":"{code}"}}'
    for code in ("invalid_json", "invalid_argument", "unsupported_version")
}
LIMIT = '{"error":"limit_exceeded"}'
PANIC = '{"error":"panic"}'


class NotComparable(Exception):  # noqa: N818
    """Why one of the versions cannot answer the cases."""


class Schedule(NamedTuple):
    """A schedule document, and what the cases about it need."""

    text: str
    zone: str
    edges: list[str]
    combined: bool
    shape: str  # The cause of a case that no other one fits.
    marks: dict[str, str]  # Dates with a cause of their own.
    listed: list[str]  # Its holidays and special days.


class Case(NamedTuple):
    """One question for the engine."""

    schedule: Schedule | None
    op: str
    input: dict[str, Any]


class Draw(Random):
    """Random choices from `random` only, the one method that never changes."""

    def pick(self, items: list[Any]) -> Any:  # noqa: ANN401
        """Return one of the items."""
        return items[int(self.random() * len(items))]

    def whole(self, first: int, last: int) -> int:
        """Return a whole number, with both ends included."""
        return first + int(self.random() * (last - first + 1))


def compact(value: object) -> str:
    """Return JSON on one line."""
    return json.dumps(value, separators=(",", ":"))


@cache
def clock_changes(zone: str) -> list[tuple[datetime, str]]:
    """Return the instants, in UTC, at which the zone's clocks change."""

    def offset(t: datetime) -> timedelta:
        found = t.replace(tzinfo=UTC).astimezone(ZoneInfo(zone)).utcoffset()
        assert found is not None
        return found

    first, last = ZONES[zone]
    found = []
    day = datetime(first, 1, 1)
    while day.year <= last:
        low, high = day, day + timedelta(1)
        before, after = offset(low), offset(high)
        if before != after:
            while high - low > timedelta(minutes=1):
                middle = low + (high - low) // 2
                middle = middle.replace(second=0, microsecond=0)
                low, high = (
                    (middle, high) if offset(middle) == before else (low, middle)
                )
            skips = after - before > timedelta(hours=12)
            found.append((high, SKIP if skips else FORWARD if after > before else BACK))
        day += timedelta(1)
    return found


def random_day(draw: Draw, zone: str) -> date:
    """Return a day in the zone's years, often one when its clocks change."""
    changes = clock_changes(zone)
    if changes and draw.random() < 0.3:
        return draw.pick(changes)[0].date()
    first, last = ZONES[zone]
    return date(first, 1, 1) + timedelta(draw.whole(0, 365 * (last - first + 1) - 1))


def quarter(draw: Draw, first: int, last: int) -> str:
    """Return a time of day between two hours."""
    return f"{draw.whole(first, last):02}:{draw.pick(['00', '00', '15', '30', '45'])}"


def recurring(draw: Draw, first: int, last: int) -> dict[str, Any]:
    """Return a group of recurring holidays."""
    holidays = []
    for _ in range(draw.whole(1, 3)):
        kind = draw.pick(HOLIDAYS)
        holiday: dict[str, Any] = {"type": kind}
        if "easter" in kind:
            holiday["offset"] = draw.whole(-100, 100)
        else:
            holiday["month"] = draw.pick([1, 2, 12, draw.whole(1, 12)])
        if kind in ("fixed", "weekday_before", "weekday_after"):
            holiday["day"] = draw.whole(1, 29 if holiday["month"] == 2 else 30)
        if "weekday" in kind:
            holiday["weekday"] = draw.pick(WEEK)
        if kind == "nth_weekday":
            holiday["n"] = draw.whole(1, 5)
        if draw.random() < 0.1:
            holiday[draw.pick(["first_year", "last_year"])] = draw.whole(first, last)
        holidays.append(holiday)
    group: dict[str, Any] = {"holidays": holidays, "years": [first, last]}
    group["observed"] = draw.pick(["none", "nearest", "next", "previous"])
    if draw.random() < 0.2:
        group["weekend"] = [day for day in WEEK if draw.random() < 0.4][:6]
    return group


def rules(draw: Draw, shape: str, zone: str) -> dict[str, Any]:
    """Return the document node of a schedule built from rules."""
    days = WEEK[:5] if draw.random() < 0.7 else draw.pick([WEEK, WEEK[1:6], WEEK[5:]])
    if shape == "office":
        hours = [(quarter(draw, 6, 10), quarter(draw, 14, 20))]
    elif shape == "split":
        hours = [(quarter(draw, 6, 8), quarter(draw, 11, 12))]
        hours += [(quarter(draw, 13, 15), quarter(draw, 17, 21))]
    elif shape == "overnight":
        start = quarter(draw, 16, 23)
        hours = [
            (
                start,
                start if draw.random() < 0.2 else quarter(draw, 0, draw.pick([2, 8])),
            )
        ]
    else:
        hours = [(quarter(draw, 0, 23), quarter(draw, 0, 23)) for _ in range(2)]
        days = [day for day in WEEK if draw.random() < 0.6] or ["sun"]

    def rule(start: str, end: str, **more: object) -> dict[str, object]:
        found = {"start": start, "end": end, **more}
        if shape == "mixed" and draw.random() < 0.3:
            found["zone"] = draw.pick(list(ZONES))
        return found

    node: dict[str, Any] = {"type": "rules", "zone": zone}
    node["workdays"] = [rule(start, end, days=days) for start, end in hours]
    if draw.random() < 0.4:
        hour = draw.whole(0, 23) if shape != "office" else 12
        node["breaks"] = [rule(f"{hour:02}:00", f"{(hour + 1) % 24:02}:00", days=days)]
    if draw.random() < 0.4:
        dates = [random_day(draw, zone) for _ in range(draw.whole(1, 4))]
        node["holidays"] = [{"dates": [str(day) for day in dates]}]
        if draw.random() < 0.3:
            last = dates[0] + timedelta(draw.whole(0, 20))
            node["holidays"][0]["ranges"] = [[str(dates[0]), str(last)]]
    if draw.random() < 0.3:
        dates = [random_day(draw, zone) for _ in range(draw.whole(1, 4))]
        start, end = quarter(draw, 0, 23), quarter(draw, 0, 23)
        node["specialdays"] = [rule(start, end, dates=[str(day) for day in dates])]
    if draw.random() < 0.2:
        node["holiday_rules"] = [recurring(draw, *ZONES[zone])]
    return node


def leaves(node: dict[str, Any]) -> list[dict[str, Any]]:
    """Return the rule nodes of a document node."""
    if node["type"] == "rules":
        return [node]
    return leaves(node["left"]) + leaves(node["right"])


def describe(node: dict[str, Any], *, closed: bool = False) -> Schedule:
    """Return the schedule of a document node."""
    nodes = leaves(node)
    entries = [
        rule
        for leaf in nodes
        for name in ("workdays", "breaks", "specialdays")
        for rule in leaf.get(name, [])
    ]
    shifts = [leaf["workdays"] for leaf in nodes]
    zones = {leaf["zone"] for leaf in nodes} | {
        rule["zone"] for rule in entries if "zone" in rule
    }
    if any(rule["end"] <= rule["start"] for found in shifts for rule in found):
        shape = OVERNIGHT
    elif any(len(found) > 1 for found in shifts):
        shape = SPLIT
    else:
        shape = HALF_HOUR if zones & UNEVEN else ORDINARY
    marks = {}
    for leaf in nodes:
        for rule in leaf.get("holidays", []) + leaf.get("specialdays", []):
            marks |= dict.fromkeys(rule["dates"], LISTED)
            for first, last in rule.get("ranges", []):
                marks |= dict.fromkeys(days_between(first, last), LISTED)
    listed = list(marks)
    changes = [change for zone in zones for change in clock_changes(zone)]
    # The local date can differ from the date in UTC.
    for t, cause in sorted(changes, key=lambda change: -CAUSES.index(change[1])):
        for hours in (-12, 0, 12):
            day = str((t + timedelta(hours=hours)).date())
            if hours == 0 or marks.get(day, LISTED) == LISTED:
                marks[day] = cause
    return Schedule(
        compact({"spec": 1, "schedule": node}),
        nodes[0]["zone"],
        [rule[edge] for rule in entries for edge in ("start", "end")],
        node["type"] == "combined",
        CLOSED if closed else shape,
        marks,
        listed,
    )


def schedule(draw: Draw, shape: str) -> Schedule:
    """Return a schedule of one of the SHAPES."""
    zone = draw.pick(list(ZONES))
    if shape == "closed" and draw.random() < 0.5:
        node = rules(draw, "office", zone)
        op = {"type": "combined", "op": "minus", "left": node, "right": node}
        return describe(op, closed=True)
    if shape == "closed":
        # The break fills the shift since the two zones have the same time.
        node = rules(draw, "office", "Etc/GMT+3")
        node["breaks"] = [node["workdays"][0] | {"zone": "America/Sao_Paulo"}]
        days = [str(random_day(draw, "Etc/GMT+3")) for _ in range(2)]
        node["specialdays"] = [{"start": "01:00", "end": "05:00", "dates": days}]
        return describe(node, closed=True)
    if shape != "combined":
        return describe(rules(draw, shape, zone))
    # Zones with the same years, so that the listed dates of both sides can meet.
    near = [other for other in ZONES if ZONES[other] == ZONES[zone]]
    left = rules(draw, draw.pick(["office", "split", "overnight"]), zone)
    right = rules(draw, draw.pick(["office", "overnight", "mixed"]), draw.pick(near))
    op = draw.pick(["intersect", "union", "minus"])
    return describe({"type": "combined", "left": left, "op": op, "right": right})


def broken(draw: Draw) -> Schedule:
    """Return a schedule that is often one the engine refuses to build."""
    found = schedule(draw, draw.pick(["office", "mixed", "combined"]))
    document = json.loads(found.text)
    node = leaves(document["schedule"])[0]
    fault = draw.whole(0, 7)
    if fault == 0:
        node["workdays"] = []
    elif fault == 1:
        node["workdays"][0]["days"] = []
    elif fault == 2:
        node["zone"] = "Mars/Olympus"
    elif fault == 3:
        node["workdays"][0]["zone"] = "Mars/Olympus"
    elif fault == 4:
        node["breaks"] = [{"start": "00:00", "end": "00:00", "days": WEEK}]
    elif fault == 5:
        node["holiday_rules"] = [wrong(draw, recurring(draw, 2024, 2025))]
    return found._replace(text=compact(document))


def wrong(draw: Draw, group: dict[str, Any]) -> dict[str, Any]:
    """Return the group with a holiday or a weekend that no year has."""
    fault = draw.pick(
        [
            {"type": "fixed", "month": 13, "day": 1},
            {"type": "fixed", "month": 2, "day": 30},
            {"type": "nth_weekday", "month": 5, "n": 6, "weekday": "mon"},
            {"type": "easter", "offset": 101},
            None,
        ]
    )
    if fault is None:
        return group | {"weekend": WEEK}
    return group | {"holidays": [*group["holidays"], fault]}


FIRST = datetime(1, 1, 2, 1, 59, 59)
LAST = datetime(9999, 12, 30, 22)
CYCLE = timedelta(146_097)  # The calendar repeats after 400 years.


def stamp(t: datetime | date) -> str:
    """Return an instant or a date as the C ABI takes it.

    Python has no years before 1. The years from 1 on have the calendar of the
    first supported years, from -9999 on, and stand in for them.
    """
    found = t.isoformat()
    if t.year < 1000:
        found = f"-{10_000 - t.year:06}{found[4:]}"
    if not isinstance(t, datetime):
        return found
    return re.sub(r"(\.\d{3})000$", r"\1", found) + "Z"


def instant(draw: Draw, about: Schedule, kind: str) -> datetime:
    """Return an instant of one of the INSTANTS."""
    changes = clock_changes(about.zone)
    if kind == "end":
        minutes = timedelta(minutes=draw.pick([0, draw.whole(0, 30 * 24 * 60)]))
        return FIRST + minutes if draw.random() < 0.5 else LAST - minutes
    if kind == "clocks" and changes:
        minutes = draw.pick([0, draw.whole(-180, 180), draw.whole(-2880, 2880)])
        return draw.pick(changes)[0] + timedelta(minutes=minutes)
    day = random_day(draw, about.zone)
    if about.listed and draw.random() < 0.4:
        day = date.fromisoformat(draw.pick(about.listed))
    if kind == "edge":
        hour, minute = map(int, draw.pick(about.edges).split(":"))
        local = datetime(
            day.year, day.month, day.day, hour, minute, tzinfo=ZoneInfo(about.zone)
        )
        off = timedelta(milliseconds=draw.pick([-1000, -1, 0, 0, 1, 1000]))
        return local.astimezone(UTC).replace(tzinfo=None) + off
    return datetime(day.year, day.month, day.day) + timedelta(
        minutes=draw.whole(0, 1439)
    )


def shifted(t: datetime, by: timedelta) -> datetime:
    """Return ``t`` moved within the supported range."""
    return t + max(FIRST - t, min(LAST - t, by))


def question(draw: Draw, about: Schedule, kind: str) -> Case:
    """Return a case about a schedule and an instant of one of the INSTANTS."""
    op = draw.pick(TIMED if about.combined else TIMED + DATED)
    t = instant(draw, about, kind)
    length = draw.pick(["short", "days", "days", "weeks", "weeks", "long"])
    if op in ("between", "periods", "business_days"):
        by = {
            "short": timedelta(milliseconds=draw.pick([1, 250, 1000]))
            * draw.whole(0, 60),
            "days": timedelta(minutes=draw.whole(0, 3 * 24 * 60)),
            "weeks": timedelta(draw.whole(1, 60)),
            "long": timedelta(draw.whole(366, 40 * 365)),
        }["weeks" if length == "long" and op == "periods" else length]
        # From the ends, simple schedules also skip whole calendar cycles.
        simple = not about.combined and not about.listed
        if kind == "end" and length == "long" and op == "between" and simple:
            by = CYCLE * draw.whole(2, 20)
        a, b = t, shifted(t, -by if t.year == 9999 else by)
        if (a > b) != (draw.random() < 0.15):
            a, b = b, a
        if op == "business_days":
            a, b = a.date(), b.date()
        return Case(about, op, {"a": stamp(a), "b": stamp(b)})
    if op in ("add", "sub"):
        sign = -1 if draw.random() < 0.2 else 1
        found = {"t": stamp(t), "seconds": 0}
        if length == "short":
            millis = draw.pick([0, 1, 1000, draw.whole(0, 60_000)])
            found["seconds"] = sign * (millis // 1000)
            if millis % 1000:
                found["nanoseconds"] = sign * (millis % 1000) * 1_000_000
        else:
            hours = {"days": 40, "weeks": 400, "long": 1000}[length]
            found["seconds"] = sign * 60 * draw.whole(0, hours * 60)
        return Case(about, op, found)
    if op in ("hours_on", "is_business_day"):
        return Case(about, op, {"date": stamp(t.date())})
    if op == "add_business_days":
        # A roll matters only for 0.
        n = draw.pick([0, 0, 0, 1, -1, draw.whole(-30, 30), draw.whole(-500, 500)])
        found = {"date": stamp(t.date()), "n": n}
        if draw.random() < 0.8:
            found["roll"] = draw.pick(ROLLS)
        return Case(about, op, found)
    found = {"t": stamp(t)}
    if op == "business_date_of" and draw.random() < 0.6:
        found["cutoff"] = draw.pick([*about.edges, quarter(draw, 0, 23)])
    return Case(about, op, found)


def cases(count: int = CASES) -> Iterator[Case]:
    """Yield the cases, always the same ones."""
    draw = Draw(SEED)
    for block in range(count // BLOCK):
        shape = SHAPES[block % len(SHAPES)]
        if shape == "expansion":
            for _ in range(BLOCK):
                first = draw.pick([-9999, 9990, *[draw.whole(1900, 2100)] * 8])
                group = recurring(draw, first, first + draw.whole(0, 5))
                if draw.random() < 0.1:
                    group = wrong(draw, group)
                yield Case(None, "expand_holidays", group)
        elif shape == "build":
            for _ in range(BLOCK):
                yield Case(broken(draw), "build", {})
        else:
            about = schedule(draw, shape)
            yield Case(about, "build", {})
            for number in range(1, BLOCK):
                yield question(draw, about, INSTANTS[number % len(INSTANTS)])


def days_between(first: str, last: str) -> list[str]:
    """Return each date from one to another."""
    start = date.fromisoformat(first)
    count = (date.fromisoformat(last) - start).days
    return [str(start + timedelta(day)) for day in range(count + 1)]


def cause(case: Case, old: str) -> str:
    """Return which of the CAUSES a case with this answer counts under."""
    if case.schedule is None:
        return EXPANSION
    if case.op == "build":
        return BUILD
    text = compact(case.input) + old
    if '"-00' in text or '"9999-' in text:
        return ENDS
    dates = re.findall(r"\d{4}-\d\d-\d\d", text)
    first, last = min(dates), max(dates)
    days = (date.fromisoformat(last) - date.fromisoformat(first)).days
    marks = case.schedule.marks
    found = set()
    if days <= 14:
        found = {marks[day] for day in days_between(first, last) if day in marks}
    a, b = case.input.get("a", ""), case.input.get("b", "")
    if case.schedule.shape == CLOSED:
        found.add(CLOSED)
    if a > b:
        found.add(REVERSED)
    if days > 366:
        found.add(LONG)
    if "T" in a and days <= 1:
        apart = datetime.fromisoformat(b) - datetime.fromisoformat(a)
        if abs(apart) < timedelta(minutes=1):
            found.add(SHORT)
    if abs(case.input.get("seconds", 60)) < 60:
        found.add(SHORT)
    return min(found, key=CAUSES.index, default=case.schedule.shape)


def answers(library: Path, asked: Iterable[Case]) -> Iterator[str]:
    """Yield the answer of a build of the C ABI to each case."""
    sys.path.insert(0, "tests/fixtures")
    from replay_c_abi import load

    abi = load(library)

    def text(pointer: int | None) -> str:
        if pointer is None:  # The C ABI catches a panic.
            return PANIC
        found = string_at(pointer).decode()
        abi.workclock_buffer_free(pointer)
        return found

    current, built = None, ""
    handle = c_void_p()
    for case in asked:
        if case.schedule is not None and case.schedule is not current:
            abi.workclock_schedule_free(handle)
            handle = c_void_p()
            current = case.schedule
            document = current.text.encode()
            built = text(
                abi.workclock_schedule_new(document, len(document), byref(handle))
            )
        if case.schedule is not None and (case.op == "build" or not handle):
            yield built
            continue
        request = compact({"op": case.op, "input": case.input}).encode()
        on = handle if case.schedule is not None else None
        yield text(abi.workclock_call(on, request, len(request)))
    abi.workclock_schedule_free(handle)


def git(*args: str) -> str:
    """Return what a git command prints."""
    command = ["git", *args]
    return subprocess.run(
        command, stdout=subprocess.PIPE, check=True, encoding="utf-8"
    ).stdout


def build(source: Path, name: str) -> Path:
    """Build the C ABI of a source tree."""
    command = ["cargo", "build", "-p", "workclock-ffi", "--release", "--locked"]
    command += ["--manifest-path", str(source / "Cargo.toml")]
    command += ["--target-dir", str(WORK / "build")]
    out = subprocess.run(command, stderr=subprocess.PIPE, check=False, encoding="utf-8")
    print(out.stderr, file=sys.stderr)
    if out.returncode:
        errors = [x for x in map(clean, out.stderr.splitlines()) if "error" in x]
        raise NotComparable(f"{name} does not build: {'; '.join(errors[:5])}")
    names = {"win32": "workclock_ffi.dll", "darwin": "libworkclock_ffi.dylib"}
    file = names.get(sys.platform, "libworkclock_ffi.so")
    return Path(copyfile(WORK / "build/release" / file, WORK / f"{name}-{file}"))


def libraries(base: str) -> dict[str, Path]:
    """Build the commit ``base`` and the files here."""
    WORK.mkdir(parents=True, exist_ok=True)
    archive, source = WORK / "base.tar", WORK / base
    git("archive", f"--output={archive}", base, "Cargo.toml", "Cargo.lock", "crates")
    with tarfile.open(archive) as files:
        files.extractall(source, filter="data")
    return {"main": build(source, "main"), "here": build(Path(), "here")}


def run(built: dict[str, Path]) -> dict[str, list[str]]:
    """Ask both builds every case, each in a process of its own."""
    running = {}
    for name, library in built.items():
        command = [sys.executable, __file__, "run", str(library), str(WORK / name)]
        running[name] = subprocess.Popen(
            command, stderr=subprocess.PIPE, encoding="utf-8", errors="replace"
        )
    found = {}
    for name, process in running.items():
        _, errors = process.communicate()
        if process.returncode:
            last = clean((errors.strip().splitlines() or ["it crashed"])[-1])
            raise NotComparable(f"{name} stopped with {process.returncode}: {last}")
        found[name] = (WORK / name).read_text(encoding="utf-8").split("\n")[:-1]
    return found


def compare(asked: Iterable[Case], old: list[str], new: list[str]) -> dict[str, Any]:
    """Return what differs between two lists of answers."""
    every, changed, ops, refused = Counter(), Counter(), Counter(), Counter()
    limited = panics = 0
    examples: dict[str, list[tuple[int, dict[str, Any]]]] = {}
    for number, (case, before, after) in enumerate(zip(asked, old, new, strict=True)):
        if before in REFUSALS or after in REFUSALS:
            refused[case.op] += 1
            continue
        why = cause(case, before)
        every[why] += 1
        panics += after == PANIC
        if before == after:
            continue
        changed[why] += 1
        ops[case.op] += 1
        # An input that is slow to answer is not published.
        if LIMIT in (before, after):
            limited += 1
            continue
        document = json.loads(case.schedule.text) if case.schedule else None
        shown = compact({"schedule": document, "op": case.op, "input": case.input})
        example = {"number": number, "cause": why, "case": shown}
        example |= {"old": before, "new": after}
        smallest = examples.setdefault(why, [])
        smallest.append((len(shown), example))
        smallest.sort(key=lambda found: found[0])
        del smallest[EXAMPLES:]

    total = changed.total()
    summary = f"{total:,} of {every.total():,} answers changed"
    if total:
        (most, count) = changed.most_common(1)[0]
        summary += f", all {most}" if count == total else f", {count:,} of them {most}"
    notes = []
    if refused:
        which = ", ".join(f"{op} {count:,}" for op, count in refused.most_common())
        summary = (
            f"Not comparable: a version refuses requests ({which})."
            f" Among the other cases, {summary}"
        )
    if limited:
        notes.append(f"{limited:,} changed answers reach the work limit of a call.")
    if panics:
        notes.append(f"The engine panics on {panics:,} cases.")
    # The smallest of each cause first, then the second smallest, and so on.
    ranked = [
        (rank, size, example["number"], example)
        for found in examples.values()
        for rank, (size, example) in enumerate(found)
    ]
    return {
        "status": "not comparable" if refused else "changed" if total else "unchanged",
        "summary": summary,
        "cases": every.total(),
        "changed": total,
        "causes": [
            {"cause": why, "changed": changed[why], "cases": every[why]}
            for why in CAUSES
        ],
        "operations": dict(ops.most_common()),
        "examples": [example for *_, example in sorted(ranked)[:EXAMPLES]],
        "notes": notes,
    }


def declared(texts: Iterable[str]) -> bool:
    """Whether a changelog fragment says that answers change."""
    # A faster search says that its answers are the same, so a word is not enough.
    says = re.compile(r"(?<!\bno )\banswers change\b", re.IGNORECASE)
    return any(says.search(" ".join(text.split())) for text in texts)


def judge(
    facts: dict[str, Any], *, fragments: list[str], subjects: list[str], fork: bool
) -> str:
    """Return ok, notice or error, and add what to do to the notes."""
    if facts["status"] == "unchanged":
        if any(re.match(r"fix(\(.*?\))?!?:", s, re.IGNORECASE) for s in subjects):
            facts["notes"].append(
                "A fix changes the engine here, but no answer changed. Do the cases"
                " miss the bug? If so, make answers.py ask about it."
            )
        return "ok"
    if declared(fragments):
        facts["notes"].append("A changelog fragment says that answers change.")
        return "ok"
    if fork:
        facts["notes"].append(
            "If this is intended, there is nothing to do: a maintainer adds the"
            " changelog fragment."
        )
        return "notice"
    facts["notes"].append(
        'If this is intended, write "answers change" in a changelog fragment, and'
        " which ones. A fix also adds its smallest example to"
        " tests/fixtures/design_examples.json."
    )
    return "error"


def markdown(facts: dict[str, Any]) -> str:
    """Return the report for the job summary."""
    lines = ["### Changed answers", "", f"**{html.escape(facts['summary'])}**", ""]
    lines += [f"- {html.escape(note)}" for note in facts["notes"]]
    if facts["changed"]:
        lines += ["", "| Likely cause | Changed | Cases |", "| --- | ---: | ---: |"]
        lines += [
            f"| {row['cause']} | {row['changed']:,} | {row['cases']:,} |"
            for row in facts["causes"]
            if row["changed"]
        ]
        shown = [f"{op} {count:,}" for op, count in facts["operations"].items()]
        lines += ["", f"By operation: {', '.join(shown)}."]
    for example in facts["examples"]:
        text = [
            f"{name}: {clean(example[name], 4000)}"
            for name in ("case", "old", "new", "reproduce")
        ]
        lines += ["", f"Case {example['number']}, {example['cause']}:", ""]
        lines += [f"<pre>{html.escape(chr(10).join(text))}</pre>"]
    return "\n".join(lines) + "\n"


def report(base: str) -> int:
    """Compare the files here with a commit, and report it."""
    base = git("merge-base", base, "HEAD").strip()
    try:
        found = run(libraries(base))
        facts = compare(cases(), found["main"], found["here"])
    except NotComparable as error:
        facts = compare([], [], [])
        facts |= {"status": "not comparable", "summary": f"Not comparable: {error}"}
    facts["base"] = base
    for example in facts["examples"]:
        example["reproduce"] = ask_command(example["number"], base)
    paths = git(
        "diff", "--name-only", "--diff-filter=d", base, "--", "changelog.d/*.*.md"
    )
    verdict = judge(
        facts,
        fragments=[Path(p).read_text(encoding="utf-8") for p in paths.splitlines()],
        subjects=git("log", "--format=%s", f"{base}..HEAD", "--", *ENGINE).splitlines(),
        fork=os.environ.get("FORK") == "true",
    )
    REPORT.write_text(json.dumps(facts, indent=2) + "\n", encoding="utf-8")
    text = markdown(facts)
    print(text)
    if "GITHUB_STEP_SUMMARY" in os.environ:
        with open(os.environ["GITHUB_STEP_SUMMARY"], "a", encoding="utf-8") as summary:
            summary.write(text)
    if verdict != "ok":
        print(f"::{verdict}::{clean(facts['summary'])}. {facts['notes'][-1]}")
    return 1 if verdict == "error" else 0


def ask(number: int, base: str) -> None:
    """Print one case with both answers."""
    case = next(case for n, case in enumerate(cases()) if n == number)
    if case.schedule:
        print(f"schedule: {case.schedule.text}")
    print(f"request: {compact({'op': case.op, 'input': case.input})}")
    for name, library in libraries(base).items():
        print(f"{name}: {next(answers(library, [case]))}")


def command_line() -> int:
    """Run the command that the arguments name."""
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    commands = parser.add_subparsers(dest="command", required=True)
    commands.add_parser("compare").add_argument("base")
    one = commands.add_parser("ask")
    one.add_argument("case", type=int)
    one.add_argument("base")
    child = commands.add_parser("run")  # What `compare` starts for each build.
    child.add_argument("library", type=Path)
    child.add_argument("output", type=Path)
    args = parser.parse_args()
    if args.command == "compare":
        return report(args.base)
    if args.command == "ask":
        ask(args.case, args.base)
        return 0
    with args.output.open("w", encoding="utf-8", newline="\n") as output:
        output.writelines(f"{answer}\n" for answer in answers(args.library, cases()))
    return 0


if __name__ == "__main__":
    sys.exit(command_line())
