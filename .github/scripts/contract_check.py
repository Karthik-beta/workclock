#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Karthik P
# SPDX-License-Identifier: MIT
"""Fail when the C ABI v1 or schedule format v1 loses or changes something.

spec/baseline-v1.json records the contract. Additions pass. After an intended
change, run with --update and review the diff of the baseline.
"""

import argparse
import hashlib
import importlib.util
import json
import re
import sys
import tempfile
from pathlib import Path
from typing import Any

ROOT = Path(__file__).parents[2]
BASELINE = "spec/baseline-v1.json"
FFI = "crates/workclock-ffi/src"
# The files that define what a document or a request may hold.
INPUTS = ["document.rs", "document/recurring.rs", "request.rs"]
# Schema keywords that describe and do not restrict.
ANNOTATIONS = {"$comment", "title", "description", "default", "examples"}

# shortcut: the Rust is read with regular expressions that fit how this crate
# is written; use rustdoc JSON if it starts to use macros or cfg here.
EXPORT = re.compile(
    r"no_mangle\)?\]\s*pub\s+(?:unsafe\s+)?extern\s+\"C\"\s+fn\s+(\w+)"
    r"\s*\((.*?)\)\s*(?:->\s*([^{]+?))?\s*\{",
    re.DOTALL,
)
ITEM = re.compile(
    r"^((?:#\[[^\n]*\]\n|#\[serde\(\n(?: [^\n]*\n)*?\)\]\n)*)"
    r"(?:pub(?:\([\w:]+\))? )?(struct|enum) (\w+)[^{;\n]* \{\n(.*?)^\}",
    re.MULTILINE | re.DOTALL,
)
FIELD = re.compile(
    r"((?:#\[[^\]]*\]\s*)*)(?:pub(?:\([\w:]+\))? )?(\w+): ([^,\n]+(?:, [^,\n]+\])?)"
)
VARIANT = re.compile(
    r"((?:#\[[^\]]*\]\s*)*)\b([A-Z]\w*)(?:\((.*?)\)| \{(.*?)\})?,", re.S
)


def fields(body: str) -> dict[str, list[Any]]:
    """Map each field to its type and whether input must provide it."""
    return {
        name: [kind, not (kind.startswith("Option<") or "default" in attributes)]
        for attributes, name, kind in FIELD.findall(body)
    }


def shapes(source: str) -> dict[str, Any]:
    """Describe the types that serde reads from a document or a request."""
    found: dict[str, Any] = {}
    for attributes, keyword, name, body in ITEM.findall(source):
        if "Deserialize" not in attributes:
            continue
        body = re.sub(r"//.*", "", body)
        rename = re.search(r'rename_all = "(\w+)"', attributes)
        shape: dict[str, Any] = {"rename": rename[1] if rename else ""}
        if keyword == "struct":
            shape["fields"] = fields(body)
        else:
            shape["variants"] = {}
            for marks, variant, payload, members in VARIANT.findall(body):
                shape["variants"][variant] = {
                    "payload": payload,
                    "fields": fields(members),
                }
                if "default" in marks:
                    shape["default"] = variant
        found[name] = shape
    return found


def answers(root: Path) -> dict[str, str]:
    """Hash every case of the conformance stream, by its id."""
    path = root / "tests/fixtures/conformance.py"
    spec = importlib.util.spec_from_file_location("conformance", path)
    assert spec
    assert spec.loader
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    with tempfile.TemporaryDirectory() as scratch:
        module.flatten(Path(scratch))
        lines = (Path(scratch) / "workclock-conformance.jsonl").read_bytes()
    return {
        json.loads(line)["id"]: hashlib.sha256(line).hexdigest()
        for line in lines.splitlines()
    }


def surface(root: Path) -> dict[str, Any]:
    """Read the contract out of the source tree at root."""

    def read(path: str) -> str:
        return (root / path).read_text(encoding="utf-8")

    sources = {
        path.relative_to(root / FFI).as_posix(): path.read_text(encoding="utf-8")
        for path in sorted((root / FFI).rglob("*.rs"))
        if path.stem != "tests"
    }
    code = "\n".join(sources.values())
    functions = {}
    for name, parameters, result in EXPORT.findall(code):
        types = [p.split(":", 1)[1].strip() for p in parameters.split(",") if ":" in p]
        functions[name] = f"({', '.join(types)}) -> {result.strip() or '()'}"
    version = re.search(r"fn workclock_abi_version\(\) -> u32 \{\s*(\d+)\s*\}", code)
    inputs: dict[str, Any] = {}
    for name in INPUTS:
        inputs.update(shapes(sources[name]))
    table = read("spec/contract-v1.md").split("## Errors")[1].split("\n## ")[0]
    return {
        "abi_version": version[1] if version else None,
        "functions": functions,
        "error_codes": sorted(set(re.findall(r'(?:Failure|Self)\("(\w+)"\)', code))),
        "documented_codes": sorted(re.findall(r"^\| `(\w+)` \|", table, re.M)),
        "error_mapping": dict(
            re.findall(r'((?:\w+::)+\w+|\b_)[^=\n]*=> Self\("(\w+)"\)', code)
        ),
        "limits": {
            name: int(value.replace("_", ""))
            for name, value in re.findall(r"const (MAX_\w+): usize = ([\d_]+);", code)
        },
        "inputs": inputs,
        "schema": json.loads(read("spec/schedule-v1.schema.json")),
        "answers": answers(root),
    }


