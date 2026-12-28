# SPDX-FileCopyrightText: 2026 Karthik P
# SPDX-License-Identifier: MIT

"""Work out how long a night shift lasts, including the nights the clocks change.

Run it with ``uv run python examples/python/overnight.py``.
"""

from datetime import datetime, time, timedelta
from zoneinfo import ZoneInfo

from workclock import Schedule, WorkDay

LONDON = ZoneInfo("Europe/London")

# A shift from 22:00 to 06:00 the next morning, every night of the week.
nights = Schedule([WorkDay(time(22), time(6), days=range(7))], time_zone=LONDON)

# An ordinary night, the night the clocks go forward and the night they go back.
for day in (datetime(2026, 3, 21), datetime(2026, 3, 28), datetime(2026, 10, 24)):
    start = day.replace(hour=22, tzinfo=LONDON)
    end = (day + timedelta(days=1)).replace(hour=6, tzinfo=LONDON)
    worked = nights.between(start, end)
    print(f"{start:%a %d %b %H:%M} -> {end:%a %d %b %H:%M}: {worked}")
