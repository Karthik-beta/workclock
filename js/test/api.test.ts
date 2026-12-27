// SPDX-FileCopyrightText: 2026 Karthik P
// SPDX-License-Identifier: MIT

// The public API as it was last reviewed. After an intended change, update the
// snapshot with `npm test -- -u` and commit it.

import { readFileSync } from "node:fs";
import { expect, test } from "vitest";

import * as node from "../node.js";
import * as web from "../web.js";

const HEADER = `// SPDX-FileCopyrightText: 2026 Karthik P
// SPDX-License-Identifier: MIT

`;

function declarations(build: string): string {
  const text = readFileSync(new URL(`../pkg/${build}/workclock.d.ts`, import.meta.url), "utf8");
  const code = text.replace(/\r\n/g, "\n").replace(/\/\*[\s\S]*?\*\//g, "");
  return HEADER + code.replace(/^\s*\n/gm, "");
}

// The other declaration files are written by hand, so a diff shows their changes.
test("the generated types match the snapshot", async () => {
  await expect(declarations("node")).toMatchFileSnapshot("./api/workclock.d.ts");
});

test("the bundler build has the same types", () => {
  expect(declarations("bundler")).toBe(declarations("node"));
});

test("the web types name every generated type", () => {
  const web = readFileSync(new URL("../web.d.ts", import.meta.url), "utf8");
  const lists = [...web.matchAll(/export (?:type )?\{([^}]*)\} from/g)].flatMap((list) => list[1].match(/\w+/g) ?? []);
  const generated = declarations("node").matchAll(/^export (?:class|function|interface|type) (\w+)/gm);
  expect(lists.sort()).toEqual([...new Set([...generated].map((match) => match[1]))].sort());
});

test("the entry points export these names and no others", () => {
  const names = [
    "CombinedSchedule",
    "HolidayRules",
    "NoWorkingTimeError",
    "OutOfRangeError",
    "PeriodIterator",
    "Schedule",
    "UnknownZoneError",
    "WorkclockError",
    "version",
  ];
  const exported = (entry: object) => Object.keys(entry).filter((name) => name !== "module.exports").sort();
  expect(exported(node)).toEqual(names);
  expect(exported(web)).toEqual([...names, "default", "initSync"].sort());
});
