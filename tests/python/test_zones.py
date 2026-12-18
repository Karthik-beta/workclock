# SPDX-FileCopyrightText: 2026 Karthik P
# SPDX-License-Identifier: MIT

from __future__ import annotations

from datetime import UTC, timedelta, timezone, tzinfo
from zoneinfo import ZoneInfo

import pytest
import pytz
from dateutil.tz import gettz
from workclock._zones import zone_name


@pytest.mark.parametrize(
    ("zone", "name"),
    [
        ("Asia/Kolkata", "Asia/Kolkata"),
        (ZoneInfo("Europe/London"), "Europe/London"),
        (pytz.timezone("America/New_York"), "America/New_York"),
        (pytz.utc, "UTC"),
        (UTC, "UTC"),
    ],
)
def test_supported_zones_give_their_iana_name(zone: str | tzinfo, name: str) -> None:
    assert zone_name(zone) == name


@pytest.mark.parametrize(
    "zone",
    [
        timezone(timedelta(hours=5, minutes=30)),
        pytz.FixedOffset(330),
    ],
)
def test_zones_without_an_iana_name_are_rejected(zone: tzinfo) -> None:
    with pytest.raises(TypeError, match="has no IANA name"):
        zone_name(zone)


def test_dateutil_zone_has_no_supported_iana_name() -> None:
    zone = gettz("America/New_York")
    assert zone is not None
    with pytest.raises(TypeError, match="has no IANA name"):
        zone_name(zone)
