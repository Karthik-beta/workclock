# SPDX-FileCopyrightText: 2026 Karthik P
# SPDX-License-Identifier: MIT

"""Every change to the public API shows in review (ADR 0030)."""

import os

import pytest
from support.public_api import SNAPSHOT, render


# mutmut adds methods of its own to every class.
@pytest.mark.skipif("MUTANT_UNDER_TEST" in os.environ, reason="runs under mutmut")
def test_public_api_matches_its_snapshot() -> None:
    assert render() == SNAPSHOT.read_text(encoding="utf-8"), (
        "the public API changed; if that is intended, add a changelog fragment and "
        "run `uv run python tests/python/support/public_api.py`"
    )
