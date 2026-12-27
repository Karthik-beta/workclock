# SPDX-FileCopyrightText: 2026 Karthik P
# SPDX-License-Identifier: MIT

"""Recurring holidays: the shared fixture, python-holidays and the API."""

from __future__ import annotations

import copy
import json
import pickle
from collections.abc import Callable
from datetime import date, time
from typing import Any
from zoneinfo import ZoneInfo

import holidays
import numpy as np
import pytest
from support.expansion import build_holiday_rules
from support.fixture import PATH
from workclock import HolidayRules, Holidays, RecurringHoliday, Schedule, WorkDay

EXPANSIONS = json.loads(PATH.read_text(encoding="utf-8"))["expansions"]

JAN, FEB, MAY, JUN, JUL, AUG, SEP, OCT, NOV, DEC = 1, 2, 5, 6, 7, 8, 9, 10, 11, 12
MON, THU = 0, 3


@pytest.mark.parametrize("case", EXPANSIONS, ids=[c["id"] for c in EXPANSIONS])
def test_expansions_match_every_design_example(case: dict[str, Any]) -> None:
    first, last = case["years"]
    if "error" in case["expect"]:
        assert case["expect"]["error"] == "invalid_holiday_rule"
        with pytest.raises(ValueError, match="invalid holiday rule: "):
            build_holiday_rules(case)
        return
    expected = {date.fromisoformat(d) for d in case["expect"]["dates"]}
    assert build_holiday_rules(case).expand(range(first, last + 1)) == Holidays(
        expected
    )


def test_us_federal_holidays_match_python_holidays() -> None:
    fixed, nth = RecurringHoliday.fixed, RecurringHoliday.nth_weekday
    rules = HolidayRules(
        [
            fixed(JAN, 1),
            nth(JAN, 3, MON, first_year=1986),
            nth(FEB, 3, MON),
            RecurringHoliday.last_weekday(MAY, MON),
            fixed(JUN, 19, first_year=2021),
            fixed(JUL, 4),
            nth(SEP, 1, MON),
            nth(OCT, 2, MON),
            fixed(NOV, 11),
            nth(NOV, 4, THU),
            fixed(DEC, 25),
        ],
        observed="nearest",
    )
    years = range(1986, 2101)
    # python-holidays also lists the weekend date of a holiday that moved.
    published = {d for d in holidays.country_holidays("US", years=years)}
    assert rules.expand(years).dates == {d for d in published if d.weekday() < 5}


@pytest.mark.parametrize(
    ("make", "numbers"),
    [
        (RecurringHoliday.nth_weekday, (MAY, 1, MON)),
        (RecurringHoliday.last_weekday, (MAY, MON)),
        (RecurringHoliday.weekday_before, (JUN, 1, MON)),
        (RecurringHoliday.weekday_after, (JUN, 1, MON)),
        (RecurringHoliday.easter, ()),
        (RecurringHoliday.orthodox_easter, ()),
    ],
)
def test_first_and_last_year_bound_every_rule(
    make: Callable[..., RecurringHoliday], numbers: tuple[int, ...]
) -> None:
    rules = HolidayRules([make(*numbers, first_year=2027, last_year=2028)])
    years = sorted(d.year for d in rules.expand(range(2026, 2030)).dates)
    assert years == [2027, 2028]


def test_orthodox_easter_defaults_to_easter_sunday() -> None:
    rules = HolidayRules([RecurringHoliday.orthodox_easter()])
    assert rules.expand(2026).dates == {date(2026, 4, 12)}


def test_expanded_holidays_are_a_rule() -> None:
    christmas = HolidayRules([RecurringHoliday.fixed(DEC, 25)])
    office = Schedule([WorkDay(time(9), time(17)), christmas.expand(2026)])
    assert not office.is_business_day(date(2026, 12, 25))
    assert office.is_business_day(date(2028, 12, 25))


