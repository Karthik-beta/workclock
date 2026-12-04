// Runs `tests/fixtures/design_examples.json` against the engine and against
// the oracle, so neither can drift from DESIGN.md.

import { describe, expect, test } from "vitest";

import { type Period, Schedule } from "../node.js";
import { type Case, load, scheduleOptions, type ScheduleSpec } from "./support/fixture.js";
import { Oracle, OracleError } from "./support/oracle.js";

type Outcome =
  | { seconds: number }
  | { instant: number }
  | { period: [number, number] }
  | { working: boolean }
  | { periods: [number, number][] }
  | { error: string }
  | { built: true };

interface Implementation {
  between(a: string, b: string): number;
  add(t: string, ms: number): number;
  sub(t: string, ms: number): number;
  nextPeriod(t: string): [number, number];
  previousPeriod(t: string): [number, number];
  isWorking(t: string): boolean;
  periods(a: string, b: string): [number, number][];
}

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
      case "periods":
        return { periods: schedule.periods(c.a, c.b) };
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
    periods: (a, b) => schedule.periods(a, b).map(times),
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
    periods: (a, b) => schedule.periods(Date.parse(a), Date.parse(b)),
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
