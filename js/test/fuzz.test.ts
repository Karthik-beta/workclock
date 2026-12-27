// SPDX-FileCopyrightText: 2026 Karthik P
// SPDX-License-Identifier: MIT

// Fuzzes the JavaScript binding: arbitrary arguments to every public entry
// point. Whatever comes in, a call returns or throws `TypeError`, `RangeError`
// or a `WorkclockError`. Anything else fails, such as the `RuntimeError` a
// panic in the WebAssembly module becomes.

import * as fc from "fast-check";
import { expect, test } from "vitest";

import { Schedule, WorkclockError } from "../node.js";

function attempt(f: () => unknown): unknown {
  try {
    return f();
  } catch (error) {
    if (error instanceof TypeError || error instanceof RangeError) return undefined;
    if (error instanceof WorkclockError) return undefined;
    throw error;
  }
}

const junk = fc.anything({ withBigInt: true, withDate: true, withTypedArray: true });

/** Mostly `arb`, and now and then junk. */
const maybe = <T>(arb: fc.Arbitrary<T>) =>
  fc.oneof({ arbitrary: arb, weight: 3 }, { arbitrary: junk, weight: 1 });

/** A stand-in for a Temporal object, recognised by its `Symbol.toStringTag`. */
const temporal = (tag: string, fields: Record<string, fc.Arbitrary<unknown>>) =>
  fc.record({ ...fields, text: fc.string() }).map(({ text, ...rest }) => ({
    ...rest,
    [Symbol.toStringTag]: tag,
    toString: () => text,
  }));

const dates = fc.date({ noInvalidDate: false });
const isoInstants = fc
  .date({ noInvalidDate: true })
  .map((d) => d.toISOString());
const instants = maybe(
  fc.oneof(
    dates,
    isoInstants,
    fc.string(),
    temporal("Temporal.Instant", { epochNanoseconds: fc.bigInt() }),
    temporal("Temporal.ZonedDateTime", { epochNanoseconds: fc.bigInt() }),
    temporal("Temporal.PlainDate", {}),
  ),
);
const plainDates = maybe(
  fc.oneof(
    isoInstants.map((s) => s.slice(0, s.indexOf("T"))),
    fc.string(),
    temporal("Temporal.PlainDate", {}),
    temporal("Temporal.Instant", { epochNanoseconds: fc.bigInt() }),
    dates,
  ),
);
const durations = maybe(
  fc.oneof(
    fc.double(),
    fc.integer(),
    fc.bigInt(),
    temporal("Temporal.Duration", {
      hours: fc.double(),
      minutes: fc.integer(),
      seconds: fc.double(),
      milliseconds: fc.double(),
      days: fc.integer(),
    }),
  ),
);
const times = maybe(
  fc.oneof(
    fc
      .tuple(fc.integer({ min: 0, max: 25 }), fc.integer({ min: 0, max: 61 }))
      .map(([h, m]) => `${String(h).padStart(2, "0")}:${String(m).padStart(2, "0")}`),
    fc.string(),
  ),
);
const zones = maybe(
  fc.oneof(
    fc.constantFrom("UTC", "america/new_york", "Etc/GMT+14", "Pacific/Apia", "../etc", ""),
    fc.string(),
  ),
);
const weekdays = maybe(
  fc.array(
    maybe(fc.oneof(fc.constantFrom("mon", "tue", "wed", "thu", "fri", "sat", "sun"), fc.string())),
    { maxLength: 8 },
  ),
);
const dateLists = maybe(fc.array(plainDates, { maxLength: 4 }));
const rules = maybe(
  fc.oneof(
    fc.record(
      {
        type: fc.constantFrom("workday", "break"),
        start: times,
        end: times,
        days: weekdays,
        timeZone: zones,
      },
      { requiredKeys: ["type", "start", "end"] },
    ),
    fc.record({ type: fc.constant("holidays"), dates: dateLists, timeZone: zones }, {
      requiredKeys: ["type", "dates"],
    }),
    fc.record(
      { type: fc.constant("specialday"), start: times, end: times, dates: dateLists, timeZone: zones },
      { requiredKeys: ["type", "start", "end", "dates"] },
    ),
  ),
);
const instantLists = maybe(
  fc.oneof(
    fc.array(instants, { maxLength: 3 }),
    fc.array(fc.double(), { maxLength: 3 }).map((xs) => Float64Array.from(xs)),
  ),
);
const durationLists = maybe(
  fc.oneof(
    durations,
    fc.array(durations, { maxLength: 3 }),
    fc.array(fc.double(), { maxLength: 3 }).map((xs) => Float64Array.from(xs)),
  ),
);
const dateArrays = maybe(fc.array(plainDates, { maxLength: 3 }));
const rolls = maybe(fc.oneof(fc.constantFrom("following", "modifiedPreceding"), fc.string()));
const counts = maybe(fc.oneof(fc.integer(), fc.double(), fc.bigInt()));

