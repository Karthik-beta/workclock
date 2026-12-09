// SPDX-FileCopyrightText: 2026 Karthik P
// SPDX-License-Identifier: MIT

import { describe, expect, test } from "vitest";

import { NoWorkingTimeError, OutOfRangeError, Schedule } from "../node.js";

const support = new Schedule({
  timeZone: "Europe/London",
  rules: [
    { type: "workday", start: "09:00", end: "17:00" },
    { type: "break", start: "12:00", end: "13:00" },
    { type: "holidays", dates: ["2026-12-25", "2026-12-28"] },
  ],
});

// Sao Paulo has kept UTC-3 since 2019, so from then on its break covers every
// workday hour, while the Brazilian summer time of earlier years leaves some.
const neverAfter2019 = new Schedule({
  rules: [
    { type: "workday", start: "09:00", end: "10:00", days: ["mon", "tue", "wed", "thu", "fri", "sat", "sun"], timeZone: "Etc/GMT+3" },
    { type: "break", start: "09:00", end: "10:00", days: ["mon", "tue", "wed", "thu", "fri", "sat", "sun"], timeZone: "America/Sao_Paulo" },
  ],
});

/** A stand-in for a Temporal object, recognised by its `Symbol.toStringTag`. */
function temporal<Tag extends string>(tag: Tag, text: string): { readonly [Symbol.toStringTag]: Tag } {
  return Object.create({ [Symbol.toStringTag]: tag, toString: () => text });
}

describe("single dates", () => {
  test("the documented examples", () => {
    expect(support.hoursOn("2026-01-05").map(({ start, end }) => [start.toISOString(), end.toISOString()])).toEqual([
      ["2026-01-05T09:00:00.000Z", "2026-01-05T12:00:00.000Z"],
      ["2026-01-05T13:00:00.000Z", "2026-01-05T17:00:00.000Z"],
    ]);
    expect(support.isBusinessDay("2026-12-24")).toBe(true);
    expect(support.isBusinessDay("2026-12-25")).toBe(false);
    expect(support.businessDays("2026-12-21", "2026-12-28")).toBe(4);
    expect(support.addBusinessDays("2026-12-24", 1)).toBe("2026-12-29");
    expect(support.addBusinessDays("2026-12-26", 0, "preceding")).toBe("2026-12-24");
    expect(support.businessDateOf("2026-12-24T16:00:00Z", "15:00")).toBe("2026-12-29");
  });

  test("businessDateOf reads the instant in the schedule's zone, up to the cutoff", () => {
    // 23:30 UTC on Thursday is Friday 00:30 in London's summer time.
    expect(support.businessDateOf("2026-12-24T23:30:00Z")).toBe("2026-12-24");
    expect(support.businessDateOf("2026-06-25T23:30:00Z")).toBe("2026-06-26");
    expect(support.businessDateOf(new Date("2026-12-24T23:30:00Z"), "23:30")).toBe("2026-12-29");
    expect(support.businessDateOf("2026-12-24T23:29:59.999Z", "23:30")).toBe("2026-12-24");
  });

  test("dates before year 1000 and before year 0 print in a form they parse from", () => {
    for (const date of ["0999-03-04", "0001-01-01", "0000-01-03", "-000001-01-01", "-009999-01-04"]) {
      const rolled = support.addBusinessDays(date, 0);
      expect(rolled).toBe(date);
      expect(support.addBusinessDays(rolled, 0)).toBe(rolled);
    }
    expect(support.addBusinessDays("0999-12-31", 1)).toBe("1000-01-01");
    expect(support.addBusinessDays("0000-01-03", -1)).toBe("-000001-12-31");
  });

  test("an extended year with a plus sign is read", () => {
    expect(support.addBusinessDays("+002026-12-24", 1)).toBe("2026-12-29");
  });

  test("a Temporal.PlainDate is read from its ISO text, whatever its calendar", () => {
    expect(support.isBusinessDay(temporal("Temporal.PlainDate", "2026-12-24"))).toBe(true);
    expect(support.isBusinessDay(temporal("Temporal.PlainDate", "2026-12-25[u-ca=hebrew]"))).toBe(false);
    expect(support.addBusinessDaysMany([temporal("Temporal.PlainDate", "2026-12-24")], 1)).toEqual(["2026-12-29"]);
  });

  test.skipIf(typeof Temporal === "undefined")("native Temporal values work", () => {
    expect(support.isBusinessDay(Temporal.PlainDate.from("2026-12-24"))).toBe(true);
    expect(support.businessDays(Temporal.PlainDate.from("2026-12-21"), "2026-12-28")).toBe(4);
    const hebrew = Temporal.PlainDate.from("2026-12-25").withCalendar("hebrew");
    expect(support.isBusinessDay(hebrew)).toBe(false);
    expect(support.businessDateOf(Temporal.Instant.from("2026-12-24T16:00:00Z"), "15:00")).toBe("2026-12-29");
    // @ts-expect-error a PlainDateTime is not a calendar date
    expect(() => support.isBusinessDay(Temporal.PlainDateTime.from("2026-12-24T09:00"))).toThrow(TypeError);
  });
});

