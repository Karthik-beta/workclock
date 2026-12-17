// SPDX-FileCopyrightText: 2026 Karthik P
// SPDX-License-Identifier: MIT

// Runs `tests/fixtures/design_examples.json` against the engine and against
// the oracle, so neither can drift from DESIGN.md.

import { describe, expect, test } from "vitest";

import { type Period, type Roll, Schedule } from "../node.js";
import { type Case, type FixtureRoll, load, scheduleOptions, type ScheduleSpec } from "./support/fixture.js";
import { Oracle, OracleError } from "./support/oracle.js";

type Outcome =
  | { seconds: number }
  | { instant: number }
  | { period: [number, number] }
  | { working: boolean }
  | { status: [isOpen: boolean, change: number | null] }
  | { change: number | null }
  | { periods: [number, number][] }
  | { business_day: boolean }
  | { count: number }
  | { date: string }
  | { error: string }
  | { built: true };

interface Implementation {
  between(a: string, b: string): number;
  add(t: string, ms: number): number;
  sub(t: string, ms: number): number;
  nextPeriod(t: string): [number, number];
  previousPeriod(t: string): [number, number];
  isWorking(t: string): boolean;
  status(t: string): [isOpen: boolean, change: number | null];
  nextChange(t: string): number | null;
  previousChange(t: string): number | null;
  periods(a: string, b: string): [number, number][];
  hoursOn(date: string): [number, number][];
  isBusinessDay(date: string): boolean;
  businessDays(a: string, b: string): number;
  addBusinessDays(date: string, n: number, roll?: Roll): string;
  businessDateOf(t: string, cutoff?: string): string;
}

const ROLLS: Record<FixtureRoll, Roll> = {
  following: "following",
  preceding: "preceding",
  modified_following: "modifiedFollowing",
  modified_preceding: "modifiedPreceding",
};

const fixture = load();

function expected(c: Case): Outcome {
  if ("instant" in c.expect) {
    return { instant: Date.parse(c.expect.instant) };
  }
  if ("period" in c.expect) {
    const [start, end] = c.expect.period;
    return { period: [Date.parse(start), Date.parse(end)] };
  }
  if ("periods" in c.expect) {
    return {
      periods: c.expect.periods.map(([start, end]) => [Date.parse(start), Date.parse(end)]),
    };
  }
  if ("status" in c.expect) {
    const { is_open, change } = c.expect.status;
    return { status: [is_open, change === null ? null : Date.parse(change)] };
  }
  if ("change" in c.expect) {
    const { change } = c.expect;
    return { change: change === null ? null : Date.parse(change) };
  }
  return c.expect;
}

function outcome(c: Case, build: (spec: ScheduleSpec) => Implementation): Outcome {
  try {
    const schedule = build(fixture.schedules[c.schedule]);
    switch (c.op) {
      case "build":
        return { built: true };
      case "between":
        return { seconds: schedule.between(c.a, c.b) / 1000 };
      case "add":
        return { instant: schedule.add(c.t, c.seconds * 1000) };
      case "sub":
        return { instant: schedule.sub(c.t, c.seconds * 1000) };
      case "next_period":
        return { period: schedule.nextPeriod(c.t) };
      case "previous_period":
        return { period: schedule.previousPeriod(c.t) };
      case "is_working":
        return { working: schedule.isWorking(c.t) };
      case "status":
        return { status: schedule.status(c.t) };
      case "next_change":
        return { change: schedule.nextChange(c.t) };
      case "previous_change":
        return { change: schedule.previousChange(c.t) };
      case "periods":
        return { periods: schedule.periods(c.a, c.b) };
      case "hours_on":
        return { periods: schedule.hoursOn(c.date) };
      case "is_business_day":
        return { business_day: schedule.isBusinessDay(c.date) };
      case "business_days":
        return { count: schedule.businessDays(c.a, c.b) };
      case "add_business_days":
        return {
          date: schedule.addBusinessDays(c.date, c.n, c.roll === undefined ? undefined : ROLLS[c.roll]),
        };
      case "business_date_of":
        return { date: schedule.businessDateOf(c.t, c.cutoff) };
    }
  } catch (error) {
    const kind = (error as { kind?: unknown }).kind;
    if (typeof kind === "string") {
      return { error: kind };
    }
    throw error;
  }
}

function engine(spec: ScheduleSpec): Implementation {
  const schedule = new Schedule(scheduleOptions(spec));
  return {
    between: (a, b) => schedule.between(a, b),
    add: (t, ms) => schedule.add(t, ms).getTime(),
    sub: (t, ms) => schedule.sub(t, ms).getTime(),
    nextPeriod: (t) => times(schedule.nextPeriod(t)),
    previousPeriod: (t) => times(schedule.previousPeriod(t)),
    isWorking: (t) => schedule.isWorking(t),
    status: (t) => {
      const status = schedule.status(t);
      const change = status.isOpen ? status.closesAt : status.opensAt;
      return [status.isOpen, change?.getTime() ?? null];
    },
    nextChange: (t) => schedule.nextChange(t)?.getTime() ?? null,
    previousChange: (t) => schedule.previousChange(t)?.getTime() ?? null,
    periods: (a, b) => schedule.periods(a, b).map(times),
    hoursOn: (date) => schedule.hoursOn(date).map(times),
    isBusinessDay: (date) => schedule.isBusinessDay(date),
    businessDays: (a, b) => schedule.businessDays(a, b),
    addBusinessDays: (date, n, roll) => schedule.addBusinessDays(date, n, roll),
    businessDateOf: (t, cutoff) => schedule.businessDateOf(t, cutoff),
  };
}

function times(period: Period): [number, number] {
  return [period.start.getTime(), period.end.getTime()];
}

function oracle(spec: ScheduleSpec): Implementation {
  const schedule = Oracle.build(spec);
  return {
    between: (a, b) => schedule.between(Date.parse(a), Date.parse(b)),
    add: (t, ms) => schedule.add(Date.parse(t), ms),
    sub: (t, ms) => schedule.sub(Date.parse(t), ms),
    nextPeriod: (t) => schedule.nextPeriod(Date.parse(t)),
    previousPeriod: (t) => schedule.previousPeriod(Date.parse(t)),
    isWorking: (t) => schedule.isWorking(Date.parse(t)),
    status: (t) => [schedule.isWorking(Date.parse(t)), schedule.nextChange(Date.parse(t))],
    nextChange: (t) => schedule.nextChange(Date.parse(t)),
    previousChange: (t) => schedule.previousChange(Date.parse(t)),
    periods: (a, b) => schedule.periods(Date.parse(a), Date.parse(b)),
    hoursOn: (date) => schedule.hoursOn(date),
    isBusinessDay: (date) => schedule.isBusinessDay(date),
    businessDays: (a, b) => schedule.businessDays(a, b),
    addBusinessDays: (date, n, roll) => schedule.addBusinessDays(date, n, roll),
    businessDateOf: (t, cutoff) => schedule.businessDateOf(Date.parse(t), cutoff),
  };
}

describe("engine", () => {
  test.each(fixture.cases.map((c) => [c.id, c] as const))("%s", (_, c) => {
    expect(outcome(c, engine)).toEqual(expected(c));
  });
});

describe("oracle", () => {
  test.each(fixture.cases.map((c) => [c.id, c] as const))("%s", (_, c) => {
    expect(outcome(c, oracle)).toEqual(expected(c));
  });

  test("reports errors as OracleError", () => {
    expect(() => Oracle.build({ zone: "Mars/Olympus_Mons" })).toThrow(OracleError);
  });
});
