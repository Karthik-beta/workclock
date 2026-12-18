// SPDX-FileCopyrightText: 2026 Karthik P
// SPDX-License-Identifier: MIT

import type { PluginFunc } from "dayjs";

declare const businessTime: PluginFunc;
export default businessTime;

declare module "dayjs" {
  type BusinessUnitType = "minute" | "minutes" | "hour" | "hours" | "day" | "days";

  interface BusinessHours {
    start: string;
    end: string;
  }

  interface BusinessHoursMap {
    sunday: BusinessHours[] | null;
    monday: BusinessHours[] | null;
    tuesday: BusinessHours[] | null;
    wednesday: BusinessHours[] | null;
    thursday: BusinessHours[] | null;
    friday: BusinessHours[] | null;
    saturday: BusinessHours[] | null;
  }

  interface BusinessTimeSegment {
    start: Dayjs;
    end: Dayjs;
  }

  interface ILocale {
    holidays: string[];
    businessHours: BusinessHoursMap;
  }

  function getHolidays(): string[];
  function setHolidays(holidays: string[]): void;
  function getBusinessTime(): BusinessHoursMap;
  function setBusinessTime(businessHours: BusinessHoursMap): void;

  interface Dayjs {
    isHoliday(): boolean;
    isBusinessDay(): boolean;
    nextBusinessDay(): Dayjs;
    lastBusinessDay(): Dayjs;
    addBusinessDays(amount: number): Dayjs;
    subtractBusinessDays(amount: number): Dayjs;
    isBusinessTime(): boolean;
    nextBusinessTime(): Dayjs;
    lastBusinessTime(): Dayjs;
    addBusinessMinutes(amount: number): Dayjs;
    subtractBusinessMinutes(amount: number): Dayjs;
    addBusinessHours(amount: number): Dayjs;
    subtractBusinessHours(amount: number): Dayjs;
    addBusinessTime(amount: number, unit: BusinessUnitType): Dayjs;
    subtractBusinessTime(amount: number, unit: BusinessUnitType): Dayjs;
    businessDaysDiff(comparator: Dayjs): number;
    businessMinutesDiff(comparator: Dayjs): number;
    businessHoursDiff(comparator: Dayjs): number;
    businessTimeDiff(comparator: Dayjs, unit: BusinessUnitType): number;
  }
}