describe("errors", () => {
  test.each<[() => unknown, string]>([
    [
      // @ts-expect-error a Date is an instant
      () => support.isBusinessDay(new Date("2026-12-24T00:00:00Z")),
      'a Date is an instant, not a calendar date; pass a "YYYY-MM-DD" string or a Temporal.PlainDate',
    ],
    [
      // @ts-expect-error a PlainDateTime is not a calendar date
      () => support.hoursOn(temporal("Temporal.PlainDateTime", "2026-12-24T09:00:00")),
      'a Temporal.PlainDateTime is not a calendar date; pass a "YYYY-MM-DD" string or a Temporal.PlainDate',
    ],
    [
      // @ts-expect-error a ZonedDateTime is not a calendar date
      () => support.businessDays(temporal("Temporal.ZonedDateTime", ""), "2026-12-24"),
      "a Temporal.ZonedDateTime is not a calendar date",
    ],
    [
      // @ts-expect-error dates are strings
      () => support.isBusinessDay(20261224),
      'expected a "YYYY-MM-DD" string or a Temporal.PlainDate, got 20261224',
    ],
    [
      // @ts-expect-error n is a number
      () => support.addBusinessDays("2026-12-24", "1"),
      '`n` must be a number of business days, got "1"',
    ],
    [
      // @ts-expect-error n is a number
      () => support.addBusinessDays("2026-12-24", 1n),
      "`n` must be a number of business days, got 1n",
    ],
    [
      // @ts-expect-error n is required
      () => support.addBusinessDays("2026-12-24"),
      "`n` must be a number of business days, got undefined",
    ],
    [
      // @ts-expect-error rolls are strings
      () => support.addBusinessDays("2026-12-24", 0, 1),
      "`roll` must be a string, got 1",
    ],
    [
      // @ts-expect-error the cutoff is a string
      () => support.businessDateOf("2026-12-24T16:00:00Z", 15),
      "`cutoff` must be a string, got 15",
    ],
    [
      // @ts-expect-error dates come in an array
      () => support.isBusinessDayMany("2026-12-24"),
      'expected an array of dates, got "2026-12-24"',
    ],
    [
      // @ts-expect-error n is a number or an array
      () => support.addBusinessDaysMany(["2026-12-24"], "1"),
      '`n` must be a number or an array of numbers, got "1"',
    ],
  ])("throws TypeError: %s", (call, message) => {
    expect(call).toThrow(TypeError);
    expect(call).toThrow(message);
  });

  test.each(["2026-1-05", "20260105", "2026-01-05T00:00", " 2026-01-05", "2026-02-30", "-000000-01-01", "+010000-01-01", "-010000-01-01", "", "2026/01/05"])(
    "a malformed date throws RangeError: %j",
    (date) => {
      const call = () => support.isBusinessDay(date);
      expect(call).toThrow(RangeError);
      expect(call).toThrow(
        `${JSON.stringify(date)} is not a date such as "2026-01-05" in the supported range -009999-01-01 to 9999-12-31`,
      );
    },
  );

  test.each<[() => unknown, string]>([
    [() => support.addBusinessDays("2026-12-24", 1.5), "`n` must be a whole number within ±Number.MAX_SAFE_INTEGER, got 1.5"],
    [() => support.addBusinessDays("2026-12-24", Number.NaN), "got NaN"],
    [() => support.addBusinessDays("2026-12-24", 2 ** 53), "got 9007199254740992"],
    [() => support.addBusinessDays("2026-12-24", -Infinity), "got -Infinity"],
    [
      // @ts-expect-error unknown roll
      () => support.addBusinessDays("2026-12-24", 0, "modified_following"),
      '`roll` must be "following", "preceding", "modifiedFollowing" or "modifiedPreceding", got "modified_following"',
    ],
    [() => support.businessDateOf("2026-12-24T16:00:00Z", "3pm"), '`cutoff` must be a time such as "09:00", got "3pm"'],
    [() => support.businessDateOf("2026-12-24T16:00:00", "15:00"), "is not an ISO 8601 instant with a UTC offset"],
  ])("throws RangeError: %s", (call, message) => {
    expect(call).toThrow(RangeError);
    expect(call).toThrow(message);
  });

  test("a search without a business day names its bound and start", () => {
    expect(neverAfter2019.isBusinessDay("2021-01-01")).toBe(false);
    const call = () => neverAfter2019.addBusinessDays("2021-01-01", 1);
    expect(call).toThrow(NoWorkingTimeError);
    expect(call).toThrow(
      "no business day within 366 days, plus seven days per holiday date and per special date, of 2021-01-01",
    );
    const dateOf = () => neverAfter2019.businessDateOf("2021-01-01T12:00:00Z");
    expect(dateOf).toThrow(NoWorkingTimeError);
    expect(dateOf).toThrow("of 2021-01-01T12:00:00Z");
    expect(neverAfter2019.businessDays("2021-01-01", "2022-01-01")).toBe(0);
  });

  test("a result past the last date is an OutOfRangeError", () => {
    const call = () => support.addBusinessDays("9999-12-31", 1);
    expect(call).toThrow(OutOfRangeError);
    expect(call).toThrow("result is outside the supported dates -009999-01-01 to 9999-12-31");
  });
});

