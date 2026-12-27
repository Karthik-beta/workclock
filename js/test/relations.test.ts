// SPDX-FileCopyrightText: 2026 Karthik P
// SPDX-License-Identifier: MIT

// Relations between the operations' own answers on random schedules. They need
// no oracle, so unlike properties.test.ts they run at millisecond resolution,
// in the years 1900 to 2200 and with many holidays and special dates.
// crates/workclock/tests/relations.rs has the full set; these are the ones
// that also exercise the conversions in the binding.

import * as fc from "fast-check";
import { describe, expect, test } from "vitest";

import { type Period, Schedule, type Weekday, WorkclockError } from "../node.js";
import {
  type HolidaySpec,
  type RuleSpec,
  scheduleOptions,
  type ScheduleSpec,
  type SpecialDaySpec,
} from "./support/fixture.js";

const HOUR = 3_600_000;
const DAY = 24 * HOUR;
/**
 * Instants stay this many days from the anchor date, so that a range is
 * shorter than the cap on a period's length.
 */
const REACH = 180;
const WEEKDAYS: Weekday[] = ["mon", "tue", "wed", "thu", "fri", "sat", "sun"];
// Besides zones with ordinary DST: a half-hour change (Lord Howe), an offset
// with seconds until 1937 (Amsterdam) and a skipped date (Apia).
const ZONES = [
  "UTC",
  "Asia/Kolkata",
  "America/New_York",
  "Europe/London",
  "Australia/Lord_Howe",
  "Europe/Amsterdam",
  "Pacific/Apia",
];

const iso = (t: number) => new Date(t).toISOString();
const isoDate = (t: number) => iso(t).slice(0, 10);

const zone = fc.constantFrom(...ZONES);

/** Mostly quarter hours, so that rules touch, and otherwise any millisecond. */
const time = fc
  .oneof(
    { arbitrary: fc.integer({ min: 0, max: 95 }).map((quarter) => quarter * (HOUR / 4)), weight: 3 },
    { arbitrary: fc.integer({ min: 0, max: DAY - 1 }), weight: 1 },
  )
  .map((ms) => iso(ms).slice(11, 23));

const rule: fc.Arbitrary<RuleSpec> = fc.record(
  { start: time, end: time, days: fc.subarray(WEEKDAYS, { minLength: 1 }), zone },
  { requiredKeys: ["start", "end", "days"] },
);

type Case = { spec: ScheduleSpec; a: number; b: number; c: number };

/** A random schedule and three instants in order, all around one date. */
const cases: fc.Arbitrary<Case> = fc
  .integer({ min: Date.UTC(1900, 0, 1) / DAY, max: Date.UTC(2200, 11, 31) / DAY })
  .chain((anchor) => {
    const near = fc.integer({ min: anchor - REACH, max: anchor + REACH }).map((day) => isoDate(day * DAY));
    const holidays: fc.Arbitrary<HolidaySpec> = fc.record(
      { dates: fc.array(near, { minLength: 1, maxLength: 50 }), zone },
      { requiredKeys: ["dates"] },
    );
    const specialDay: fc.Arbitrary<SpecialDaySpec> = fc.record(
      { start: time, end: time, dates: fc.array(near, { minLength: 1, maxLength: 20 }), zone },
      { requiredKeys: ["start", "end", "dates"] },
    );
    const instant = fc.integer({ min: (anchor - REACH) * DAY, max: (anchor + REACH) * DAY });
    return fc.record({
      spec: fc.record({
        zone,
        workdays: fc.array(rule, { minLength: 1, maxLength: 3 }),
        breaks: fc.array(rule, { maxLength: 2 }),
        holidays: fc.array(holidays, { maxLength: 2 }),
        specialdays: fc.array(specialDay, { maxLength: 2 }),
      }),
      instants: fc.tuple(instant, instant, instant),
    });
  })
  .map(({ spec, instants }) => {
    const [a, b, c] = instants.sort((x, y) => x - y);
    return { spec, a, b, c };
  });

/**
 * The result, or `undefined` if there is no working time or, as when a shift
 * lasts a moment a week, the answer is out of range.
 */
function found<T>(f: () => T): T | undefined {
  try {
    return f();
  } catch (error) {
    if (error instanceof WorkclockError) return undefined;
    throw error;
  }
}

/** Checks `relation` on random cases, skipping schedules without working time. */
function check<T>(extra: fc.Arbitrary<T>, relation: (schedule: Schedule, c: Case, extra: T) => void) {
  fc.assert(
    fc.property(cases, extra, (c, x) => {
      const schedule = found(() => new Schedule(scheduleOptions(c.spec)));
      if (schedule !== undefined) relation(schedule, c, x);
    }),
  );
}

