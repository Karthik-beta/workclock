// Property tests: the engine against the oracle on random schedules, around
// the 2026 DST transitions of zones with whole-hour, half-hour and odd
// offsets.

import fc from "fast-check";
import { describe, expect, test } from "vitest";

import { Schedule, type Weekday } from "../node.js";
import {
  type HolidaySpec,
  type RuleSpec,
  scheduleOptions,
  type ScheduleSpec,
  type SpecialDaySpec,
} from "./support/fixture.js";
import { Oracle } from "./support/oracle.js";

const MINUTE = 60_000;
const DAY = 86_400_000;
const WEEKDAYS: Weekday[] = ["mon", "tue", "wed", "thu", "fri", "sat", "sun"];
const ZONES = [
  "UTC",
  "Europe/London",
  "America/New_York",
  "America/Santiago",
  "Asia/Kolkata",
  "Australia/Lord_Howe",
  "Pacific/Chatham",
];
const WINDOW_START = Date.UTC(2026, 2, 1);
const WINDOW_DAYS = 45;

const zone = fc.constantFrom(...ZONES);

const time = fc
  .tuple(fc.integer({ min: 0, max: 23 }), fc.constantFrom(0, 15, 30, 45))
  .map(([h, m]) => `${String(h).padStart(2, "0")}:${String(m).padStart(2, "0")}`);

const rule: fc.Arbitrary<RuleSpec> = fc.record(
  {
    start: time,
    end: time,
    days: fc.subarray(WEEKDAYS, { minLength: 1 }),
    zone,
  },
  { requiredKeys: ["start", "end", "days"] },
);

const day = fc
  .integer({ min: 0, max: WINDOW_DAYS })
  .map((d) => new Date(WINDOW_START + d * DAY).toISOString().slice(0, 10));

const holidays: fc.Arbitrary<HolidaySpec> = fc.record(
  { dates: fc.uniqueArray(day, { minLength: 1, maxLength: 4 }), zone },
  { requiredKeys: ["dates"] },
);

/** Local dates in the window on which a zone used here changes its offset. */
const transitionDates = [
  ...new Set(
    ZONES.flatMap((timeZone) => {
      const format = new Intl.DateTimeFormat("en-CA", { timeZone, timeZoneName: "longOffset" });
      const offset = (t: number) => format.formatToParts(t).find((p) => p.type === "timeZoneName")?.value;
      const local = new Intl.DateTimeFormat("en-US", { timeZone, year: "numeric", month: "2-digit", day: "2-digit" });
      const date = (t: number) => {
        const part = (type: string) => local.formatToParts(t).find((p) => p.type === type)?.value;
        return `${part("year")}-${part("month")}-${part("day")}`;
      };
      const dates: string[] = [];
      for (let t = WINDOW_START; t < WINDOW_START + WINDOW_DAYS * DAY; t += 30 * MINUTE) {
        if (offset(t) !== offset(t + 30 * MINUTE)) {
          dates.push(date(t + 30 * MINUTE));
        }
      }
      return dates;
    }),
  ),
];

/**
 * Up to 20 dates, so that queries often meet one, and many of them on DST
 * changes. One in five lasts 24 hours.
 */
const specialDay: fc.Arbitrary<SpecialDaySpec> = fc
  .record(
    {
      start: time,
      end: fc.option(time, { freq: 5 }),
      dates: fc.array(fc.oneof({ arbitrary: day, weight: 3 }, fc.constantFrom(...transitionDates)), {
        minLength: 1,
        maxLength: 20,
      }),
      zone,
    },
    { requiredKeys: ["start", "end", "dates"] },
  )
  .map(({ end, ...rest }) => ({ ...rest, end: end ?? rest.start }));

const spec: fc.Arbitrary<ScheduleSpec> = fc
  .record({
    zone,
    workdays: fc.array(rule, { minLength: 1, maxLength: 2 }),
    breaks: fc.array(rule, { maxLength: 2 }),
    holidays: fc.array(holidays, { maxLength: 1 }),
    specialdays: fc.array(specialDay, { maxLength: 2 }),
    onHoliday: fc.boolean(),
  })
  .map(({ onHoliday, ...s }) => {
    // Random dates rarely meet, so put a special day on a holiday on purpose.
    const [holiday] = s.holidays;
    const [special, ...others] = s.specialdays;
    if (!onHoliday || holiday?.dates === undefined || special === undefined) {
      return s;
    }
    return { ...s, specialdays: [{ ...special, dates: [...special.dates, holiday.dates[0]] }, ...others] };
  });

const instant = fc.integer({ min: 0, max: WINDOW_DAYS * 24 * 60 }).map((m) => WINDOW_START + m * MINUTE);

