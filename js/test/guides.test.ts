// SPDX-FileCopyrightText: 2026 Karthik P
// SPDX-License-Identifier: MIT

import { execFileSync } from "node:child_process";
import { readdirSync, readFileSync } from "node:fs";
import { expect, test } from "vitest";

// Runs the ```js blocks of the migration guides against the package. A comment
// after a statement, on its line or the next, is its result: a string, a
// number, a boolean, `Date <ISO string>` or `<number> ms`, then optionally a
// comma and prose. Python blocks are run by tests/python/test_guides.py.
const GUIDES = new URL("../../website/content/docs/guides/", import.meta.url);

// Blocks that are not run, as `<guide> <fence title>`, with the reason.
const NOT_RUN: Record<string, string> = {
  "date-fns Before: date-fns": "date-fns code, and date-fns is not a dependency",
  "moment-business-days Before: moment-business-days":
    "moment-business-days code; its result is prose, not a value",
};

const blocks = readdirSync(GUIDES)
  .filter((file) => file.startsWith("migrating-from-"))
  .flatMap((file) => {
    const text = readFileSync(new URL(file, GUIDES), "utf8").replace(/\r\n/g, "\n");
    const guide = file.slice("migrating-from-".length, -".mdx".length);
    return [...text.matchAll(/^```js(?: title="(.*)")?\n([\s\S]*?)^```$/gm)].map(
      ([, title, code], number) => ({ name: `${guide} ${title ?? number}`, code }),
    );
  });

test("every block that is not run still exists", () => {
  expect(blocks.map((block) => block.name)).toEqual(expect.arrayContaining(Object.keys(NOT_RUN)));
});

test.each(blocks.filter((block) => !(block.name in NOT_RUN)))("$name", ({ code }) => {
  const script = `${code.replace(/;\n\/\/ /g, "; // ").split("\n").map(check).join("\n")}
function check(value, expected) {
  const actual =
    value instanceof Date ? "Date " + value.toISOString()
    : /ms$/.test(expected) ? value + " ms"
    : JSON.stringify(value);
  if (actual !== expected.replace(/(\\d)_(?=\\d)/g, "$1")) throw new Error("expected " + expected + ", got " + actual);
}`;
  execFileSync(process.execPath, ["--input-type=module", "--eval", script], {
    cwd: new URL("..", import.meta.url),
    encoding: "utf8",
  });
});

function check(line: string): string {
  if (!line.includes("//")) return line;
  const match = /^(.*);\s*\/\/ ("[^"]*"|true|false|Date \S+|-?[\d_]+(?: ms)?)(?:, .*)?$/.exec(line);
  // A comment this cannot read would leave a stated result unchecked.
  expect(match, `unchecked comment: ${line}`).not.toBeNull();
  return `check(${match![1]}, ${JSON.stringify(match![2])});`;
}
