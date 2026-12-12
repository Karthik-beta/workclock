#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Karthik P
# SPDX-License-Identifier: MIT
"""Builds the CHANGELOG.md release section from the fragments in changelog.d/.

A pull request adds changelog.d/<slug>.<section>.md, holding Markdown list
items, instead of editing CHANGELOG.md, so pull requests do not conflict
there. Entries already under "## [Unreleased]" are kept and come first.
Run from the repository root:

    python3 .github/scripts/changelog.py check
    python3 .github/scripts/changelog.py preview
    python3 .github/scripts/changelog.py release X.Y.Z YYYY-MM-DD
"""

import re
import sys
from datetime import date
from pathlib import Path

# Keep a Changelog 1.1.0 order.
SECTIONS = ("Added", "Changed", "Deprecated", "Removed", "Fixed", "Security")
FRAGMENT_NAME = re.compile(
    r"[a-z0-9][a-z0-9-]*\.(" + "|".join(s.lower() for s in SECTIONS) + r")\.md"
)
VERSION = re.compile(r"\d+\.\d+\.\d+(?:-[0-9A-Za-z.-]+)?")
UNRELEASED_HEADING = re.compile(r"^## \[Unreleased\]\n", re.MULTILINE)
SECTION_END = re.compile(r"^## \[|^\[[^]]+\]: ", re.MULTILINE)
UNRELEASED_LINK = re.compile(
    r"^\[Unreleased\]: (\S+)/compare/v\S+\.\.\.HEAD$", re.MULTILINE
)

Entries = dict[str, list[str]]


class ChangelogError(Exception):
    """A fragment or a CHANGELOG.md that cannot be used."""


def fragment_lines(name: str, text: str) -> list[str]:
    """Return a fragment's lines, or raise if its name or content is wrong."""
    if not FRAGMENT_NAME.fullmatch(name):
        sections = ", ".join(s.lower() for s in SECTIONS)
        raise ChangelogError(
            f"{name}: name it <slug>.<section>.md with a lowercase slug of"
            f" letters, digits and hyphens, and section one of: {sections}"
        )
    if "\r" in text:
        raise ChangelogError(f"{name}: use LF line endings")
    lines = text.rstrip("\n").split("\n")
    if not lines[0].startswith("- "):
        raise ChangelogError(f"{name}: start with a list item ('- ')")
    for number, line in enumerate(lines, 1):
        if not line.startswith(("- ", "  ")) or line != line.rstrip():
            raise ChangelogError(
                f"{name}:{number}: each line is a list item ('- ') or its"
                " continuation indented by two spaces, with no blank lines"
                " or trailing spaces"
            )
    return lines


def read_fragments(directory: Path) -> tuple[Entries, list[Path]]:
    """Return the fragments' lines by section, and the fragment files."""
    entries: Entries = {s: [] for s in SECTIONS}
    files = sorted(p for p in directory.iterdir() if p.name != "README.md")
    errors = []
    for path in files:
        try:
            text = path.read_bytes().decode("utf-8")
            lines = fragment_lines(path.name, text)
        except ChangelogError as error:
            errors.append(str(error))
            continue
        entries[path.name.split(".")[1].capitalize()].extend(lines)
    if errors:
        raise ChangelogError("\n".join(errors))
    return entries, files


def split(text: str) -> tuple[str, Entries, str]:
    """Split a changelog into its head, its Unreleased entries and the rest.

    The head ends after the "## [Unreleased]" line and the blank line after
    it; the rest starts at the next release heading or link definition.
    """
    heading = UNRELEASED_HEADING.search(text)
    if not heading:
        raise ChangelogError("CHANGELOG.md has no '## [Unreleased]' heading")
    end = SECTION_END.search(text, heading.end())
    stop = end.start() if end else len(text)
    entries: Entries = {s: [] for s in SECTIONS}
    section = None
    for line in text[heading.end() : stop].split("\n"):
        if line.startswith("### "):
            section = line[4:]
            if section not in SECTIONS:
                raise ChangelogError(
                    f"CHANGELOG.md: unknown Unreleased heading {line!r}"
                )
        elif line:
            if section is None:
                raise ChangelogError(
                    "CHANGELOG.md: Unreleased text before a '### ' heading"
                )
            entries[section].append(line)
    return text[: heading.end()] + "\n", entries, text[stop:]


def merge(first: Entries, second: Entries) -> Entries:
    """Return the entries of ``first`` followed by those of ``second``."""
    return {s: first[s] + second[s] for s in SECTIONS}


def render(entries: Entries) -> str:
    """Return the entries as Keep a Changelog sections, in order."""
    return "".join(
        f"### {s}\n\n" + "\n".join(entries[s]) + "\n\n" for s in SECTIONS if entries[s]
    )


def released(text: str, fragments: Entries, version: str, day: str) -> str:
    """Return the changelog with a new release section and compare links.

    The section, "## [version] - day", holds the Unreleased entries followed
    by the fragments.
    """
    if not VERSION.fullmatch(version):
        raise ChangelogError(f"version {version!r} is not X.Y.Z[-pre]")
    if not re.fullmatch(r"\d{4}-\d{2}-\d{2}", day):
        raise ChangelogError(f"date {day!r} is not YYYY-MM-DD")
    try:
        date.fromisoformat(day)
    except ValueError as error:
        raise ChangelogError(f"date {day!r}: {error}") from None
    if f"## [{version}] - " in text:
        raise ChangelogError(f"CHANGELOG.md already has a {version} section")
    head, unreleased, rest = split(text)
    body = render(merge(unreleased, fragments))
    if not body:
        raise ChangelogError("nothing to release: no entries and no fragments")
    text = f"{head}## [{version}] - {day}\n\n{body}{rest}"
    link = UNRELEASED_LINK.search(text)
    if not link:
        raise ChangelogError(
            "CHANGELOG.md has no '[Unreleased]: <url>/compare/vX...HEAD' link"
        )
    url = link.group(1)
    links = (
        f"[Unreleased]: {url}/compare/v{version}...HEAD\n"
        f"[{version}]: {url}/releases/tag/v{version}"
    )
    return text[: link.start()] + links + text[link.end() :]


def run(args: list[str], root: Path) -> str:
    """Run a command in the repository at ``root`` and return its output."""
    changelog = root / "CHANGELOG.md"
    text = changelog.read_text(encoding="utf-8")
    fragments, files = read_fragments(root / "changelog.d")
    match args:
        case ["check"]:
            split(text)
            if not UNRELEASED_LINK.search(text):
                raise ChangelogError("CHANGELOG.md has no [Unreleased] link")
            return f"{len(files)} changelog fragment(s) OK"
        case ["preview"]:
            body = render(merge(split(text)[1], fragments))
            return body.rstrip("\n") or "No unreleased changes."
        case ["release", version, day]:
            new = released(text, fragments, version, day)
            changelog.write_text(new, encoding="utf-8", newline="\n")
            for path in files:
                path.unlink()
            return f"released {version}; removed {len(files)} fragment(s)"
    raise ChangelogError(
        "usage: changelog.py check | preview | release X.Y.Z YYYY-MM-DD"
    )


def main() -> int:
    """Run the command named on the command line."""
    try:
        print(run(sys.argv[1:], Path()))
    except ChangelogError as error:
        print(f"error: {error}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
