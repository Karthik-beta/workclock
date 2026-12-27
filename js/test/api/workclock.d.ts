// SPDX-FileCopyrightText: 2026 Karthik P
// SPDX-License-Identifier: MIT

export interface PeriodIterator {
    [Symbol.iterator](): PeriodIterator;
}
export type Weekday = "mon" | "tue" | "wed" | "thu" | "fri" | "sat" | "sun";
export interface HoursRule {
    type: "workday" | "break";
    start: string;
    end: string;
    days?: readonly Weekday[];
    timeZone?: string;
}
export interface HolidaysRule {
    type: "holidays";
    dates: readonly string[];
    timeZone?: string;
}
export interface SpecialDayRule {
    type: "specialday";
    start: string;
    end: string;
    dates: readonly string[];
    timeZone?: string;
}
export type RecurringHoliday = { firstYear?: number; lastYear?: number } & (
| { type: "fixed"; month: number; day: number }
| { type: "nthWeekday"; month: number; n: number; weekday: Weekday }
| { type: "lastWeekday"; month: number; weekday: Weekday }
| { type: "weekdayBefore" | "weekdayAfter"; month: number; day: number; weekday: Weekday }
| { type: "easter" | "orthodoxEaster"; offset: number }
);
export type Observed = "none" | "nearest" | "next" | "previous";
export interface HolidayRulesOptions {
    holidays: readonly RecurringHoliday[];
    observed?: Observed;
    weekend?: readonly Weekday[];
}
export type Rule = HoursRule | HolidaysRule | SpecialDayRule;
export interface ScheduleOptions {
    timeZone?: string;
    rules: readonly Rule[];
}
export interface TemporalInstantLike {
    readonly [Symbol.toStringTag]: "Temporal.Instant" | "Temporal.ZonedDateTime";
    readonly epochNanoseconds: bigint;
}
export interface TemporalDurationLike {
    readonly [Symbol.toStringTag]: "Temporal.Duration";
    readonly years: number;
    readonly months: number;
    readonly weeks: number;
    readonly days: number;
    readonly hours: number;
    readonly minutes: number;
    readonly seconds: number;
    readonly milliseconds: number;
    readonly microseconds: number;
    readonly nanoseconds: number;
}
export type Instant = Date | string | TemporalInstantLike;
export type Duration = number | TemporalDurationLike;
export interface TemporalPlainDateLike {
    readonly [Symbol.toStringTag]: "Temporal.PlainDate";
}
export type PlainDate = string | TemporalPlainDateLike;
export type Roll = "following" | "preceding" | "modifiedFollowing" | "modifiedPreceding";
export interface Period {
    start: Date;
    end: Date;
}
export type Status = { isOpen: true; closesAt: Date | null } | { isOpen: false; opensAt: Date | null };
export interface TimeBatchMethods {
    betweenMany(a: Float64Array, b: Float64Array): Float64Array;
    betweenMany(a: readonly Instant[], b: readonly Instant[]): number[];
    betweenMany(a: Float64Array | readonly Instant[], b: Float64Array | readonly Instant[]): Float64Array | number[];
    addMany(t: Float64Array, ms: Duration | readonly Duration[] | Float64Array): Float64Array;
    addMany(t: readonly Instant[], ms: Duration | readonly Duration[] | Float64Array): Date[];
    addMany(t: Float64Array | readonly Instant[], ms: Duration | readonly Duration[] | Float64Array): Float64Array | Date[];
    subMany(t: Float64Array, ms: Duration | readonly Duration[] | Float64Array): Float64Array;
    subMany(t: readonly Instant[], ms: Duration | readonly Duration[] | Float64Array): Date[];
    subMany(t: Float64Array | readonly Instant[], ms: Duration | readonly Duration[] | Float64Array): Float64Array | Date[];
    statusMany(t: Float64Array | readonly Instant[]): Status[];
    nextChangeMany(t: Float64Array): Float64Array;
    nextChangeMany(t: readonly Instant[]): (Date | null)[];
    nextChangeMany(t: Float64Array | readonly Instant[]): Float64Array | (Date | null)[];
    previousChangeMany(t: Float64Array): Float64Array;
    previousChangeMany(t: readonly Instant[]): (Date | null)[];
    previousChangeMany(t: Float64Array | readonly Instant[]): Float64Array | (Date | null)[];
}
export interface CombinedSchedule extends TimeBatchMethods {}
export interface Schedule extends TimeBatchMethods {
    isBusinessDayMany(dates: readonly PlainDate[]): boolean[];
    businessDaysMany(a: readonly PlainDate[], b: readonly PlainDate[]): number[];
    addBusinessDaysMany(dates: readonly PlainDate[], n: number | readonly number[], roll?: Roll): string[];
}
export class CombinedSchedule {
    private constructor();
    free(): void;
    [Symbol.dispose](): void;
    add(t: Instant, ms: Duration): Date;
    between(a: Instant, b: Instant): number;
    intersect(other: Schedule | CombinedSchedule): CombinedSchedule;
    isWorking(t: Instant): boolean;
    iterPeriods(a: Instant, b: Instant): PeriodIterator;
    minus(other: Schedule | CombinedSchedule): CombinedSchedule;
    nextChange(t: Instant): Date | null;
    nextPeriod(t: Instant): Period;
    periods(a: Instant, b: Instant): Period[];
    previousChange(t: Instant): Date | null;
    previousPeriod(t: Instant): Period;
    status(t: Instant): Status;
    sub(t: Instant, ms: Duration): Date;
    union(other: Schedule | CombinedSchedule): CombinedSchedule;
}
export class HolidayRules {
    free(): void;
    [Symbol.dispose](): void;
    expand(years: number | readonly number[]): HolidaysRule;
    constructor(options: HolidayRulesOptions);
}
export class PeriodIterator {
    private constructor();
    free(): void;
    [Symbol.dispose](): void;
    next(): IteratorResult<Period, undefined>;
}
export class Schedule {
    free(): void;
    [Symbol.dispose](): void;
    addBusinessDays(date: PlainDate, n: number, roll?: Roll): string;
    add(t: Instant, ms: Duration): Date;
    between(a: Instant, b: Instant): number;
    businessDateOf(t: Instant, cutoff?: string): string;
    businessDays(a: PlainDate, b: PlainDate): number;
    hoursOn(date: PlainDate): Period[];
    intersect(other: Schedule | CombinedSchedule): CombinedSchedule;
    isBusinessDay(date: PlainDate): boolean;
    isWorking(t: Instant): boolean;
    iterPeriods(a: Instant, b: Instant): PeriodIterator;
    minus(other: Schedule | CombinedSchedule): CombinedSchedule;
    constructor(options: ScheduleOptions);
    nextChange(t: Instant): Date | null;
    nextPeriod(t: Instant): Period;
    periods(a: Instant, b: Instant): Period[];
    previousChange(t: Instant): Date | null;
    previousPeriod(t: Instant): Period;
    status(t: Instant): Status;
    sub(t: Instant, ms: Duration): Date;
    union(other: Schedule | CombinedSchedule): CombinedSchedule;
}
export function version(): string;
