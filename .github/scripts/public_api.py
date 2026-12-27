#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Karthik P
# SPDX-License-Identifier: MIT
"""Keeps crates/workclock/public-api.txt, the public API of the Rust crate.

CI compares the file with the source, so a change to the API shows up in
review. It reads the source instead of compiling it, which needs no nightly
Rust. Auto traits are not in the snapshot; the assertions in lib.rs check them.
Modules marked `#[doc(hidden)]` are not public API and are left out.
Run from the repository root:

    python3 .github/scripts/public_api.py check
    python3 .github/scripts/public_api.py write
"""

# shortcut: does not expand macros or follow public modules, public traits and
# glob or renamed re-exports; it stops at the last four. Use cargo-public-api
# if the crate needs them.

import difflib
import re
import sys
import tomllib
from collections.abc import Iterator
from pathlib import Path
from typing import NamedTuple

CRATE = Path("crates/workclock")
SNAPSHOT = CRATE / "public-api.txt"
HEADER = """\
# The public API of the workclock crate. After an intended change, run
# python3 .github/scripts/public_api.py write
"""
# Attributes that callers can notice.
KEPT = re.compile(
    r"#\[(?:derive|non_exhaustive|must_use|deprecated|default|cfg|doc\(|repr)"
)
NOT_BUILT = re.compile(r"#\[cfg\((test|doctest|kani)\)\]")
DECLARATION = re.compile(r"\b(?:struct|enum|union|trait|type|fn|const|static) (\w+)")
OPEN, CLOSE = "([{", ")]}"


class ApiError(Exception):
    """A difference from the snapshot, or source this script cannot read."""


class Item(NamedTuple):
    """An item, field or variant: its attributes, and its code on one line."""

    attributes: list[str]
    code: str

    def head(self) -> str:
        """Return the kept attributes, and the code before any body in braces."""
        kept = [a for a in self.attributes if KEPT.match(a)]
        return " ".join([*kept, self.code.partition("{")[0].strip()])

    def whole(self) -> str:
        """Return the kept attributes and all of the code."""
        _, brace, body = self.code.partition("{")
        return f"{self.head()} {brace}{body}".strip()

    def body(self) -> str:
        """Return the code between the outer braces."""
        return self.code.partition("{")[2].rpartition("}")[0]


def plain(source: str) -> str:
    """Remove comments, and empty the string and character literals."""
    source = re.sub(r"^\s*//.*$", "", source, flags=re.MULTILINE)
    source = re.sub(r'"(?:\\.|[^"\\])*"', '""', source, flags=re.DOTALL)
    source = re.sub(r"'(?:\\[^']+|[^'\\])'", "' '", source)
    return re.sub(r"//.*", "", source)


def one_line(code: str) -> str:
    """Undo the line breaks that rustfmt adds."""
    code = re.sub(r"([(\[]) ", r"\1", " ".join(code.split()))
    return re.sub(r",? ([)\]])", r"\1", code).replace(", }", " }")


def items(code: str, *, listed: bool = False) -> Iterator[Item]:
    """Split code into items, or a ``listed`` body into fields or variants."""
    attributes: list[str] = []
    start = depth = angles = 0
    for i, char in enumerate(code + ("," if listed else "")):
        if char in OPEN:
            depth += 1
        elif char in CLOSE:
            depth -= 1
        elif listed and char == "<":
            angles += 1
        elif listed and char == ">" and code[i - 1] not in "-=":
            angles -= 1
        if depth or angles:
            continue
        text = one_line(code[start : i + 1])
        if char == "]" and text.startswith(("#[", "#![")):
            attributes.append(text)
        elif char in (",",) if listed else char in ";}":
            text = text.rstrip(",;" if listed else ";").strip()
            if text and not any(NOT_BUILT.match(a) for a in attributes):
                yield Item(attributes, text)
            attributes = []
        else:
            continue
        start = i + 1


def without_attributes(line: str) -> str:
    """Return a sort key that ignores attributes, so adding one moves no line."""
    return re.sub(r"#\[.*?\] ", "", line)


def exports(lib: list[Item]) -> dict[str, str]:
    """Return the names that lib.rs re-exports, with their paths."""
    paths = {}
    for item in lib:
        if not item.code.startswith("pub use "):
            continue
        path = item.code.removeprefix("pub use ")
        if "*" in path or " as " in path:
            raise ApiError(f"cannot follow `{item.code}`")
        prefix, brace, names = path.rstrip("}").partition("{")
        for name in names.split(",") if brace else [path]:
            if name.strip():
                full = (prefix if brace else "") + name.strip()
                paths[full.rpartition("::")[2]] = full
    return paths