const nothing = fc.constant(undefined);
const pair = ({ start, end }: Period) => [start.getTime(), end.getTime()] as const;
const between = (s: Schedule, a: number, b: number) => s.between(new Date(a), new Date(b));
const periods = (s: Schedule, a: number, b: number) => s.periods(new Date(a), new Date(b)).map(pair);

describe("relations between the operations", () => {
  test("add and sub are exact", () => {
    const duration = fc.integer({ min: -2000 * HOUR, max: 2000 * HOUR });
    check(duration, (schedule, { a: t }, d) => {
      const x = found(() => schedule.add(new Date(t), d).getTime());
      if (x === undefined) return;
      expect(between(schedule, t, x)).toBe(d);
      expect(schedule.sub(new Date(t), 0 - d).getTime()).toBe(x);
      if (d > 0) expect(schedule.isWorking(new Date(x - 1))).toBe(true);
      if (d < 0) expect(schedule.isWorking(new Date(x))).toBe(true);
    });
  });

  test("between is antisymmetric and additive", () => {
    check(nothing, (schedule, { a, b, c }) => {
      expect(between(schedule, b, a)).toBe(0 - between(schedule, a, b));
      expect(between(schedule, a, b) + between(schedule, b, c)).toBe(between(schedule, a, c));
    });
  });

  test("periods sum to between, and split at an instant they join up", () => {
    check(nothing, (schedule, { a, b, c }) => {
      const whole = periods(schedule, a, c);
      expect(whole.reduce((sum, [start, end]) => sum + end - start, 0)).toBe(between(schedule, a, c));
      const [left, right] = [periods(schedule, a, b), periods(schedule, b, c)];
      const last = left.at(-1);
      const first = right[0];
      if (last !== undefined && first !== undefined && last[1] === first[0]) {
        left.pop();
        right[0] = [last[0], first[1]];
      }
      expect([...left, ...right]).toEqual(whole);
    });
  });

  test("nextPeriod and previousPeriod agree with periods", () => {
    check(nothing, (schedule, { a, c }) => {
      const whole = periods(schedule, a, c);
      if (whole.length === 0) return;
      const [nextStart, nextEnd] = pair(schedule.nextPeriod(new Date(a)));
      expect([nextStart, Math.min(nextEnd, c)]).toEqual(whole[0]);
      const [previousStart, previousEnd] = pair(schedule.previousPeriod(new Date(c)));
      expect([Math.max(previousStart, a), previousEnd]).toEqual(whole.at(-1));
    });
  });

  test("changes are the edges of periods", () => {
    check(nothing, (schedule, { a, b, c }) => {
      // Periods are clipped to the range, so its own ends are not edges.
      const edges = periods(schedule, a, c).flat().filter((x) => a < x && x < c);
      const within = (x: Date | null) =>
        x !== null && a < x.getTime() && x.getTime() < c ? x.getTime() : undefined;
      const next = schedule.nextChange(new Date(b));
      expect(within(next)).toBe(edges.find((x) => x > b));
      expect(within(schedule.previousChange(new Date(b)))).toBe(edges.filter((x) => x <= b).at(-1));
      expect(schedule.status(new Date(b))).toEqual(
        schedule.isWorking(new Date(b))
          ? { isOpen: true, closesAt: next }
          : { isOpen: false, opensAt: next },
      );
    });
  });

  test("a holiday never adds working time", () => {
    check(nothing, (schedule, { spec, a, b, c }) => {
      const holidays = [...(spec.holidays ?? []), { dates: [isoDate(b)] }];
      const withHoliday = new Schedule(scheduleOptions({ ...spec, holidays }));
      expect(between(withHoliday, a, c)).toBeLessThanOrEqual(between(schedule, a, c));
    });
  });

  test("rule order and duplicates do not matter", () => {
    check(nothing, (schedule, { spec, a, c }) => {
      const options = scheduleOptions(spec);
      const rules = [...options.rules].reverse().concat(options.rules);
      const shuffled = new Schedule({ ...options, rules });
      expect(periods(shuffled, a, c)).toEqual(periods(schedule, a, c));
    });
  });

  test("business days add up in one direction", () => {
    // `m` is not 0, which rolls a date that is not a business day.
    const m = fc.integer({ min: 1, max: 100 });
    const n = fc.integer({ min: 0, max: 100 });
    check(fc.tuple(m, n, fc.constantFrom(1, -1)), (schedule, { b }, [m, n, sign]) => {
      const date = isoDate(b);
      const once = found(() => schedule.addBusinessDays(date, sign * (m + n)));
      const twice = found(() => schedule.addBusinessDays(schedule.addBusinessDays(date, sign * m), sign * n));
      if (once !== undefined && twice !== undefined) expect(twice).toBe(once);
    });
  });
});