def narrowed(old: Any, new: Any, where: str) -> list[str]:  # noqa: ANN401
    """List the ways the new schema rejects what the old one accepted."""
    if not isinstance(old, dict) or not isinstance(new, dict):
        return [] if old == new else [f"{where}: {old!r} became {new!r}"]
    found = [
        f"{where}: new keyword {key}"
        for key in new.keys() - old.keys() - ANNOTATIONS - {"$defs"}
    ]
    for key, before in old.items():
        at = f"{where}/{key}"
        if key in ANNOTATIONS:
            continue
        if key in ("properties", "$defs"):
            after = new.get(key, {})
            for name, node in before.items():
                if name in after:
                    found += narrowed(node, after[name], f"{at}/{name}")
                else:
                    found.append(f"{at}/{name}: removed")
        elif key not in new:
            continue  # A dropped restriction only accepts more.
        elif key == "required":
            found += [f"{at}: {n} is now required" for n in set(new[key]) - set(before)]
        elif key in ("enum", "type"):
            was = before if isinstance(before, list) else [before]
            now = new[key] if isinstance(new[key], list) else [new[key]]
            found += [f"{at}: {value} removed" for value in was if value not in now]
        elif key in ("maximum", "maxItems"):
            if new[key] < before:
                found.append(f"{at}: lowered from {before} to {new[key]}")
        elif key in ("minimum", "minItems"):
            if new[key] > before:
                found.append(f"{at}: raised from {before} to {new[key]}")
        elif key in ("oneOf", "anyOf"):
            found += [
                f"{at}/{index}: branch removed or narrowed"
                for index, branch in enumerate(before)
                if all(narrowed(branch, other, at) for other in new[key])
            ]
        else:
            found += narrowed(before, new[key], at)
    return found


def lost_fields(old: dict[str, Any], new: dict[str, Any], where: str) -> list[str]:
    """Compare the fields of one struct or struct variant."""
    found = []
    for name, (kind, required) in old.items():
        if name not in new:
            found.append(f"{where}.{name}: field removed")
        elif new[name][0] != kind:
            found.append(f"{where}.{name}: type {kind} became {new[name][0]}")
        elif new[name][1] and not required:
            found.append(f"{where}.{name}: now required")
    return found + [
        f"{where}.{name}: new required field"
        for name, (_, required) in new.items()
        if required and name not in old
    ]


def problems(old: dict[str, Any], new: dict[str, Any]) -> list[str]:
    """List everything in the old contract that the new one removes or changes."""
    found = []
    if new["abi_version"] != old["abi_version"]:
        found.append(f"ABI version: {old['abi_version']} became {new['abi_version']}")
    for label, key in [
        ("C function", "functions"),
        ("error mapping", "error_mapping"),
        ("shared fixture case", "answers"),
    ]:
        for name, value in old[key].items():
            if name not in new[key]:
                found.append(f"{label} {name}: removed")
            elif new[key][name] != value:
                found.append(
                    f"{label} {name}: changed from {value} to {new[key][name]}"
                )
    for key in ("error_codes", "documented_codes"):
        found += [f"{key}: {c} removed" for c in old[key] if c not in new[key]]
    for name, value in old["limits"].items():
        if new["limits"].get(name, 0) < value:
            found.append(f"limit {name}: lowered or removed")
    for name, shape in old["inputs"].items():
        now = new["inputs"].get(name)
        if now is None:
            found.append(f"input {name}: removed")
            continue
        for key in ("rename", "default"):
            if now.get(key) != shape.get(key):
                found.append(f"input {name}: {key} changed")
        found += lost_fields(shape.get("fields", {}), now.get("fields", {}), name)
        for variant, was in shape.get("variants", {}).items():
            is_now = now.get("variants", {}).get(variant)
            if is_now is None:
                found.append(f"input {name}::{variant}: removed")
                continue
            if is_now["payload"] != was["payload"]:
                found.append(f"input {name}::{variant}: payload changed")
            where = f"{name}::{variant}"
            found += lost_fields(was["fields"], is_now["fields"], where)
    return found + narrowed(old["schema"], new["schema"], "schema")


def main() -> None:
    """Check the tree against the baseline, or rewrite the baseline."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--update", action="store_true", help="rewrite the baseline")
    args = parser.parse_args()
    current = surface(ROOT)
    baseline = ROOT / BASELINE
    if args.update:
        text = json.dumps(current, indent=1, sort_keys=True) + "\n"
        baseline.write_text(text, encoding="utf-8", newline="\n")
        return
    found = problems(json.loads(baseline.read_text(encoding="utf-8")), current)
    if found:
        print("\n".join(found))
        sys.exit(f"The v1 contract changed. If intended, see {BASELINE} (--update).")
    print("The v1 contract holds.")


if __name__ == "__main__":
    main()