describe("batch methods", () => {
  // Every date from 2026-12-01 to 2027-01-31.
  const dates = Array.from({ length: 62 }, (_, i) => new Date(Date.UTC(2026, 11, 1 + i)).toISOString().slice(0, 10));
  const later = dates.map((_, i) => dates[(i * 7) % dates.length]);
  const steps = dates.map((_, i) => (i % 11) - 5);

  test("match the single-date methods", () => {
    expect(support.isBusinessDayMany(dates)).toEqual(dates.map((d) => support.isBusinessDay(d)));
    expect(support.businessDaysMany(dates, later)).toEqual(dates.map((d, i) => support.businessDays(d, later[i])));
    expect(support.addBusinessDaysMany(dates, steps)).toEqual(dates.map((d, i) => support.addBusinessDays(d, steps[i])));
    expect(support.addBusinessDaysMany(dates, 0, "modifiedPreceding")).toEqual(
      dates.map((d) => support.addBusinessDays(d, 0, "modifiedPreceding")),
    );
  });

  test("empty inputs give empty results", () => {
    expect(support.isBusinessDayMany([])).toEqual([]);
    expect(support.businessDaysMany([], [])).toEqual([]);
    expect(support.addBusinessDaysMany([], [])).toEqual([]);
  });

  test("inputs of different lengths throw RangeError", () => {
    expect(() => support.businessDaysMany(dates, later.slice(1))).toThrow(
      new RangeError(`batch inputs differ in length: ${dates.length} and ${dates.length - 1}`),
    );
    expect(() => support.addBusinessDaysMany(dates, [1])).toThrow(
      new RangeError(`batch inputs differ in length: ${dates.length} and 1`),
    );
  });

  test("errors name the failing item", () => {
    expect(() => support.isBusinessDayMany(["2026-12-24", "2026-12-32"])).toThrow(
      new RangeError(
        'item 1: "2026-12-32" is not a date such as "2026-01-05" in the supported range -009999-01-01 to 9999-12-31',
      ),
    );
    // @ts-expect-error a Date is an instant
    expect(() => support.businessDaysMany(["2026-12-24"], [new Date()])).toThrow(/^item 0: a Date is an instant/);
    expect(() => support.addBusinessDaysMany(["2026-12-24", "2026-12-24"], [1, 0.5])).toThrow(
      new RangeError("item 1: `n` must be a whole number within ±Number.MAX_SAFE_INTEGER, got 0.5"),
    );
    const call = () => support.addBusinessDaysMany(["2026-12-24", "9999-12-31"], 1);
    expect(call).toThrow(OutOfRangeError);
    expect(call).toThrow(/^item 1: result is outside the supported dates/);
  });
});
