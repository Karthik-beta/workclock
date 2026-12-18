// SPDX-FileCopyrightText: 2026 Karthik P
// SPDX-License-Identifier: MIT

import { fileURLToPath } from "node:url";
import { defineConfig } from "vitest/config";

export default defineConfig({
  test: {
    projects: [
      {
        test: {
          name: "workclock",
          include: ["test/**/*.test.ts"],
          setupFiles:
            process.env.WORKCLOCK_DEEP_PROPERTIES === "1" ? ["./test/support/deep-properties.ts"] : [],
          // The oracle checks minute by minute; E4 alone walks ten years.
          testTimeout: 30_000,
        },
      },
      {
        // Upstream expects 2019-01-03T12:00Z to be Thursday in the host calendar.
        test: {
          name: "moment-business-days-1.2.0",
          include: ["test/moment-business-days.upstream.spec.ts"],
          env: { TZ: "UTC" },
        },
      },
      {
        // Run Alexsander Lira / RankMyApp's published MIT-licensed suite unchanged.
        resolve: {
          alias: [{
            find: /^\.\.\/src$/,
            replacement: fileURLToPath(new URL("./dayjs.js", import.meta.url)),
          }],
        },
        test: {
          name: "dayjs-business-time-1.0.4",
          dir: "node_modules/dayjs-business-time/test",
          include: ["*.spec.ts"],
          globals: true,
          env: { TZ: "UTC" },
        },
      },
    ],
  },
});