def declared(item: Item) -> list[str]:
    """Return the lines for a public declaration."""
    kind = item.code.split()[1]
    if kind == "enum":
        return [
            item.head(),
            *(f"    {v.whole()}" for v in items(item.body(), listed=True)),
        ]
    if kind == "struct":
        name, bracket, _ = item.code.partition("{")[0].partition("(")
        body = (
            item.code.partition("(")[2].rpartition(")")[0] if bracket else item.body()
        )
        fields = list(items(body, listed=True))
        public = [f"    {f.whole()}" for f in fields if f.code.startswith("pub ")]
        if len(public) < len(fields):
            public.append("    (private fields)")
        return [Item(item.attributes, name).head(), *public]
    if kind in ("const", "static", "type"):
        return [item.whole()]
    if re.match(r"pub (?:const |async |unsafe )*fn ", item.code):
        return [item.head()]
    raise ApiError(f"cannot describe `{item.head()}`")


def render(root: Path) -> str:
    """Describe the public API of the crate under ``root``."""
    source = root / CRATE / "src"
    lib_code = plain((source / "lib.rs").read_text(encoding="utf-8"))
    lib = [
        item
        for item in items(lib_code)
        if not (
            item.code.startswith("pub mod ") and "#[doc(hidden)]" in item.attributes
        )
    ]
    unbuilt = set(re.findall(NOT_BUILT.pattern + r"\s*mod (\w+);", lib_code))
    skipped = {name for _, name in unbuilt}
    code = list(lib)
    for path in sorted(source.rglob("*.rs")):
        if path.name != "lib.rs" and path.stem not in skipped:
            code.extend(items(plain(path.read_text(encoding="utf-8"))))

    names = exports(lib)
    for item in lib:
        if item.code.startswith("pub ") and not item.code.startswith("pub use "):
            if not (match := DECLARATION.search(item.head())):
                raise ApiError(f"cannot describe `{item.head()}`")
            names[match[1]] = match[1]
    found = (DECLARATION.search(i.code.partition("{")[0]) for i in code)
    private = {m[1] for m in found if m} - set(names)

    blocks: dict[str, list[str]] = {}
    members: dict[str, list[str]] = {name: [] for name in names}
    for item in code:
        match = DECLARATION.search(item.head())
        if item.code.startswith("pub ") and match and match[1] in names:
            blocks[match[1]] = declared(item)
        if not re.match(r"(?:unsafe )?impl\b", item.code):
            continue
        head = item.head()
        words = set(re.findall(r"\w+", head))
        if words & private or not words & set(names):
            continue
        # The type comes last, after `for` in the implementation of a trait.
        target = re.sub(r" where .*", "", head).rpartition(" for ")[2]
        owner = next(w for w in re.findall(r"\w+", f"{target} {head}") if w in names)
        inner = list(items(item.body()))
        if " for " in head:
            types = [
                f"        {i.whole()}" for i in inner if i.code.startswith("type ")
            ]
            members[owner].append("\n".join([f"    {head}", *types]))
        else:
            public = [i for i in inner if i.code.startswith("pub ")]
            members[owner] += [f"    {line}" for i in public for line in declared(i)]

    manifest = tomllib.loads((root / CRATE / "Cargo.toml").read_text(encoding="utf-8"))
    lines = [HEADER]
    for table in ("features", "dependencies"):
        entries = manifest.get(table, {})
        lines += [f"{table}: {name} = {entries[name]!r}" for name in sorted(entries)]
    for name in sorted(names):
        block = blocks.get(name, [f"pub use {names[name]}"])
        lines += ["", *block, *sorted(members[name], key=without_attributes)]
    return "\n".join(lines) + "\n"


def run(args: list[str], root: Path) -> str:
    """Carry out a command on the repository at ``root``."""
    snapshot = root / SNAPSHOT
    new = render(root)
    if args == ["write"]:
        snapshot.write_text(new, encoding="utf-8", newline="\n")
        return f"wrote {SNAPSHOT.as_posix()}"
    if args == ["check"]:
        old = snapshot.read_text(encoding="utf-8")
        if old != new:
            diff = difflib.unified_diff(
                old.splitlines(),
                new.splitlines(),
                "snapshot",
                "source",
                lineterm="",
                n=1,
            )
            raise ApiError(
                "the public API of the Rust crate changed:\n"
                + "\n".join(diff)
                + "\nIf that is intended, run"
                " `python3 .github/scripts/public_api.py write` and commit the file."
            )
        return "public API matches the snapshot"
    raise ApiError("usage: public_api.py check | write")


def main() -> int:
    """Run the command named on the command line."""
    try:
        print(run(sys.argv[1:], Path()))
    except ApiError as error:
        print(f"error: {error}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
