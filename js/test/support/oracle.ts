// SPDX-FileCopyrightText: 2026 Karthik P
// SPDX-License-Identifier: MIT

// Brute-force reference implementation of DESIGN.md, the TypeScript twin of
// `tests/python/support/oracle.py`.
//
// It decides for every minute separately whether that minute is working time,
// and never builds or merges intervals. That makes it slow but easy to check
// against the spec by reading. Most operations assume whole minutes.
// `between` uses whole seconds or milliseconds for finer inputs, and `add` and
// `sub` use milliseconds for amounts that are not whole minutes. Change searches
// allow sub-minute queries on minute-aligned rules.
// Instants and durations are milliseconds, and time zones come from `Intl`.
// Dates are `YYYY-MM-DD` strings outside and days since 1970-01-01 inside.

import type { Roll } from "../../node.js";
import {
  allDates,
  type ErrorKind,
  type RuleSpec,
  type ScheduleSpec,
  type SpecialDaySpec,
} from "./fixture.js";

const MINUTE = 60_000;
const DAY = 86_400_000;
const WEEKDAYS = ["mon", "tue", "wed", "thu", "fri", "sat", "sun"];
// The supported range, -009999-01-02T01:59:59Z to 9999-12-30T22:00:00Z.
const FIRST = -377_705_023_201_000;
const LAST = 253_402_207_200_000;
const FIRST_DATE = Date.parse("-009999-01-01") / DAY;
const LAST_DATE = Date.parse("9999-12-31") / DAY;

type Block = [start: number, end: number];

export class OracleError extends Error {
  constructor(readonly kind: ErrorKind) {
    super(kind);
  }
}

export class Oracle {
  private readonly searchLimit: number;

  /** `dates` counts the holiday and special dates, a week of search each. */
  private constructor(
    /** The schedule's zone, in which dates are read from instants. */
    private readonly zone: Zone,
    private readonly workdays: Shifts[],
    private readonly specialDays: Shifts[],
    private readonly breaks: Shifts[],
    private readonly holidays: Blocks[],
    dates: number,
  ) {
    this.searchLimit = (366 + 7 * dates) * DAY;
  }

  static build(spec: ScheduleSpec): Oracle {
    const zones = new Map<string, Zone>();
    const zone = (name = spec.zone) => {
      let found = zones.get(name);
      if (found === undefined) {
        found = new Zone(name);
        zones.set(name, found);
      }
      return found;
    };
    zone();
    const workdays = (except?: ReadonlySet<number>) =>
      (spec.workdays ?? []).map((r) => new Hours(r, zone(r.zone), except));
    const breaks = (spec.breaks ?? []).map((r) => new Hours(r, zone(r.zone)));
    const holidays = (spec.holidays ?? []).map((h) => new Holidays(allDates(h), zone(h.zone)));
    const specialDays = (spec.specialdays ?? []).map((s) => new SpecialDay(s, zone(s.zone)));
    const specialDates = new Set(specialDays.flatMap((s) => [...s.dates]));

    // Like holidays, special days take no part in the check: their blocks do
    // not count, and the shifts they replace still do.
    const check = new Oracle(zone(), workdays(), [], breaks, [], 0);
    const windowStart = Date.UTC(2001, 0, 1);
    for (let m = windowStart; m < windowStart + 14 * DAY; m += MINUTE) {
      if (check.available(m) && !check.onBreak(m)) {
        return new Oracle(
          zone(),
          workdays(specialDates),
          specialDays,
          breaks,
          holidays,
          holidays.reduce((n, h) => n + h.size, 0) + specialDates.size,
        );
      }
    }
    throw new OracleError("no_working_time");
  }

  /** Whether `t` is working time. */
  isWorking(t: number): boolean {
    return this.available(t) && !this.onBreak(t) && !this.holidays.some((h) => h.contains(t));
  }

  between(a: number, b: number): number {
    if (b < a) {
      // Not `-x`, which would give -0 where the engine gives 0.
      return 0 - this.between(b, a);
    }
    const shifts = [...this.workdays, ...this.breaks, ...this.specialDays];
    const tick = a % 1000 || b % 1000
      ? 1
      : a % MINUTE || b % MINUTE || shifts.some((r) => r.start % MINUTE || r.end % MINUTE)
        ? 1000
        : MINUTE;
    let total = 0;
    for (let m = a; m < b; m += tick) {
      if (this.isWorking(m)) {
        total += tick;
      }
    }
    return total;
  }

