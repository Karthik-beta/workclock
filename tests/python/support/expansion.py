# SPDX-FileCopyrightText: 2026 Karthik P
# SPDX-License-Identifier: MIT

from typing import Any

from workclock import HolidayRules, RecurringHoliday

from support.typed import WEEKDAYS


def build_holiday_rules(spec: dict[str, Any]) -> HolidayRules:
    def holiday(fields: dict[str, Any]) -> RecurringHoliday:
        kwargs = dict(fields)
        if "weekday" in kwargs:
            kwargs["weekday"] = WEEKDAYS.index(kwargs["weekday"])
        made = getattr(RecurringHoliday, kwargs.pop("type"))(**kwargs)
        assert isinstance(made, RecurringHoliday)
        return made

    options = {}
    if "observed" in spec:
        options["observed"] = spec["observed"]
    if "weekend" in spec:
        options["weekend"] = [WEEKDAYS.index(day) for day in spec["weekend"]]
    return HolidayRules(map(holiday, spec["holidays"]), **options)
