// SPDX-FileCopyrightText: 2026 Karthik P
// SPDX-License-Identifier: MIT

import moment from "moment";

declare module "moment" {
  interface Moment {
    isBusinessDay(): boolean;
    businessAdd(amount: number, period?: "day" | "days" | "d"): Moment;
    businessSubtract(amount: number, period?: "day" | "days" | "d"): Moment;
    businessDiff(other: Moment, relative?: boolean): number;
    nextBusinessDay(): Moment;
    prevBusinessDay(): Moment;
    monthBusinessDays(partialEndDate?: Moment): Moment[];
    monthBusinessWeeks(fromToday?: boolean): Moment[][];
  }

  interface LocaleSpecification {
    workingWeekdays?: number[] | null;
    holidays?: string[] | null;
    holidayFormat?: string | null;
    forcedBusinessDays?: string[] | null;
  }
}

export default moment;
export { moment as "module.exports" };
