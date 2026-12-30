// SPDX-FileCopyrightText: 2026 Karthik P
// SPDX-License-Identifier: MIT

// How long does a night shift last, including the nights the clocks change?
//
//   npm run build:node && node examples/overnight.mjs

import { Schedule } from "workclock";

const HOUR = 3_600_000;

// A shift from 22:00 to 06:00 the next morning, every night of the week.
const nights = new Schedule({
  timeZone: "Europe/London",
  rules: [
    {
      type: "workday",
      start: "22:00",
      end: "06:00",
      days: ["mon", "tue", "wed", "thu", "fri", "sat", "sun"],
    },
  ],
});

// An ordinary night, the night the clocks go forward and the night they go back.
const shifts = [
  ["2026-03-21T22:00:00Z", "2026-03-22T06:00:00Z"],
  ["2026-03-28T22:00:00Z", "2026-03-29T05:00:00Z"],
  ["2026-10-24T21:00:00Z", "2026-10-25T06:00:00Z"],
];
for (const [start, end] of shifts) {
  console.log(`${start} -> ${end}: ${nights.between(start, end) / HOUR} h`);
}
