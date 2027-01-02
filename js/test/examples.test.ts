// SPDX-FileCopyrightText: 2026 Karthik P
// SPDX-License-Identifier: MIT

import { execFileSync } from "node:child_process";
import { fileURLToPath } from "node:url";
import { expect, test } from "vitest";

test("the SLA example prints what it claims", () => {
  const script = fileURLToPath(new URL("../examples/sla.mjs", import.meta.url));
  const output = execFileSync(process.execPath, [script], { encoding: "utf8" });
  expect(output.trim().split(/\r?\n/)).toEqual([
    "opened 2026-12-24T16:30:00Z, due 2026-12-30T09:30:00.000Z",
    "used by 2026-12-29T11:00:00Z: 2.5 h",
    "working until 2026-12-29T12:00:00.000Z",
    "2026-12-24T16:30:00Z -> 2026-12-30T09:30:00.000Z",
    "2026-12-24T17:30:00Z -> 2026-12-30T10:00:00.000Z",
    "2026-12-29T11:00:00Z -> 2026-12-30T12:00:00.000Z",
  ]);
});

test("the overnight example prints what it claims", () => {
  const script = fileURLToPath(
    new URL("../examples/overnight.mjs", import.meta.url),
  );
  const output = execFileSync(process.execPath, [script], { encoding: "utf8" });
  expect(output.trim().split(/\r?\n/)).toEqual([
    "2026-03-21T22:00:00Z -> 2026-03-22T06:00:00Z: 8 h",
    "2026-03-28T22:00:00Z -> 2026-03-29T05:00:00Z: 7 h",
    "2026-10-24T21:00:00Z -> 2026-10-25T06:00:00Z: 9 h",
  ]);
});

test("the Mumbai bank-hours example prints what it claims", () => {
  const script = fileURLToPath(
    new URL("../examples/mumbai-bank-hours.mjs", import.meta.url),
  );
  const output = execFileSync(process.execPath, [script], { encoding: "utf8" });
  expect(output.trim().split(/\r?\n/)).toEqual([
    "2026-01-02 15:30 -> 03 Jan 2026, 11:30 IST",
    "2026-01-09 15:30 -> 12 Jan 2026, 11:30 IST",
    "2026-01-23 15:30 -> 27 Jan 2026, 11:30 IST",
  ]);
});
