// SPDX-FileCopyrightText: 2026 Karthik P
// SPDX-License-Identifier: MIT

// Runs `tests/fixtures/design_examples.json` against the engine and against
// the oracle, so neither can drift from DESIGN.md.

import { describe, expect, test } from "vitest";

import { Schedule } from "../node.js";
import { type Case, load, scheduleOptions, type ScheduleSpec } from "./support/fixture.js";
import { engine, type Implementation, outcome } from "./support/operations.js";
import { Oracle, OracleError } from "./support/oracle.js";

const fixture = load();

function expected(c: Case): ReturnType<typeof outcome> {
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
    const build = () => engine(new Schedule(scheduleOptions(fixture.schedules[c.schedule])));
    expect(outcome(c, build)).toEqual(expected(c));
  });
});

describe("oracle", () => {
  test.each(fixture.cases.map((c) => [c.id, c] as const))("%s", (_, c) => {
    expect(outcome(c, () => oracle(fixture.schedules[c.schedule]))).toEqual(expected(c));
  });

  test("reports errors as OracleError", () => {
    expect(() => Oracle.build({ zone: "Mars/Olympus_Mons" })).toThrow(OracleError);
  });
});
