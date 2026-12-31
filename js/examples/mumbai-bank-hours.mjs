// SPDX-FileCopyrightText: 2026 Vijay Misal
// SPDX-License-Identifier: MIT

// When is a request due after two Mumbai bank hours?
// From js/ after npm ci and npm run build:node:
//   node examples/mumbai-bank-hours.mjs

import assert from "node:assert/strict";
import { Schedule } from "workclock";

const HOUR = 3_600_000;
const timeZone = "Asia/Kolkata";

// January 2026 Mumbai closures. Sundays are already outside the workweek.
const closures = [
  "2026-01-10", // Second Saturday
  "2026-01-15", // Mid-January bank holiday
  "2026-01-24", // Fourth Saturday
  "2026-01-26", // Republic Day
];
const localDeadline = new Intl.DateTimeFormat("en-GB", {
  timeZone,
  day: "2-digit",
  month: "short",
  year: "numeric",
  hour: "2-digit",
  minute: "2-digit",
  hourCycle: "h23",
});
const bank = new Schedule({
  timeZone,
  rules: [
    // Assume 10:00–16:00 branch hours. Keep Saturdays open unless listed.
    {
      type: "workday",
      days: ["mon", "tue", "wed", "thu", "fri", "sat"],
      start: "10:00",
      end: "16:00",
    },
    { type: "holidays", dates: closures },
  ],
});

// Half an hour fits on Friday. The remaining 90 minutes end at 11:30 IST.
for (const [friday, expected] of [
  ["2026-01-02", "2026-01-03"], // First Saturday is open.
  ["2026-01-09", "2026-01-12"], // Skip the second Saturday and Sunday.
  ["2026-01-23", "2026-01-27"], // Skip the fourth Saturday, Sunday and Republic Day.
]) {
  const opened = friday + "T15:30:00+05:30";
  const due = bank.add(opened, 2 * HOUR);
  assert.equal(due.getTime(), Date.parse(expected + "T11:30:00+05:30"));
  console.log(`${friday} 15:30 -> ${localDeadline.format(due)} IST`);
}
