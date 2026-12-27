// SPDX-FileCopyrightText: 2026 Karthik P
// SPDX-License-Identifier: MIT

import { type CombinedSchedule, type Period, type Roll, Schedule } from "../../node.js";
import { type Duration, type FixtureRoll, type Op, toDuration, toMillis } from "./fixture.ts";

type Outcome =
  | Duration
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

export interface Implementation {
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

export function outcome(c: Op, build: () => Implementation): Outcome {
  try {
    const schedule = build();
    switch (c.op) {
      case "build":
        return { built: true };
      case "between":
        return toDuration(schedule.between(c.a, c.b));
      case "add":
        return { instant: schedule.add(c.t, toMillis(c)) };
      case "sub":
        return { instant: schedule.sub(c.t, toMillis(c)) };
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

export function engine(schedule: Schedule | CombinedSchedule): Implementation {
  const calendar = (): Schedule => {
    if (!(schedule instanceof Schedule)) {
      throw new Error("operation requires a single schedule");
    }
    return schedule;
  };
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
    hoursOn: (date) => calendar().hoursOn(date).map(times),
    isBusinessDay: (date) => calendar().isBusinessDay(date),
    businessDays: (a, b) => calendar().businessDays(a, b),
    addBusinessDays: (date, n, roll) => calendar().addBusinessDays(date, n, roll),
    businessDateOf: (t, cutoff) => calendar().businessDateOf(t, cutoff),
  };
}

function times(period: Period): [number, number] {
  return [period.start.getTime(), period.end.getTime()];
}