def test_expand_takes_a_year_or_years_and_a_zone() -> None:
    rules = HolidayRules([RecurringHoliday.easter()])
    easter = Holidays([date(2026, 4, 5)], time_zone="Asia/Kolkata")
    assert rules.expand(2026, time_zone=ZoneInfo("Asia/Kolkata")) == easter
    assert rules.expand(iter([2026, 2026])) == Holidays(easter.dates)
    assert rules.expand(np.array([2026])) == Holidays(easter.dates)
    assert rules.expand([]) == Holidays([])


def test_the_first_and_last_years_of_date() -> None:
    new_year = HolidayRules([RecurringHoliday.fixed(JAN, 1)], observed="previous")
    assert new_year.expand([1, 9999]).dates == {date(1, 1, 1), date(9999, 1, 1)}


@pytest.mark.parametrize("year", [0, 10_000, 10**30, -1])
def test_years_outside_date_are_rejected(year: int) -> None:
    with pytest.raises(ValueError, match="years must be from 1 to 9999, got"):
        HolidayRules([]).expand(year)
    with pytest.raises(ValueError, match="years must be from 1 to 9999, got"):
        RecurringHoliday.fixed(JAN, 1, first_year=year)
    with pytest.raises(ValueError, match="years must be from 1 to 9999, got"):
        RecurringHoliday.fixed(JAN, 1, last_year=year)


def test_bad_values_are_rejected() -> None:
    with pytest.raises(ValueError, match="the month does not have that day"):
        RecurringHoliday.weekday_before(4, 31, MON)
    with pytest.raises(ValueError, match="numbers out of range for easter"):
        RecurringHoliday.easter(10**30)
    with pytest.raises(ValueError, match="month must be from 1 to 12"):
        RecurringHoliday.fixed(300, 1)
    with pytest.raises(TypeError):
        RecurringHoliday.fixed(12.0, 25)  # type: ignore[arg-type]
    for weekday in (7, -1, True, "mon"):
        with pytest.raises(ValueError, match="weekday must be an integer from 0"):
            RecurringHoliday.last_weekday(MAY, weekday)  # type: ignore[arg-type]
        with pytest.raises(ValueError, match="weekday must be an integer from 0"):
            HolidayRules([], weekend=[weekday])  # type: ignore[list-item]
    with pytest.raises(ValueError, match=r"observed must be one of 'none', .* 'later'"):
        HolidayRules([], observed="later")  # type: ignore[arg-type]
    with pytest.raises(TypeError, match="expected a RecurringHoliday, got"):
        HolidayRules([date(2026, 12, 25)])  # type: ignore[list-item]
    with pytest.raises(TypeError):
        HolidayRules([]).expand("2026")  # type: ignore[arg-type]


def test_rules_are_comparable_values() -> None:
    def rules() -> HolidayRules:
        juneteenth = RecurringHoliday.fixed(JUN, 19, first_year=2021)
        return HolidayRules([juneteenth], observed="nearest")

    assert rules() == rules()
    assert hash(rules()) == hash(rules())
    assert rules() != HolidayRules(rules().holidays)
    assert copy.deepcopy(rules()) == rules()
    assert pickle.loads(pickle.dumps(rules())) == rules()


def test_holidays_come_from_class_methods_only() -> None:
    with pytest.raises(TypeError, match=r"class method, such as RecurringHoliday\."):
        RecurringHoliday()
    christmas = RecurringHoliday.fixed(12, 25, first_year=2000)
    for copied in (pickle.loads(pickle.dumps(christmas)), copy.deepcopy(christmas)):
        assert copied == christmas


def test_repr_shows_how_to_make_a_holiday() -> None:
    for text in [
        "RecurringHoliday.fixed(12, 25)",
        "RecurringHoliday.nth_weekday(11, 4, 3, first_year=1942)",
        "RecurringHoliday.easter(-2, last_year=2030)",
    ]:
        assert repr(eval(text)) == text