// Each call goes through `any`, as the point is to pass what the types forbid.
type Call = (s: any) => unknown;
const calls: fc.Arbitrary<Call> = fc.oneof(
  fc.tuple(instants, instants).map(([a, b]): Call => (s) => s.between(a, b)),
  fc.tuple(instants, durations).map(([t, d]): Call => (s) => s.add(t, d)),
  fc.tuple(instants, durations).map(([t, d]): Call => (s) => s.sub(t, d)),
  instants.map((t): Call => (s) => s.nextPeriod(t)),
  instants.map((t): Call => (s) => s.previousPeriod(t)),
  instants.map((t): Call => (s) => s.isWorking(t)),
  instants.map((t): Call => (s) => s.status(t)),
  instants.map((t): Call => (s) => s.nextChange(t)),
  instants.map((t): Call => (s) => s.previousChange(t)),
  fc.tuple(instants, instants).map(([a, b]): Call => (s) => s.periods(a, b)),
  fc.tuple(instants, instants).map(([a, b]): Call => (s) => {
    const iterator = s.iterPeriods(a, b);
    for (let i = 0; i < 50 && !iterator.next().done; i++);
  }),
  plainDates.map((d): Call => (s) => s.hoursOn(d)),
  plainDates.map((d): Call => (s) => s.isBusinessDay(d)),
  fc.tuple(plainDates, plainDates).map(([a, b]): Call => (s) => s.businessDays(a, b)),
  fc.tuple(plainDates, counts, rolls).map(([d, n, r]): Call => (s) => s.addBusinessDays(d, n, r)),
  fc.tuple(instants, maybe(fc.option(times))).map(([t, c]): Call => (s) => s.businessDateOf(t, c)),
  fc.tuple(instantLists, instantLists).map(([a, b]): Call => (s) => s.betweenMany(a, b)),
  fc.tuple(instantLists, durationLists).map(([t, d]): Call => (s) => s.addMany(t, d)),
  fc.tuple(instantLists, durationLists).map(([t, d]): Call => (s) => s.subMany(t, d)),
  instantLists.map((t): Call => (s) => s.statusMany(t)),
  instantLists.map((t): Call => (s) => s.nextChangeMany(t)),
  instantLists.map((t): Call => (s) => s.previousChangeMany(t)),
  dateArrays.map((d): Call => (s) => s.isBusinessDayMany(d)),
  fc.tuple(dateArrays, dateArrays).map(([a, b]): Call => (s) => s.businessDaysMany(a, b)),
  fc
    .tuple(dateArrays, maybe(fc.oneof(counts, fc.array(counts, { maxLength: 3 }))), rolls)
    .map(([d, n, r]): Call => (s) => s.addBusinessDaysMany(d, n, r)),
);

// An ordinary workday comes first, so that most schedules build and the calls run.
const workday = { type: "workday", start: "09:00", end: "17:00" };

test("any input throws only documented errors", () => {
  let built = 0;
  fc.assert(
    fc.property(
      fc.array(rules, { maxLength: 5 }),
      fc.oneof(fc.constant(undefined), zones),
      fc.array(calls, { minLength: 1, maxLength: 8 }),
      (extra, timeZone, sequence) => {
        // Rules that fail on their own are dropped, so one bad rule does not
        // keep the rest from running.
        const valid = (rule: unknown) =>
          attempt(() => new Schedule({ rules: [workday, rule] as any })) !== undefined;
        const options = { timeZone, rules: [workday, ...extra.filter(valid)] };
        const schedule = attempt(() => new Schedule(options as any));
        if (!(schedule instanceof Schedule)) return;
        built++;
        for (const call of sequence) attempt(() => call(schedule));
      },
    ),
    { numRuns: fc.readConfigureGlobal().numRuns ?? 500 },
  );
  expect(built).toBeGreaterThan(150);
});

test("junk options throw only documented errors", () => {
  fc.assert(
    fc.property(junk, (options) => {
      attempt(() => new Schedule(options as any));
    }),
  );
});