  add(t: number, d: number): number {
    if (d < 0) {
      return this.sub(t, -d);
    }
    const tick = walkTick(d);
    let left = d;
    let idle = 0;
    let x = t;
    while (left > 0) {
      const next = step(x, tick);
      if (this.isWorking(x)) {
        left -= tick;
        idle = 0;
      } else if ((idle += tick) > this.searchLimit) {
        throw new OracleError("no_working_time");
      }
      x = next;
    }
    return x;
  }

  sub(t: number, d: number): number {
    if (d < 0) {
      return this.add(t, -d);
    }
    const tick = walkTick(d);
    let left = d;
    let idle = 0;
    let x = t;
    while (left > 0) {
      const previous = step(x, -tick);
      if (this.isWorking(previous)) {
        left -= tick;
        idle = 0;
      } else if ((idle += tick) > this.searchLimit) {
        throw new OracleError("no_working_time");
      }
      x = previous;
    }
    return x;
  }

  /** The maximal runs of working minutes inside `[a, b)`. */
  periods(a: number, b: number): Block[] {
    const periods: Block[] = [];
    for (let m = a; m < b; m += MINUTE) {
      if (this.isWorking(m)) {
        const last = periods.at(-1);
        if (last !== undefined && last[1] === m) {
          last[1] = m + MINUTE;
        } else {
          periods.push([m, m + MINUTE]);
        }
      }
    }
    return periods;
  }

  /** The first minute after `t` whose status differs from the one before. */
  nextChange(t: number): number | null {
    const first = (Math.floor(t / MINUTE) + 1) * MINUTE;
    let previous = this.isWorking(t);
    for (let x = first; x - t <= this.searchLimit && x <= LAST; x += MINUTE) {
      const working = this.isWorking(x);
      if (working !== previous) {
        return x;
      }
      previous = working;
    }
    return null;
  }

  /** The last minute up to `t` whose status differs from the one before. */
  previousChange(t: number): number | null {
    const first = Math.floor(t / MINUTE) * MINUTE;
    for (let x = first; t - x <= this.searchLimit && x - MINUTE >= FIRST; x -= MINUTE) {
      if (this.isWorking(x - MINUTE) !== this.isWorking(x)) {
        return x;
      }
    }
    return null;
  }

  nextPeriod(t: number): Block {
    let start = t;
    while (!this.isWorking(start)) {
      start = step(start, MINUTE);
      if (start - t > this.searchLimit) {
        throw new OracleError("no_working_time");
      }
    }
    let end = start;
    while (end - start < this.searchLimit && end + MINUTE <= LAST && this.isWorking(end)) {
      end += MINUTE;
    }
    return [start, end];
  }

  previousPeriod(t: number): Block {
    let end = t;
    while (!this.isWorking(step(end, -MINUTE))) {
      end -= MINUTE;
      if (t - end > this.searchLimit) {
        throw new OracleError("no_working_time");
      }
    }
    let start = end;
    while (
      end - start < this.searchLimit &&
      start - MINUTE >= FIRST &&
      this.isWorking(start - MINUTE)
    ) {
      start -= MINUTE;
    }
    return [start, end];
  }

  /** The runs of working minutes inside the shifts whose date is `date`. */
  hoursOn(date: string): Block[] {
    return this.hours(Date.parse(date) / DAY);
  }

  isBusinessDay(date: string): boolean {
    return this.hours(Date.parse(date) / DAY).length > 0;
  }

  /** Counts the business days in `[a, b)` one date at a time. */
  businessDays(a: string, b: string): number {
    const [first, last] = [Date.parse(a) / DAY, Date.parse(b) / DAY];
    let count = 0;
    for (let d = Math.min(first, last); d < Math.max(first, last); d++) {
      if (this.hours(d).length > 0) {
        count++;
      }
    }
    // Not `-count`, which would give -0 where the engine gives 0.
    return last < first ? 0 - count : count;
  }

  addBusinessDays(date: string, n: number, roll: Roll = "following"): string {
    const day = Date.parse(date) / DAY;
    return dateText(n === 0 ? this.roll(day, roll) : this.advance(day, n));
  }

