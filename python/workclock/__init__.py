# SPDX-FileCopyrightText: 2026 Karthik P
# SPDX-License-Identifier: MIT

"""Fast, correct business-time arithmetic: working hours, SLAs and shifts."""

from workclock._errors import (
    NoWorkingTimeError,
    OutOfRangeError,
    UnknownZoneError,
    WorkclockError,
)
from workclock._recurring import HolidayRules, Observed, RecurringHoliday
from workclock._schedule import (
    Break,
    CombinedSchedule,
    Holidays,
    Roll,
    Rule,
    Schedule,
    SpecialDay,
    Status,
    WorkDay,
)
from workclock._workclock import __version__

__all__ = [
    "Break",
    "CombinedSchedule",
    "HolidayRules",
    "Holidays",
    "NoWorkingTimeError",
    "Observed",
    "OutOfRangeError",
    "RecurringHoliday",
    "Roll",
    "Rule",
    "Schedule",
    "SpecialDay",
    "Status",
    "UnknownZoneError",
    "WorkDay",
    "WorkclockError",
    "__version__",
]
