# SPDX-FileCopyrightText: 2026 Karthik P
# SPDX-License-Identifier: MIT

"""Runs the Python code in the migration guides and checks the stated results.

A comment after an expression, on its line or the next, is its result. A line
`# column: a, b` states a column of the table assigned just before it. The
JavaScript blocks are run by js/test/guides.test.ts.
"""

import ast
import io
import re
import tokenize
from datetime import datetime, timedelta
from pathlib import Path
from typing import Any

import pytest

ROOT = Path(__file__).parents[2]
GUIDES = sorted(ROOT.glob("website/content/docs/guides/migrating-*.mdx"))
# The businesstimedelta guide includes sections of MIGRATING.md.
PAGES = [*GUIDES, ROOT / "MIGRATING.md"]
FENCE = re.compile(r"^```([^\n]*)\n(.*?)^```$", re.M | re.S)
BLOCKS = [
    pytest.param(code, id=f"{page.stem}-{number}")
    for page in PAGES
    for number, (info, code) in enumerate(
        FENCE.findall(page.read_text(encoding="utf-8"))
    )
    if info.split()[:1] == ["python"]
]


def render(value: object) -> str:
    """A value as the guides write it."""
    if isinstance(value, datetime):
        zone = str(value.tzinfo)
        zone = "London time" if zone == "Europe/London" else zone
        return f"{value:%Y-%m-%d %H:%M}, {zone}"
    return str(value) if isinstance(value, timedelta) else repr(value)


def test_guide_blocks_are_found() -> None:
    assert len(BLOCKS) >= 4
    # A block in any other language would be run by neither test.
    for page in GUIDES:
        for info, _ in FENCE.findall(page.read_text(encoding="utf-8")):
            assert info.split()[:1] in (["js"], ["python"]), f"{page.name}: {info!r}"


@pytest.mark.parametrize("code", BLOCKS)
def test_guide_python_code(code: str) -> None:
    comments = {
        token.start[0]: (token.string[1:].strip(), token.line.lstrip()[0] == "#")
        for token in tokenize.generate_tokens(io.StringIO(code).readline)
        if token.type == tokenize.COMMENT
    }
    namespace: dict[str, Any] = {}
    for node in ast.parse(code).body:
        end = node.end_lineno or node.lineno
        if isinstance(node, ast.Expr):
            value = eval(
                compile(ast.Expression(node.value), "guide", "eval"), namespace
            )
            line = end if end in comments else end + 1
            if line in comments:
                assert render(value) == comments.pop(line)[0]
        else:
            exec(compile(ast.Module([node], []), "guide", "exec"), namespace)
        column = re.fullmatch(r"(\w+): (.+)", comments.get(end + 1, ("", False))[0])
        if column and isinstance(node, ast.Assign):
            target = node.targets[0]
            assert isinstance(target, ast.Subscript)
            assert isinstance(target.value, ast.Name)
            cells = namespace[target.value.id][column[1]]
            assert (
                ", ".join("NaN" if cell != cell else str(cell) for cell in cells)
                == (column[2])
            )
            del comments[end + 1]
    # A comment on its own line states a result, so none may go unchecked.
    assert not [text for text, own_line in comments.values() if own_line]
