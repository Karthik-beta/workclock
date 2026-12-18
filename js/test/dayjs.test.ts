// SPDX-FileCopyrightText: 2026 Karthik P
// SPDX-License-Identifier: MIT

import { execFileSync } from "node:child_process";
import dayjs, { type BusinessHoursMap } from "dayjs";
import "dayjs/locale/fr.js";
import utc from "dayjs/plugin/utc.js";
import { afterEach, beforeEach, expect, test } from "vitest";
import { NoWorkingTimeError } from "workclock";
import businessTime from "workclock/dayjs";

dayjs.extend(utc);
dayjs.extend(businessTime);
const defaults = structuredClone(dayjs.getBusinessTime());
const closed: BusinessHoursMap = {
  sunday: null, monday: null, tuesday: null, wednesday: null,
  thursday: null, friday: null, saturday: null,
};

beforeEach(() => {
  dayjs.setBusinessTime(structuredClone(defaults));
  dayjs.setHolidays([]);
});
afterEach(() => dayjs.locale("en"));

test("keeps calendar settings on the active global locale", () => {
  const monday = dayjs("2026-01-05 12:00");
  dayjs.setHolidays(["2026-01-05"]);
  expect(monday.isHoliday()).toBe(true);
  dayjs.locale("fr");
  expect(monday.isHoliday()).toBe(false);
  expect(monday.isBusinessDay()).toBe(true);
  dayjs.setBusinessTime(closed);
  expect(monday.isBusinessTime()).toBe(false);
  dayjs.locale("en");
  expect(monday.isHoliday()).toBe(true);
});

test("reads in-place changes through the upstream configuration getters", () => {
  const monday = dayjs("2026-01-05 10:00");
  expect(monday.isBusinessTime()).toBe(true);
  dayjs.getBusinessTime().monday![0].start = "11:00:00";
  expect(monday.nextBusinessTime().format("HH:mm")).toBe("11:00");
  dayjs.getHolidays().push("2026-01-05");
  expect(monday.isBusinessTime()).toBe(false);
});

test("counts signed amounts and bounds searches with no work (upstream #6)", () => {
  const monday = dayjs("2026-01-05 10:00");
  expect(monday.addBusinessTime(-1, "hour").format("HH:mm")).toBe("09:00");
  expect(monday.subtractBusinessDays(-1).format("YYYY-MM-DD HH:mm")).toBe("2026-01-06 10:00");
  expect(() => monday.addBusinessDays(1.5)).toThrow(RangeError);
  dayjs.setBusinessTime(closed);
  expect(monday.isBusinessDay()).toBe(false);
  expect(monday.isBusinessTime()).toBe(false);
  expect(() => monday.nextBusinessDay()).toThrow(NoWorkingTimeError);
  expect(() => monday.addBusinessHours(1)).toThrow(NoWorkingTimeError);
});

test("finds the earliest same-day opening even when segments are out of order (upstream #7)", () => {
  dayjs.setBusinessTime({
    ...defaults,
    monday: [{ start: "13:00:00", end: "17:00:00" }, { start: "09:00:00", end: "12:00:00" }],
  });
  expect(dayjs("2026-01-05 08:00").nextBusinessTime().format("YYYY-MM-DD HH:mm"))
    .toBe("2026-01-05 09:00");
});

test("does not add a spurious minute around midnight (upstream #11)", () => {
  const almostAllDay = [{ start: "00:00:00", end: "23:59:59" }];
  dayjs.setBusinessTime({ ...closed, monday: almostAllDay, tuesday: almostAllDay, wednesday: almostAllDay });
  const start = dayjs.utc("2023-01-16T23:59:59Z");
  expect(start.addBusinessHours(24).toISOString()).toBe("2023-01-18T00:00:01.000Z");
  const allDay = [{ start: "00:00:00", end: "00:00:00" }];
  dayjs.setBusinessTime({ ...closed, monday: allDay, tuesday: allDay });
  const due = start.addBusinessHours(24);
  expect(due.isUTC()).toBe(true);
  expect(due.toISOString()).toBe("2023-01-17T23:59:59.000Z");
});

test("uses the engine's overnight and holiday edges", () => {
  dayjs.setBusinessTime({ ...closed, friday: [{ start: "22:00:00", end: "06:00:00" }] });
  const saturday = dayjs("2026-01-10 01:00");
  expect(saturday.isBusinessDay()).toBe(false);
  expect(saturday.isBusinessTime()).toBe(true);
  expect(saturday.addBusinessHours(2).format("HH:mm")).toBe("03:00");
  dayjs.setHolidays(["2026-01-10"]);
  expect(saturday.isBusinessTime()).toBe(false);
  expect(dayjs("2026-01-10 00:00").isBusinessTime()).toBe(false);
  expect(saturday.lastBusinessTime().format("YYYY-MM-DD HH:mm")).toBe("2026-01-10 00:00");
});

test("counts zero business days inside one weekend closure (upstream #13)", () => {
  const saturday = dayjs("2026-01-10 10:00");
  const sunday = dayjs("2026-01-11 10:00");
  expect(saturday.businessDaysDiff(sunday)).toBe(0);
  expect(sunday.businessDaysDiff(saturday)).toBe(0);
});

test("preserves the closing boundary for queries and zero amounts", () => {
  const close = dayjs("2026-01-05 17:00");
  expect(close.isBusinessTime()).toBe(true);
  expect(close.nextBusinessTime().valueOf()).toBe(close.valueOf());
  expect(close.addBusinessMinutes(0).valueOf()).toBe(close.valueOf());
  expect(close.addBusinessMinutes(1).format("YYYY-MM-DD HH:mm")).toBe("2026-01-06 09:01");
  const saturday = dayjs("2026-01-10 12:00");
  expect(saturday.addBusinessDays(0).valueOf()).toBe(saturday.valueOf());
  expect(saturday.subtractBusinessHours(0).format("YYYY-MM-DD HH:mm")).toBe("2026-01-09 17:00");
});

test("counts all complete minutes across intermediate segments", () => {
  dayjs.setBusinessTime({
    ...closed,
    monday: [
      { start: "09:00:00", end: "10:00:00" },
      { start: "11:00:00", end: "12:00:00" },
      { start: "13:00:00", end: "14:00:00" },
    ],
  });
  const start = dayjs("2026-01-05 09:30:30");
  const end = dayjs("2026-01-05 13:30:45");
  expect(start.businessMinutesDiff(end)).toBe(120);
  expect(end.businessHoursDiff(start)).toBe(-2);
});

test("uses elapsed time across the host zone's spring transition", () => {
  const result = execFileSync(process.execPath, ["--input-type=module", "--eval", `
    import dayjs from "dayjs";
    import businessTime from "workclock/dayjs";
    dayjs.extend(businessTime);
    dayjs.setBusinessTime({
      ...dayjs.getBusinessTime(), sunday: [{ start: "00:00:00", end: "05:00:00" }],
    });
    console.log(dayjs("2026-03-08 00:30").addBusinessHours(3).format("HH:mm Z"));
  `], { env: { ...process.env, TZ: "America/New_York" }, encoding: "utf8" });
  expect(result.trim()).toBe("04:30 -04:00");
});
