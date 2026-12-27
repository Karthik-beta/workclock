// SPDX-FileCopyrightText: 2026 Karthik P
// SPDX-License-Identifier: MIT

// Loader for `tests/fixtures/design_examples.json`.

import { readFileSync } from "node:fs";

import type { HolidayRulesOptions, RecurringHoliday, Rule, ScheduleOptions, Weekday } from "../../node.js";

export type ErrorKind = "no_working_time" | "out_of_range" | "unknown_zone";

export interface RuleSpec {
  start: string;
  end: string;
  days: Weekday[];
  zone?: string;
}

export interface HolidaySpec {
  dates?: string[];
  ranges?: [string, string][];
  zone?: string;
}

export interface SpecialDaySpec {
  start: string;
  end: string;
  dates: string[];
  zone?: string;
}

export interface ScheduleSpec {
  zone: string;
  workdays?: RuleSpec[];
  breaks?: RuleSpec[];
  holidays?: HolidaySpec[];
  specialdays?: SpecialDaySpec[];
}

/** Both members have the same sign, or are 0. */
export interface Duration {
  seconds: number;
  nanoseconds?: number;
}

export type Op =
  | { op: "between"; a: string; b: string }
  | ({ op: "add" | "sub"; t: string } & Duration)
  | { op: "next_period" | "previous_period" | "is_working"; t: string }
  | { op: "status" | "next_change" | "previous_change"; t: string }
  | { op: "periods"; a: string; b: string }
  | { op: "hours_on" | "is_business_day"; date: string }
  | { op: "business_days"; a: string; b: string }
  | { op: "add_business_days"; date: string; n: number; roll?: FixtureRoll }
  | { op: "business_date_of"; t: string; cutoff?: string }
  | { op: "build" };

export type FixtureRoll = "following" | "preceding" | "modified_following" | "modified_preceding";

export type Expect =
  | Duration
  | { instant: string }
  | { period: [start: string, end: string] }
  | { working: boolean }
  | { status: { is_open: boolean; change: string | null } }
  | { change: string | null }
  | { periods: [start: string, end: string][] }
  | { business_day: boolean }
  | { count: number }
  | { date: string }
  | { error: ErrorKind };

export type Case = Op & { id: string; schedule: string; expect: Expect };

/** A set of recurring holidays, its `[first, last]` years and its dates. */
export interface ExpansionInput {
  holidays: ({ type: string } & Record<string, unknown>)[];
  observed?: HolidayRulesOptions["observed"];
  weekend?: Weekday[];
  years: [number, number];
}

export interface Expansion extends ExpansionInput {
  id: string;
  expect: { dates: string[] } | { error: "invalid_holiday_rule" };
}

export interface Fixture {
  expansions: Expansion[];
  schedules: Record<string, ScheduleSpec>;
  cases: Case[];
  combined_schedules: Record<string, [left: string, operator: "intersect" | "union" | "minus", right: string]>;
  combinations: Case[];
}

const PATH = new URL("../../../tests/fixtures/design_examples.json", import.meta.url);

export function load(): Fixture {
  return JSON.parse(readFileSync(PATH, "utf8")) as Fixture;
}

export function toMillis({ seconds, nanoseconds = 0 }: Duration): number {
  return seconds * 1000 + nanoseconds / 1_000_000;
}

export function toDuration(ms: number): Duration {
  const nanoseconds = (ms % 1000) * 1_000_000;
  // Adding 0 turns -0 into 0.
  const seconds = Math.trunc(ms / 1000) + 0;
  return nanoseconds === 0 ? { seconds } : { nanoseconds, seconds };
}

/** Every date listed or inside a range, as `YYYY-MM-DD`. */
export function allDates(holidays: HolidaySpec): string[] {
  const dates = new Set(holidays.dates);
  for (const [start, end] of holidays.ranges ?? []) {
    for (let d = Date.parse(start); d <= Date.parse(end); d += 86_400_000) {
      dates.add(new Date(d).toISOString().slice(0, 10));
    }
  }
  return [...dates];
}

export function scheduleOptions(spec: ScheduleSpec): ScheduleOptions {
  const hours = (type: "workday" | "break") => (r: RuleSpec): Rule => ({
    type,
    start: r.start,
    end: r.end,
    days: r.days,
    ...(r.zone === undefined ? {} : { timeZone: r.zone }),
  });
  return {
    timeZone: spec.zone,
    rules: [
      ...(spec.workdays ?? []).map(hours("workday")),
      ...(spec.breaks ?? []).map(hours("break")),
      ...(spec.holidays ?? []).map(
        (h): Rule => ({
          type: "holidays",
          dates: allDates(h),
          ...(h.zone === undefined ? {} : { timeZone: h.zone }),
        }),
      ),
      ...(spec.specialdays ?? []).map(
        (s): Rule => ({
          type: "specialday",
          start: s.start,
          end: s.end,
          dates: s.dates,
          ...(s.zone === undefined ? {} : { timeZone: s.zone }),
        }),
      ),
    ],
  };
}

const camelCase = (name: string) => name.replace(/_(.)/g, (_, letter: string) => letter.toUpperCase());

export function holidayRulesOptions(spec: ExpansionInput): HolidayRulesOptions {
  return {
    holidays: spec.holidays.map(
      (holiday) =>
        Object.fromEntries(
          Object.entries(holiday).map(([key, value]) => [
            camelCase(key),
            key === "type" ? camelCase(holiday.type) : value,
          ]),
        ) as unknown as RecurringHoliday,
    ),
    ...(spec.observed === undefined ? {} : { observed: spec.observed }),
    ...(spec.weekend === undefined ? {} : { weekend: spec.weekend }),
  };
}