  businessDateOf(t: number, cutoff?: string): string {
    const local = t + this.zone.offset(t);
    let day = Math.floor(local / DAY);
    if (cutoff !== undefined && local - day * DAY >= timeOfDay(cutoff)) {
      day++;
    }
    return dateText(this.roll(day, "following"));
  }

  private hours(day: number): Block[] {
    const shifts = [...this.workdays, ...this.specialDays]
      .map((s) => s.shiftOn(day))
      .filter((s) => s !== undefined);
    const periods: Block[] = [];
    const end = Math.max(...shifts.map(([, e]) => e));
    for (let m = Math.min(...shifts.map(([s]) => s)); m < end; m += MINUTE) {
      if (shifts.some(([s, e]) => s <= m && m < e) && !this.onBreak(m) && !this.holidays.some((h) => h.contains(m))) {
        const last = periods.at(-1);
        if (last !== undefined && last[1] === m) {
          last[1] = m + MINUTE;
        } else {
          periods.push([m, m + MINUTE]);
        }
      }
    }
    return periods;
  }

  /**
   * Steps one date at a time, giving up after more consecutive dates without
   * a business day than the search bound has days.
   */
  private advance(day: number, n: number): number {
    let left = Math.abs(n);
    let idle = 0;
    let d = day;
    while (left > 0) {
      d += Math.sign(n);
      if (d < FIRST_DATE || d > LAST_DATE) {
        throw new OracleError("out_of_range");
      }
      if (this.hours(d).length > 0) {
        left--;
        idle = 0;
      } else if (++idle > this.searchLimit / DAY) {
        throw new OracleError("no_working_time");
      }
    }
    return d;
  }

  private roll(day: number, roll: Roll): number {
    const business = this.hours(day).length > 0;
    const following = () => (business ? day : this.advance(day, 1));
    const preceding = () => (business ? day : this.advance(day, -1));
    const month = (d: number) => new Date(d * DAY).toISOString().slice(0, -17);
    const inMonth = (f: () => number) => {
      try {
        const d = f();
        return month(d) === month(day) ? d : undefined;
      } catch (error) {
        if (error instanceof OracleError) {
          return undefined;
        }
        throw error;
      }
    };
    switch (roll) {
      case "following":
        return following();
      case "preceding":
        return preceding();
      case "modifiedFollowing":
        return inMonth(following) ?? preceding();
      case "modifiedPreceding":
        return inMonth(preceding) ?? following();
    }
  }

  private available(t: number): boolean {
    return this.workdays.some((r) => r.contains(t)) || this.specialDays.some((s) => s.contains(t));
  }

  private onBreak(t: number): boolean {
    return this.breaks.some((r) => r.contains(t));
  }
}

class Zone {
  private readonly format: Intl.DateTimeFormat;

  constructor(name: string) {
    try {
      this.format = new Intl.DateTimeFormat("en-US", { timeZone: name, timeZoneName: "longOffset" });
    } catch {
      throw new OracleError("unknown_zone");
    }
  }

  /** The UTC offset at `t`. */
  offset(t: number): number {
    const name = this.format.formatToParts(t).find((p) => p.type === "timeZoneName")?.value ?? "";
    const match = /^GMT(?:([+-])(\d\d):(\d\d)(?::(\d\d))?)?$/.exec(name);
    if (match === null) {
      throw new Error(`unexpected offset ${name}`);
    }
    const [, sign, h = 0, m = 0, s = 0] = match;
    const ms = ((Number(h) * 60 + Number(m)) * 60 + Number(s)) * 1000;
    return sign === "-" ? -ms : ms;
  }

  /**
   * The instant of a wall-clock time, given as milliseconds from 1970-01-01
   * 00:00 local time, with the "compatible" policy from DESIGN.md: a time in a
   * gap takes the offset from before the gap, which moves it forward by the
   * gap's length, and a repeated time is its first occurrence.
   */
  resolve(local: number): number {
    const before = local - this.offset(local - DAY);
    const after = local - this.offset(local + DAY);
    const valid = [before, after].filter((t) => t + this.offset(t) === local);
    return valid.length > 0 ? Math.min(...valid) : before;
  }
}

/**
 * Blocks of one rule, looked up by the UTC date of an instant. Local dates are
 * within a day of it, so each lookup resolves the rule on the dates around
 * that UTC date, and caches them because the oracle asks about every minute.
 */
