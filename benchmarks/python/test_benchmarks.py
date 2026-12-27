# SPDX-FileCopyrightText: 2026 Karthik P
# SPDX-License-Identifier: MIT

"""The cases from `benchmarks/README.md`.

Each runs against workclock's typed API, its businesstimedelta-compatible API,
businesstimedelta 1.0.1 itself and `stdlib.py`, a hand-written loop over
datetime and zoneinfo.
"""

from collections.abc import Callable
from datetime import UTC, datetime
from typing import Any

import business_duration
import businesstimedelta
import holidays
import numpy as np
import pytest
import stdlib
from cases import BUSINESS_DURATION, Between, office, pairs, rules
from pytest_benchmark.fixture import BenchmarkFixture
from workclock import compat
from workclock.compat.business_duration import businessDuration

IMPLEMENTATIONS: dict[str, Callable[[], Between]] = {
    "workclock": lambda: office().between,
    "workclock.compat": lambda: rules(compat),
    "businesstimedelta": lambda: rules(businesstimedelta),
    "stdlib": lambda: stdlib.between,
}


@pytest.fixture(params=list(IMPLEMENTATIONS))
def between(request: pytest.FixtureRequest) -> Between:
    benchmark: BenchmarkFixture = request.getfixturevalue("benchmark")
    benchmark.extra_info["implementation"] = request.param
    return IMPLEMENTATIONS[request.param]()


@pytest.mark.benchmark(group="single")
def test_single(benchmark: BenchmarkFixture, between: Between) -> None:
    a = datetime(2026, 3, 10, 10, 15, tzinfo=UTC)
    b = datetime(2026, 3, 10, 15, 45, tzinfo=UTC)
    benchmark(between, a, b)


@pytest.mark.benchmark(group="single")
@pytest.mark.parametrize("module", [compat, businesstimedelta], ids=["compat", "btd"])
def test_single_python_holidays(benchmark: BenchmarkFixture, module: Any) -> None:  # noqa: ANN401
    # compat fills the object in for 1970 to 2100: 1,156 dates.
    between = rules(module, holidays.country_holidays("GB", subdiv="ENG"))
    benchmark.extra_info["implementation"] = f"{module.__name__}, python-holidays"
    a = datetime(2026, 3, 10, 10, 15, tzinfo=UTC)
    b = datetime(2026, 3, 10, 15, 45, tzinfo=UTC)
    benchmark(between, a, b)


@pytest.mark.benchmark(group="business_duration")
@pytest.mark.parametrize(
    ("implementation", "function"),
    [
        ("workclock.compat.business_duration", businessDuration),
        ("business-duration", business_duration.businessDuration),
    ],
    ids=["compat", "upstream"],
)
def test_business_duration(
    benchmark: BenchmarkFixture,
    implementation: str,
    function: Callable[..., float],
) -> None:
    benchmark.extra_info["implementation"] = implementation
    assert benchmark(function, *BUSINESS_DURATION) == 5.5


@pytest.mark.benchmark(group="year")
def test_year(benchmark: BenchmarkFixture, between: Between) -> None:
    a = datetime(2026, 1, 1, tzinfo=UTC)
    b = datetime(2027, 1, 1, tzinfo=UTC)
    benchmark(between, a, b)


@pytest.mark.benchmark(group="batch")
def test_batch(benchmark: BenchmarkFixture, between: Between) -> None:
    starts, ends = pairs(1_000_000)
    # businesstimedelta takes about half an hour for one round.
    slow = benchmark.extra_info["implementation"] == "businesstimedelta"
    benchmark.pedantic(
        lambda: [between(a, b) for a, b in zip(starts, ends, strict=True)],
        rounds=1 if slow else 3,
    )


@pytest.mark.benchmark(group="batch")
def test_batch_many(benchmark: BenchmarkFixture) -> None:
    schedule = office()
    starts, ends = pairs(1_000_000)
    benchmark.extra_info["implementation"] = "workclock between_many"
    benchmark.pedantic(schedule.between_many, (starts, ends), rounds=5)


@pytest.mark.benchmark(group="batch")
def test_batch_numpy(benchmark: BenchmarkFixture) -> None:
    schedule = office()
    i = np.arange(1_000_000, dtype=np.int64)
    starts = np.datetime64("2026-01-01T00:00") + (i * 7919 % 525_600).astype("m8[m]")
    ends = starts + (i * 104_729 % 10_080).astype("m8[m]")
    benchmark.extra_info["implementation"] = "workclock between_many, NumPy"
    benchmark.pedantic(schedule.between_many, (starts, ends), rounds=5)
