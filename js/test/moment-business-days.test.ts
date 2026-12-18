// SPDX-FileCopyrightText: 2026 Karthik P
// SPDX-License-Identifier: MIT

import { execFileSync } from "node:child_process";
import { afterEach, describe, expect, it } from "vitest";
import { NoWorkingTimeError } from "workclock";
import moment from "workclock/moment-business-days";

afterEach(() => {
  moment.locale("en");
  moment.defineLocale("workclock-test", null);
});

describe("workclock business date semantics", () => {
  it("adds a business day in the local calendar even for ISO input ending in Z", () => {
    execFileSync(process.execPath, ["--eval", `
      const assert = require("node:assert/strict");
      const moment = require("workclock/moment-business-days");
      const input = "2019-01-03T12:00:00.000Z";
      assert.equal(moment(input).format("YYYY-MM-DD"), "2019-01-04");
      assert.equal(moment(input).businessAdd(1).toISOString(), "2019-01-06T12:00:00.000Z");
      assert.equal(moment.utc(input).businessAdd(1).toISOString(), "2019-01-04T12:00:00.000Z");
    `], {
      cwd: new URL("..", import.meta.url),
      env: { ...process.env, TZ: "Pacific/Apia" },
    });
  });

  it("loads via CommonJS and retains local wall time across DST", () => {
    execFileSync(process.execPath, ["--eval", `
      const assert = require("node:assert/strict");
      const moment = require("workclock/moment-business-days");
      assert.equal(moment, require("moment"));
      assert.equal(moment.utc("2026-01-12").businessSubtract(1).format("YYYY-MM-DD"), "2026-01-09");
      assert.equal(moment("2026-03-06T15:46:00").businessAdd(1).format(), "2026-03-09T15:46:00-04:00");
    `], {
      cwd: new URL("..", import.meta.url),
      env: { ...process.env, TZ: "America/New_York" },
    });
  });

  it("reads locale updates and lets forced dates override holidays and weekends", () => {
    moment.updateLocale("workclock-test", {
      workingWeekdays: [1],
      holidays: ["07/12/2026", "06/12/2026"],
      holidayFormat: "DD/MM/YYYY",
      forcedBusinessDays: ["06/12/2026"],
    });
    const friday = moment.utc("2026-12-04T18:30:00Z");
    expect(friday.businessAdd(1).toISOString()).toBe("2026-12-06T18:30:00.000Z");
    expect(friday.businessAdd(2).format("YYYY-MM-DD")).toBe("2026-12-14");
    moment.updateLocale("workclock-test", { workingWeekdays: [5] });
    expect(friday.isBusinessDay()).toBe(false);
    expect(moment.utc("2026-12-04T18:30:00Z").isBusinessDay()).toBe(true);
  });

  it("preserves wall time, fixed offsets, and upstream copy and mutation behavior", () => {
    const friday = moment.parseZone("2026-03-06T15:46:00-05:00");
    const monday = friday.businessAdd(1);
    expect(monday.format()).toBe("2026-03-09T15:46:00-05:00");
    expect(friday.businessAdd(0)).not.toBe(friday);
    expect(friday.format()).toBe("2026-03-06T15:46:00-05:00");
    expect(monday.prevBusinessDay()).toBe(monday);
    expect(monday.format()).toBe(friday.format());
    expect(friday.nextBusinessDay()).toBe(friday);
    expect(friday.format()).toBe("2026-03-09T15:46:00-05:00");
  });

  it("counts civil dates even when the earlier instant has a later clock time", () => {
    const friday = moment.utc("2026-01-09T18:00:00Z");
    const monday = moment.utc("2026-01-12T08:00:00Z");
    expect(monday.businessDiff(friday, true)).toBe(1);
    expect(friday.businessDiff(monday, true)).toBe(-1);
  });

  it("lists the locale's business days in calendar weeks", () => {
    moment.updateLocale("workclock-test", {
      workingWeekdays: [4, 5, 6],
      holidays: ["2019-02-01"],
    });
    const date = moment.utc("2019-02-02T12:00:00Z");
    const days = date.monthBusinessDays(date);
    expect(days.map((day) => day.date())).toEqual([2]);
    expect(date.monthBusinessWeeks(true)[0]?.map((day) => day.format())).toEqual([
      "2019-02-02T12:00:00Z",
    ]);
    expect(date.monthBusinessWeeks().flat().map((day) => day.date())).toEqual(
      date.monthBusinessDays().map((day) => day.date()),
    );
  });

  it("issue #294: counts only forced dates when no weekdays are enabled", () => {
    moment.updateLocale("workclock-test", {
      workingWeekdays: [],
      forcedBusinessDays: ["2026-01-10", "2026-01-03", "2026-01-03"],
      holidays: ["2026-01-03"],
    });
    const first = moment.utc("2026-01-03");
    const second = moment.utc("2026-01-10");
    expect(first.isBusinessDay()).toBe(true);
    expect(first.businessAdd(1).isSame(second)).toBe(true);
    expect(second.businessSubtract(1).isSame(first)).toBe(true);
    expect(first.businessDiff(second, true)).toBe(-1);
    expect(first.monthBusinessDays().map((date) => date.date())).toEqual([3, 10]);
    expect(() => second.businessAdd(1)).toThrow(NoWorkingTimeError);
  });

  it("crosses long closures and rejects unbounded inputs and empty calendars", () => {
    moment.updateLocale("workclock-test", { workingWeekdays: [1], holidays: ["2026-01-12"] });
    expect(moment.utc("2026-01-05").nextBusinessDay().format("YYYY-MM-DD")).toBe("2026-01-19");
    expect(() => moment.utc("2026-01-05").businessAdd(Infinity)).toThrow(RangeError);
    moment.updateLocale("workclock-test", { workingWeekdays: [] });
    expect(moment.utc("2026-01-05").isBusinessDay()).toBe(false);
    expect(() => moment.utc("2026-01-05").nextBusinessDay()).toThrow(NoWorkingTimeError);
  });
});
