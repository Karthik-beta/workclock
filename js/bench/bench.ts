// SPDX-FileCopyrightText: 2026 Karthik P
// SPDX-License-Identifier: MIT

// The three cases from `benchmarks/README.md` and the drop-in adapter cases.
// The standard-library baseline uses Temporal, which needs Node.js 26.
//
//   npm run build:node && node bench/bench.ts [results.json]

import { strictEqual } from "node:assert/strict";
import { writeFileSync } from "node:fs";
import dayjs from "dayjs";
import utc from "dayjs/plugin/utc.js";
import { Bench } from "tinybench";
import { Schedule } from "workclock";
import businessTime from "workclock/dayjs";
import moment from "workclock/moment-business-days";

import { office as schedule, pairs } from "./cases.ts";
import * as stdlib from "./stdlib.ts";

const office = schedule();
const PAIRS = 1_000_000;
const [starts, ends] = pairs(PAIRS);
const startDates = Array.from(starts, (t) => new Date(t));
const endDates = Array.from(ends, (t) => new Date(t));

const calls = new Bench({ retainSamples: true, time: 2000 });
const single = [new Date("2026-03-10T10:15:00Z"), new Date("2026-03-10T15:45:00Z")] as const;
const year = [new Date("2026-01-01T00:00:00Z"), new Date("2027-01-01T00:00:00Z")] as const;
calls.add("single", () => office.between(...single));
calls.add("single: stdlib", () => stdlib.between(...single));
calls.add("year", () => office.between(...year));
calls.add("year: stdlib", () => stdlib.between(...year));

dayjs.extend(utc);
dayjs.extend(businessTime);

// Each addition crosses a weekend on the adapters' default weekday calendar.
const dropIn = new Schedule({
  timeZone: "UTC",
  rules: [{ type: "workday", start: "09:00", end: "17:00" }],
});
const friday = new Date("2026-03-13T16:45:00Z");
const fridayDate = friday.toISOString().slice(0, 10);
const dayjsFriday = dayjs.utc(friday);
const momentFriday = moment.utc(friday);
const minutes = 60;
const directAddTime = () => dropIn.add(friday, minutes * 60_000);
const dayjsAddTime = () => dayjsFriday.addBusinessMinutes(minutes);
const directAddDay = () => dropIn.addBusinessDays(fridayDate, 1);
const dayjsAddDay = () => dayjsFriday.addBusinessDays(1);
const momentAddDay = () => momentFriday.businessAdd(1);

strictEqual(dayjsAddTime().valueOf(), directAddTime().getTime());
const expectedDay = `${directAddDay()}${friday.toISOString().slice(10)}`;
strictEqual(dayjsAddDay().toISOString(), expectedDay);
strictEqual(momentAddDay().toISOString(), expectedDay);

calls.add("drop-in add business time: direct", directAddTime);
calls.add("drop-in add business time: Day.js", dayjsAddTime);
calls.add("drop-in add business day: direct", directAddDay);
calls.add("drop-in add business day: Day.js", dayjsAddDay);
calls.add("drop-in add business day: Moment", momentAddDay);

const batches = new Bench({ retainSamples: true, iterations: 5, time: 0 });
batches.add("batch: between in a loop", () => {
  for (let i = 0; i < PAIRS; i++) {
    office.between(startDates[i], endDates[i]);
  }
});
batches.add("batch: betweenMany, Dates", () => office.betweenMany(startDates, endDates));
batches.add("batch: betweenMany, Float64Array", () => office.betweenMany(starts, ends));
batches.add("batch: stdlib", () => {
  for (let i = 0; i < PAIRS; i++) {
    stdlib.between(startDates[i], endDates[i]);
  }
});

const results = [];
for (const bench of [calls, batches]) {
  await bench.run();
  for (const task of bench.tasks) {
    const result = task.result;
    if (result.state === "errored") {
      throw result.error;
    }
    if (result.state !== "completed") {
      throw new Error(`${task.name}: ${result.state}`);
    }
    const latency = result.latency;
    results.push({
      name: task.name,
      median_ms: latency.p50,
      p95_ms: percentile(latency.samples!, 0.95),
      samples: latency.samplesCount,
    });
  }
}
console.table(results);
if (process.argv[2]) {
  writeFileSync(process.argv[2], `${JSON.stringify(results, null, 2)}\n`);
}

/** Linear interpolation between the closest ranks, as NumPy does by default. */
function percentile(sorted: readonly number[], q: number): number {
  const rank = (sorted.length - 1) * q;
  const low = Math.floor(rank);
  const high = Math.min(low + 1, sorted.length - 1);
  return sorted[low] + (sorted[high] - sorted[low]) * (rank - low);
}