const minutes = (max: number) => fc.integer({ min: -max, max }).map((m) => m * MINUTE);

type Built = { engine: Schedule; oracle: Oracle };

/** Both implementations, or neither when the spec has no working time. */
function build(s: ScheduleSpec): Built | undefined {
  const engine = attempt(() => new Schedule(scheduleOptions(s)));
  const oracle = attempt(() => Oracle.build(s));
  expect(kind(engine)).toBe(kind(oracle));
  return engine instanceof Schedule && oracle instanceof Oracle ? { engine, oracle } : undefined;
}

function attempt<T>(f: () => T): T | { error: string } {
  try {
    return f();
  } catch (error) {
    const kind = (error as { kind?: unknown }).kind;
    if (typeof kind === "string") {
      return { error: kind };
    }
    throw error;
  }
}

function kind(result: unknown): string | undefined {
  return (result as { error?: string }).error;
}

describe("the engine agrees with the oracle", () => {
  test("between", () => {
    fc.assert(
      fc.property(spec, instant, minutes(10 * 24 * 60), (s, a, d) => {
        const built = build(s);
        if (built !== undefined) {
          expect(built.engine.between(new Date(a), new Date(a + d))).toBe(built.oracle.between(a, a + d));
        }
      }),
    );
  });

  test("add", () => {
    fc.assert(
      fc.property(spec, instant, minutes(3 * 24 * 60), (s, t, d) => {
        const built = build(s);
        if (built !== undefined) {
          const engine = attempt(() => built.engine.add(new Date(t), d).getTime());
          expect(engine).toEqual(attempt(() => built.oracle.add(t, d)));
        }
      }),
    );
  });

  test("sub", () => {
    fc.assert(
      fc.property(spec, instant, minutes(3 * 24 * 60), (s, t, d) => {
        const built = build(s);
        if (built !== undefined) {
          const engine = attempt(() => built.engine.sub(new Date(t), d).getTime());
          expect(engine).toEqual(attempt(() => built.oracle.sub(t, d)));
        }
      }),
    );
  });
});

describe("the engine agrees with the oracle on the new queries", () => {
  test("isWorking", () => {
    fc.assert(
      fc.property(spec, instant, (s, t) => {
        const built = build(s);
        if (built !== undefined) {
          expect(built.engine.isWorking(new Date(t))).toBe(built.oracle.isWorking(t));
        }
      }),
    );
  });

  test("periods", () => {
    fc.assert(
      fc.property(spec, instant, minutes(3 * 24 * 60), (s, a, d) => {
        const built = build(s);
        if (built !== undefined) {
          const periods = built.engine
            .periods(new Date(a), new Date(a + d))
            .map(({ start, end }) => [start.getTime(), end.getTime()]);
          expect(periods).toEqual(built.oracle.periods(a, a + d));
        }
      }),
    );
  });
});

describe("engine invariants", () => {
  test("between undoes add", () => {
    fc.assert(
      fc.property(spec, instant, minutes(5 * 24 * 60), (s, t, d) => {
        const built = build(s);
        if (built !== undefined) {
          const result = built.engine.add(new Date(t), d);
          expect(built.engine.between(new Date(t), result)).toBe(d);
        }
      }),
    );
  });

  test("between undoes sub", () => {
    fc.assert(
      fc.property(spec, instant, minutes(5 * 24 * 60), (s, t, d) => {
        const built = build(s);
        if (built !== undefined) {
          const result = built.engine.sub(new Date(t), d);
          expect(built.engine.between(result, new Date(t))).toBe(d);
        }
      }),
    );
  });

  test("nextPeriod is working time from t or later", () => {
    fc.assert(
      fc.property(spec, instant, (s, t) => {
        const built = build(s);
        if (built !== undefined) {
          const { start, end } = built.engine.nextPeriod(new Date(t));
          expect(start.getTime()).toBeGreaterThanOrEqual(t);
          expect(built.engine.between(start, end)).toBe(end.getTime() - start.getTime());
          expect(built.engine.between(new Date(t), start)).toBe(0);
        }
      }),
    );
  });

  test("previousPeriod is working time up to t or earlier", () => {
    fc.assert(
      fc.property(spec, instant, (s, t) => {
        const built = build(s);
        if (built !== undefined) {
          const { start, end } = built.engine.previousPeriod(new Date(t));
          expect(end.getTime()).toBeLessThanOrEqual(t);
          expect(built.engine.between(start, end)).toBe(end.getTime() - start.getTime());
          expect(built.engine.between(end, new Date(t))).toBe(0);
        }
      }),
    );
  });
});
