// SPDX-FileCopyrightText: 2026 Karthik P
// SPDX-License-Identifier: MIT

import { describe, expect, test } from "vitest";

import { type CombinedSchedule, Schedule } from "../node.js";
import { type Case, load, scheduleOptions, toDuration, toMillis } from "./support/fixture.js";

const fixture = load();

function find(name: string): Schedule | CombinedSchedule {
  const combined = fixture.combined_schedules[name];
  if (combined === undefined) {
    return new Schedule(scheduleOptions(fixture.schedules[name]));
  }
  const [left, operator, right] = combined;
  return find(left)[operator](find(right));
}

const iso = (date: Date | null) => date?.toISOString().replace(".000Z", "Z") ?? null;

function run(schedule: Schedule | CombinedSchedule, c: Case): unknown {
  switch (c.op) {
    case "between":
      return toDuration(schedule.between(c.a, c.b));
    case "add":
    case "sub":
      return { instant: iso(schedule[c.op](c.t, toMillis(c))) };
    case "next_period":
    case "previous_period": {
      const { start, end } = c.op === "next_period" ? schedule.nextPeriod(c.t) : schedule.previousPeriod(c.t);
      return { period: [iso(start), iso(end)] };
    }
    case "status": {
      const status = schedule.status(c.t);
      return { status: { is_open: status.isOpen, change: iso(status.isOpen ? status.closesAt : status.opensAt) } };
    }
    case "next_change":
      return { change: iso(schedule.nextChange(c.t)) };
    case "previous_change":
      return { change: iso(schedule.previousChange(c.t)) };
    case "periods":
      return { periods: schedule.periods(c.a, c.b).map(({ start, end }) => [iso(start), iso(end)]) };
    default:
      throw new Error(`no combined schedule has ${c.op}`);
  }
}

describe("DESIGN.md examples", () => {
  test.each(fixture.combinations)("$id", (c) => {
    const schedule = find(c.schedule);
    if ("error" in c.expect) {
      expect(() => run(schedule, c)).toThrow(expect.objectContaining({ kind: c.expect.error }));
    } else {
      expect(run(schedule, c)).toEqual(c.expect);
    }
  });
});

const office = (timeZone: string) =>
  new Schedule({ timeZone, rules: [{ type: "workday", start: "09:00", end: "17:00" }] });

test("the operands stay usable", () => {
  const london = office("Europe/London");
  const newYork = office("America/New_York");
  const both = london.intersect(newYork);
  const none = both.minus(both);
  const [a, b] = ["2026-01-05T00:00:00Z", "2026-01-06T00:00:00Z"];
  expect([london, newYork, both, none].map((s) => s.between(a, b) / 3_600_000)).toEqual([8, 8, 3, 0]);
  london.free();
  newYork.free();
  expect(both.between(a, b)).toBe(3 * 3_600_000);
});

test("batch methods and iterPeriods match the single ones", () => {
  const both = office("Europe/London").intersect(office("America/New_York"));
  const t = Array.from({ length: 50 }, (_, i) => new Date(Date.UTC(2026, 0, 5, 7 * i)));
  const end = new Date("2027-01-01T00:00:00Z");
  expect(both.betweenMany(t, t.map(() => end))).toEqual(t.map((a) => both.between(a, end)));
  expect(both.addMany(t, 3_600_000)).toEqual(t.map((a) => both.add(a, 3_600_000)));
  expect(both.subMany(t, 3_600_000)).toEqual(t.map((a) => both.sub(a, 3_600_000)));
  expect(both.statusMany(t)).toEqual(t.map((a) => both.status(a)));
  expect(both.nextChangeMany(t)).toEqual(t.map((a) => both.nextChange(a)));
  expect(both.previousChangeMany(t)).toEqual(t.map((a) => both.previousChange(a)));
  expect(t.map((a) => both.isWorking(a))).toEqual(both.statusMany(t).map((s) => s.isOpen));
  expect([...both.iterPeriods(t[0], end)]).toEqual(both.periods(t[0], end));
});

test("a combined schedule has no operations on dates", () => {
  const both = office("UTC").union(office("Asia/Kolkata"));
  for (const name of ["hoursOn", "isBusinessDay", "businessDays", "addBusinessDays", "businessDateOf"]) {
    expect(name in office("UTC")).toBe(true);
    expect(name in both).toBe(false);
  }
});

test.each(["intersect", "union", "minus"] as const)("%s takes only schedules", (operator) => {
  for (const other of [null, undefined, 1, "office", {}, { _combineAfter: 1 }]) {
    const combine = () => office("UTC")[operator](other as unknown as Schedule);
    expect(combine).toThrow(TypeError);
    expect(combine).toThrow("other must be a Schedule or a CombinedSchedule");
  }
});