abstract class Blocks {
  private readonly near = new Map<number, Block[]>();

  constructor(protected readonly zone: Zone) {}

  contains(t: number): boolean {
    const day = Math.floor(t / DAY);
    let blocks = this.near.get(day);
    if (blocks === undefined) {
      blocks = this.blocksNear(day);
      this.near.set(day, blocks);
    }
    return blocks.some(([start, end]) => start <= t && t < end);
  }

  /** Every block that can contain an instant on UTC date `day`. */
  protected abstract blocksNear(day: number): Block[];
}

/** Shifts from `start` to `end` on the local dates for which `startsOn` holds. */
abstract class Shifts extends Blocks {
  readonly start: number;
  readonly end: number;

  constructor(start: string, end: string, zone: Zone) {
    super(zone);
    this.start = timeOfDay(start);
    this.end = timeOfDay(end);
  }

  protected abstract startsOn(day: number): boolean;

  /** The shift that starts on local date `day`, if there is one. */
  shiftOn(day: number): Block | undefined {
    if (!this.startsOn(day)) {
      return undefined;
    }
    const overnight = this.end <= this.start ? DAY : 0;
    return [this.zone.resolve(day * DAY + this.start), this.zone.resolve(day * DAY + overnight + this.end)];
  }

  /**
   * A shift belongs to the local date it starts on, so an instant can only fall
   * in the shift of its own local date or of the day before.
   */
  protected blocksNear(day: number): Block[] {
    const blocks: Block[] = [];
    for (let d = day - 2; d <= day + 1; d++) {
      const shift = this.shiftOn(d);
      if (shift !== undefined) {
        blocks.push(shift);
      }
    }
    return blocks;
  }
}

/** A workday or a break, without its shifts that start on a date in `except`. */
class Hours extends Shifts {
  private readonly days: Set<number>;

  constructor(
    spec: RuleSpec,
    zone: Zone,
    private readonly except: ReadonlySet<number> = new Set(),
  ) {
    super(spec.start, spec.end, zone);
    this.days = new Set(spec.days.map((d) => WEEKDAYS.indexOf(d)));
  }

  protected startsOn(day: number): boolean {
    return this.days.has(weekday(day)) && !this.except.has(day);
  }
}

class SpecialDay extends Shifts {
  readonly dates: Set<number>;

  constructor(spec: SpecialDaySpec, zone: Zone) {
    super(spec.start, spec.end, zone);
    this.dates = new Set(spec.dates.map((d) => Date.parse(d) / DAY));
  }

  protected startsOn(day: number): boolean {
    return this.dates.has(day);
  }
}

class Holidays extends Blocks {
  private readonly dates: Set<number>;

  constructor(dates: string[], zone: Zone) {
    super(zone);
    this.dates = new Set(dates.map((d) => Date.parse(d) / DAY));
  }

  get size(): number {
    return this.dates.size;
  }

  /**
   * A holiday is `[00:00 on its date, 00:00 on the next date)`. Around DST
   * transitions that block can reach into a neighbouring local date, so the
   * dates either side are checked too.
   */
  protected blocksNear(day: number): Block[] {
    const blocks: Block[] = [];
    for (let d = day - 2; d <= day + 2; d++) {
      if (this.dates.has(d)) {
        blocks.push([this.zone.resolve(d * DAY), this.zone.resolve((d + 1) * DAY)]);
      }
    }
    return blocks;
  }
}

/** Day `day` as `YYYY-MM-DD`, or `-YYYYYY-MM-DD` before year 0. */
function dateText(day: number): string {
  return new Date(day * DAY).toISOString().slice(0, -14);
}

function timeOfDay(text: string): number {
  const [h, m, s = 0] = text.split(":").map(Number);
  return (h * 60 + m) * MINUTE + s * 1000;
}

/** Monday is 0; 1970-01-01, day 0, was a Thursday. */
function weekday(day: number): number {
  return (((day + 3) % 7) + 7) % 7;
}

/** How finely `add` and `sub` walk to work off `d` exactly. */
function walkTick(d: number): number {
  return d % MINUTE === 0 ? MINUTE : 1;
}

function step(x: number, by: number): number {
  const y = x + by;
  if (y < FIRST || y > LAST) {
    throw new OracleError("out_of_range");
  }
  return y;
}
