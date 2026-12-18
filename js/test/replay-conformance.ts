// SPDX-FileCopyrightText: 2026 Karthik P
// SPDX-License-Identifier: MIT

import { readFileSync, writeFileSync } from "node:fs";

import { type CombinedSchedule, HolidayRules, Schedule } from "../node.js";
import { type ExpansionInput, holidayRulesOptions, type Op, scheduleOptions, type ScheduleSpec } from "./support/fixture.ts";
import { engine, outcome } from "./support/operations.ts";

type ScheduleDocument = { spec: 1 } & (
  | ScheduleSpec
  | { combine: [ScheduleDocument, "intersect" | "union" | "minus", ScheduleDocument] }
);
type Record = { id: string } & (
  | { op: "expand_holidays"; schedule: null; input: ExpansionInput }
  | { op: Op["op"]; schedule: ScheduleDocument; input: object }
);

function build(document: ScheduleDocument, handles: (Schedule | CombinedSchedule)[]): Schedule | CombinedSchedule {
  if (document.spec !== 1) {
    throw new Error(`unsupported schedule spec ${document.spec}`);
  }
  const schedule = "combine" in document
    ? build(document.combine[0], handles)[document.combine[1]](build(document.combine[2], handles))
    : new Schedule(scheduleOptions(document));
  handles.push(schedule);
  return schedule;
}

const utc = (millis: number) => new Date(millis).toISOString();
const changeAt = (millis: number | null) => millis === null ? null : utc(millis);

function replay(record: Record): object {
  if (record.op === "expand_holidays") {
    const options = holidayRulesOptions(record.input);
    const [first, last] = record.input.years;
    let rules: HolidayRules;
    try {
      rules = new HolidayRules(options);
    } catch (error) {
      if (error instanceof RangeError) {
        return { error: "invalid_holiday_rule" };
      }
      throw error;
    }
    const years = Array.from({ length: last - first + 1 }, (_, i) => first + i);
    try {
      return { dates: rules.expand(years).dates };
    } finally {
      rules.free();
    }
  }

  const handles: (Schedule | CombinedSchedule)[] = [];
  try {
    const op = { ...record.input, op: record.op } as Op;
    const actual = outcome(op, () => engine(build(record.schedule, handles)));
    if ("instant" in actual) {
      return { instant: utc(actual.instant) };
    }
    if ("period" in actual) {
      return { period: actual.period.map(utc) };
    }
    if ("periods" in actual) {
      return { periods: actual.periods.map((period) => period.map(utc)) };
    }
    if ("status" in actual) {
      const [is_open, change] = actual.status;
      return { status: { change: changeAt(change), is_open } };
    }
    if ("change" in actual) {
      return { change: changeAt(actual.change) };
    }
    return actual;
  } finally {
    for (const schedule of handles.reverse()) {
      schedule.free();
    }
  }
}

const [, , source, target] = process.argv;
const input = readFileSync(source, "utf8").replace(/\r?\n$/, "");
const results = input.split(/\r?\n/).map((line) => {
  try {
    const record = JSON.parse(line) as Record;
    return JSON.stringify({ id: record.id, result: replay(record) });
  } catch (cause) {
    throw new Error(`Conformance case: ${line}`, { cause });
  }
});
writeFileSync(target, results.join("\n") + "\n");
