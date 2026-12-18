# SPDX-FileCopyrightText: 2026 Karthik P
# SPDX-License-Identifier: MIT

import pytest
from support.fixture import Case, load
from support.operations import run
from support.typed import build

FIXTURE = load()


@pytest.mark.parametrize("case", FIXTURE.cases, ids=[c.id for c in FIXTURE.cases])
def test_typed_api_matches_design_example(case: Case) -> None:
    spec = FIXTURE.schedules[case.schedule]
    assert run(lambda: build(spec), case.op) == case.expect
