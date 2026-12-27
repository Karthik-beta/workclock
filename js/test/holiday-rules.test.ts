// SPDX-FileCopyrightText: 2026 Karthik P
// SPDX-License-Identifier: MIT

import { describe, expect, test } from "vitest";

import { HolidayRules, type HolidayRulesOptions, Schedule } from "../node.js";
import { holidayRulesOptions, load } from "./support/fixture.js";

const christmas = { type: "fixed", month: 12, day: 25 } as const;

describe("DESIGN.md examples", () => {
  test.each(load().expansions)("$id", (c) => {
    const options = holidayRulesOptions(c);
    if ("error" in c.expect) {
      expect(() => new HolidayRules(options)).toThrow(RangeError);
      return;
    }
    const [first, last] = c.years;
    const years = Array.from({ length: last - first + 1 }, (_, i) => first + i);
    const { dates } = c.expect;
    expect(new HolidayRules(options).expand(years)).toEqual({ type: "holidays", dates });
  });
});

test("the expanded holidays are a rule", () => {
  const rules = new HolidayRules({ holidays: [christmas] });
  const office = new Schedule({
    rules: [
      { type: "workday", start: "09:00", end: "17:00" },
      { ...rules.expand(2026), timeZone: "UTC" },
    ],
  });
  expect(office.isBusinessDay("2026-12-25")).toBe(false);
  expect(office.isBusinessDay("2028-12-25")).toBe(true);
});

test("years before 0000 are written in the extended form", () => {
  const rules = new HolidayRules({ holidays: [christmas] });
  expect(rules.expand([-1, -9999]).dates).toEqual(["-009999-12-25", "-000001-12-25"]);
  expect(rules.expand([]).dates).toEqual([]);
});

describe("errors", () => {
  const build = (options: unknown) => () => new HolidayRules(options as HolidayRulesOptions);
  const holiday = (value: unknown) => build({ holidays: [christmas, value] });

  test.each<[string, () => unknown, typeof TypeError | typeof RangeError, string]>([
    ["options", build(null), TypeError, "expected an options object, got null"],
    ["holidays", build({}), TypeError, "`holidays` must be an array, got undefined"],
    ["holiday", holiday(1), TypeError, "holidays[1]: expected a holiday object, got 1"],
    ["type", holiday({ type: "weekly" }), TypeError, "holidays[1]: holiday `type` must be \"fixed\""],
    [
      "unknown option",
      build({ holidays: [], observe: "next" }),
      TypeError,
      "unknown field `observe`; expected `holidays`, `observed`, `weekend`",
    ],
    [
      "unknown field",
      holiday({ ...christmas, weekday: "mon" }),
      TypeError,
      "holidays[1]: unknown field `weekday`; expected `type`, `month`, `day`, `firstYear`, `lastYear`",
    ],
    ["missing number", holiday({ type: "easter" }), TypeError, "`offset` must be a number, got undefined"],
    ["text number", holiday({ ...christmas, day: "25" }), TypeError, "`day` must be a number, got \"25\""],
    ["fraction", holiday({ ...christmas, day: 1.5 }), RangeError, "`day` must be a whole number, got 1.5"],
    ["month", holiday({ ...christmas, month: 1e9 }), RangeError, "month must be from 1 to 12"],
    ["day", holiday({ ...christmas, day: 32 }), RangeError, "the month does not have that day"],
    [
      "weekday",
      holiday({ type: "lastWeekday", month: 5, weekday: "monday" }),
      RangeError,
      "days must be \"mon\", \"tue\", ... or \"sun\", got \"monday\"",
    ],
    [
      "firstYear",
      holiday({ ...christmas, firstYear: 10_000 }),
      RangeError,
      "`firstYear` must be from -9999 to 9999, got 10000",
    ],
    ["lastYear", holiday({ ...christmas, lastYear: null }), TypeError, "`lastYear` must be a number, got null"],
    ["observed", build({ holidays: [], observed: "later" }), RangeError, "`observed` must be \"none\""],
    ["weekend", build({ holidays: [], weekend: "sat" }), TypeError, "`weekend` must be an array, got \"sat\""],
  ])("%s", (_, act, type, message) => {
    expect(act).toThrow(type);
    expect(act).toThrow(message);
  });

  test("years", () => {
    const rules = new HolidayRules({ holidays: [christmas] });
    expect(() => rules.expand("2026" as never)).toThrow(TypeError);
    expect(() => rules.expand(2026.5)).toThrow("`years` must be a whole number, got 2026.5");
    expect(() => rules.expand([2026, 10_000])).toThrow(
      "item 1: a year must be from -9999 to 9999, got 10000",
    );
  });
});
