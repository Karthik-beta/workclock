# SPDX-FileCopyrightText: 2027 Vinod Guruswamy
# SPDX-License-Identifier: MIT

"""Move a croniter run into working hours.

croniter works out when a job is due; workclock moves that moment to the
next time the office is open. The office is open Monday to Friday,
09:00-17:00 Asia/Kolkata, with a 13:00-14:00 break.
"""

from datetime import datetime, time
from zoneinfo import ZoneInfo

from croniter import croniter

from workclock import Break, Schedule, WorkDay

office = Schedule(
    [WorkDay(time(9), time(17)), Break(time(13), time(14))],
    time_zone="Asia/Kolkata",
)


def move_into_working_hours(due: datetime) -> datetime:
    """Return `due` if the office is open, else when it next opens."""
    status = office.status(due)
    if status.is_open:
        return due
    if status.opens_at is None:
        raise RuntimeError("schedule has no future opening")
    return status.opens_at


if __name__ == "__main__":
    kolkata = ZoneInfo("Asia/Kolkata")
    for after in (
        datetime(2027, 1, 1, 18, 0, tzinfo=kolkata),  # Friday evening
        datetime(2027, 1, 1, 13, 0, tzinfo=kolkata),  # Friday lunch break
        datetime(2027, 1, 1, 10, 0, tzinfo=kolkata),  # Friday morning
    ):
        due = croniter("30 * * * *", after).get_next(datetime)
        run_at = move_into_working_hours(due)
        print(f"{due:%a %d %b %H:%M} -> {run_at:%a %d %b %H:%M}")

























