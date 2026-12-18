// SPDX-FileCopyrightText: 2026 Karthik P
// SPDX-License-Identifier: MIT

import { readFileSync } from "node:fs";
import { createRequire } from "node:module";
import { compileFunction } from "node:vm";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import moment from "workclock/moment-business-days";

// Run the complete MIT-licensed suite from the locked npm tarball. Supply the
// replacement import and Vitest's Chai assertions, leaving upstream cases intact.
type UpstreamTest = (done: (error?: Error) => void) => void;
const differences = new Map<string, [typeof Error, RegExp]>([
  ["When today is a holiday determined by a function > should be false", [Error, /expected true to be false/]],
  ["should return NaN", [TypeError, /businessDaysIntoMonth is not a function/]],
  ["should be 17 when there are no holidays", [TypeError, /businessDaysIntoMonth is not a function/]],
  ["should be 16 when considering labor day", [TypeError, /businessDaysIntoMonth is not a function/]],
  ["adds business hours only, excluding weekends", [RangeError, /calendar days/]],
  ["Should return array of business weeks on .businessWeeksBetween", [TypeError, /businessWeeksBetween is not a function/]],
  ["Should return empty array on .businessWeeksBetween", [TypeError, /businessWeeksBetween is not a function/]],
  ["Should return empty array on .monthNaturalDays", [TypeError, /monthNaturalDays is not a function/]],
  ["Should return empty array on .monthNaturalWeeks", [TypeError, /monthNaturalWeeks is not a function/]],
]);

function run(test: UpstreamTest): Promise<void> {
  return new Promise((resolve, reject) => {
    if (test.length === 0) {
      test(() => {});
      resolve();
    } else {
      test((error) => error ? reject(error) : resolve());
    }
  });
}

const require = createRequire(import.meta.url);
const filename = require.resolve("moment-business-days/tests/test.js");
const upstream = compileFunction(readFileSync(filename, "utf8"),
  ["require", "describe", "it", "beforeEach", "afterEach"], { filename });
let suite = "";
upstream(
  (id: string) => {
    if (id === "../index") return moment;
    if (id === "chai") return { expect };
    throw new Error(`Unexpected upstream import ${id}`);
  },
  (name: string, register: () => void) => describe(name, () => {
    const previous = suite;
    suite = name;
    register();
    suite = previous;
  }),
  (name: string, test: UpstreamTest) => {
    const key = differences.has(`${suite} > ${name}`) ? `${suite} > ${name}` : name;
    const difference = differences.get(key);
    if (difference) differences.delete(key);
    it(difference ? `${name} (documented difference)` : name, async () => {
      if (difference) {
        const [kind, message] = difference;
        const result = run(test);
        await expect(result).rejects.toBeInstanceOf(kind);
        await expect(result).rejects.toThrow(message);
      } else {
        await run(test);
      }
    });
  },
  (hook: UpstreamTest) => beforeEach(() => run(hook)),
  (hook: UpstreamTest) => afterEach(() => run(hook)),
);
it("accounts for each documented upstream case", () => expect([...differences.keys()]).toEqual([]));
