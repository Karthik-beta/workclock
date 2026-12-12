#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Karthik P
# SPDX-License-Identifier: MIT
"""Checks changelog.py on a scratch repository.

Run from anywhere: python3 .github/scripts/changelog_test.py
"""

import sys
import tempfile
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent))
from changelog import ChangelogError, run

BEFORE = """\
# Changelog

## [Unreleased]

### Fixed

- An Unreleased entry from before fragments.

## [0.1.0] - 2026-10-25

### Added

- First release.

[Unreleased]: https://example.org/r/compare/v0.1.0...HEAD
[0.1.0]: https://example.org/r/releases/tag/v0.1.0
"""

AFTER = """\
# Changelog

## [Unreleased]

## [0.2.0] - 2026-12-12

### Added

- From a.
- From b,
  over two lines.

### Fixed

- An Unreleased entry from before fragments.
- A fix.

### Security

- A security fix.

## [0.1.0] - 2026-10-25

### Added

- First release.

[Unreleased]: https://example.org/r/compare/v0.2.0...HEAD
[0.2.0]: https://example.org/r/releases/tag/v0.2.0
[0.1.0]: https://example.org/r/releases/tag/v0.1.0
"""

SCRATCH = tempfile.TemporaryDirectory()

FRAGMENTS = {
    "README.md": "Not a fragment.\n",
    "b.added.md": "- From b,\n  over two lines.\n",
    "a.added.md": "- From a.\n",
    "fix-1.fixed.md": "- A fix.\n",
    "cve.security.md": "- A security fix.\n",
}

BAD_FRAGMENTS = {
    "Upper.added.md": "- Item.\n",
    "x.misc.md": "- Item.\n",
    "x.added.txt": "- Item.\n",
    "empty.added.md": "\n",
    "prose.added.md": "Not a list item.\n",
    "gap.added.md": "- One.\n\n- Two.\n",
    "heading.added.md": "- One.\n### Added\n",
    "crlf.added.md": "- One.\r\n",
    "trailing.added.md": "- One. \n",
}


def repository(fragments: dict[str, str], changelog: str = BEFORE) -> Path:
    """Return a scratch repository holding ``changelog`` and ``fragments``."""
    root = Path(tempfile.mkdtemp(dir=SCRATCH.name))
    (root / "changelog.d").mkdir()
    (root / "CHANGELOG.md").write_text(changelog, encoding="utf-8", newline="\n")
    for name, text in fragments.items():
        path = root / "changelog.d" / name
        path.write_text(text, encoding="utf-8", newline="")
    return root


def fails(args: list[str], root: Path, message: str) -> None:
    """Assert that ``args`` fails with an error containing ``message``."""
    try:
        run(args, root)
    except ChangelogError as error:
        got = str(error)
    else:
        raise AssertionError(f"{args} did not fail")
    assert message in got, (message, got)


def main() -> None:
    """Run the checks."""
    root = repository(FRAGMENTS)
    assert run(["check"], root) == "4 changelog fragment(s) OK"
    preview = AFTER[AFTER.index("### Added") : AFTER.index("\n\n## [0.1.0]")]
    assert run(["preview"], root) == preview
    fails(["release", "0.2", "2026-12-12"], root, "not X.Y.Z")
    fails(["release", "0.2.0", "2026-02-30"], root, "date")
    fails(["release", "0.1.0", "2026-12-12"], root, "already has")
    run(["release", "0.2.0", "2026-12-12"], root)
    assert (root / "CHANGELOG.md").read_bytes() == AFTER.encode()
    assert [p.name for p in (root / "changelog.d").iterdir()] == ["README.md"]
    fails(["release", "0.3.0", "2026-12-13"], root, "nothing to release")
    assert run(["preview"], root) == "No unreleased changes."

    bad = repository(BAD_FRAGMENTS)
    for name in BAD_FRAGMENTS:
        fails(["check"], bad, name)

    odd = BEFORE.replace("### Fixed", "### Misc")
    fails(["check"], repository({}, odd), "unknown Unreleased heading")
    fails(["check"], repository({}, BEFORE.replace("[Unreleased]: ", "")), "link")
    fails(["preview", "x"], root, "usage")
    print("changelog.py: all checks passed")


if __name__ == "__main__":
    main()
