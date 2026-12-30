// SPDX-FileCopyrightText: 2026 Vijay Misal
// SPDX-License-Identifier: MIT

// When is a request due after two Mumbai bank hours?
// From js/ after npm ci and npm run build:node:
//   npm install --no-save india-bank-holidays@1.1.3
//   node examples/mumbai-bank-hours.mjs

import assert from "node:assert/strict";
import { listBankHolidays } from "india-bank-holidays";
import { Schedule } from "workclock";

const HOUR = 3_600_000;
const timeZone = "Asia/Kolkata";

// Load every year the calculation spans. These requests all finish in January.
const closures = listBankHolidays(2026, "Mumbai", { includeWeekends: true });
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
    { type: "holidays", dates: closures.map(({ date }) => date) },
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
  console.log(`${friday} 15:30 -> ${due.toLocaleString("en-IN", { timeZone })} IST`);
}
