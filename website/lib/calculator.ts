// SPDX-FileCopyrightText: 2026 Karthik P
// SPDX-License-Identifier: MIT

import type { Schedule } from 'workclock/web';
import {
  type ScheduleInputs,
  addDays,
  errorMessage,
  instant,
  local,
  hhmm,
  longDate,
  readmeInputs,
  rules,
  scheduleProblem,
  weekdays,
} from './week-strip';

/** Everything a calculator link carries. Dates and times are wall-clock in `timeZone`. */
export interface CalculatorState extends ScheduleInputs {
  mode: 'due' | 'between';
  startDate: string;
  startTime: string;
  /** Used by `due`. */
  hours: number;
  /** Used by `between`. */
  endDate: string;
  endTime: string;
}

export const defaultState: CalculatorState = {
  mode: 'due',
  startDate: readmeInputs.openedDate,
  startTime: readmeInputs.openedTime,
  hours: readmeInputs.slaHours,
  endDate: '2026-12-30',
  endTime: '09:30',
  workStart: readmeInputs.workStart,
  workEnd: readmeInputs.workEnd,
  days: readmeInputs.days,
  breakTime: readmeInputs.breakTime,
  holidays: readmeInputs.holidays,
  timeZone: readmeInputs.timeZone,
};

export const maxHours = 10_000;
export const maxHolidays = 200;
const maxFragment = 4000;

function isDate(date: string): boolean {
  // The year range keeps Date.UTC from reading years below 100 as 19xx.
  return /^(19|2\d)\d\d-\d\d-\d\d$/.test(date) && !Number.isNaN(Date.parse(date)) && addDays(date, 0) === date;
}

const isTime = (time: string) => /^([01]\d|2[0-3]):[0-5]\d$/.test(time);
// `calculate` rounds to whole minutes.
const isHours = (hours: number) => Math.round(hours * 60) > 0 && hours <= maxHours;

function isZone(timeZone: string): boolean {
  try {
    new Intl.DateTimeFormat('en-GB', { timeZone });
    return timeZone !== '';
  } catch {
    return false;
  }
}

/** The URL fragment for a state, without the `#`. */
export function encodeState(s: CalculatorState): string {
  const p = new URLSearchParams({
    v: '1',
    mode: s.mode,
    start: `${s.startDate}T${s.startTime}`,
    ...(s.mode === 'due' ? { hours: String(s.hours) } : { end: `${s.endDate}T${s.endTime}` }),
    work: `${s.workStart}-${s.workEnd}`,
    days: s.days.join(','),
    ...(s.breakTime ? { break: `${s.breakTime.start}-${s.breakTime.end}` } : {}),
    ...(s.holidays.length > 0 ? { off: s.holidays.join(',') } : {}),
    tz: s.timeZone,
  });
  return p.toString();
}

/** Whether a fragment claims to be calculator state, unlike an anchor such as `#main-content`. */
export const isStateFragment = (hash: string) => /^#?v=/.test(hash);

/** The state a fragment carries, or null if any part of it is not valid. */
export function decodeState(hash: string): CalculatorState | null {
  if (hash.length > maxFragment) return null;
  const p = new URLSearchParams(hash.replace(/^#/, ''));
  const mode = p.get('mode');
  if (p.get('v') !== '1' || (mode !== 'due' && mode !== 'between')) return null;

  const dateTime = (value: string | null) => {
    const [date = '', time = '', ...rest] = (value ?? '').split('T');
    return rest.length === 0 && isDate(date) && isTime(time) ? { date, time } : null;
  };
  const range = (value: string | null) => {
    const [start = '', end = '', ...rest] = (value ?? '').split('-');
    return rest.length === 0 && isTime(start) && isTime(end) ? { start, end } : null;
  };
  const list = (value: string | null) => (value ? value.split(',') : []);

  const start = dateTime(p.get('start'));
  const work = range(p.get('work'));
  const breakTime = p.has('break') ? range(p.get('break')) : null;
  const days = p.has('days') ? list(p.get('days')) : null;
  const holidays = list(p.get('off'));
  const timeZone = p.get('tz') ?? '';
  if (!start || !work || !days || (p.has('break') && !breakTime) || !isZone(timeZone)) return null;
  if (!days.every((d) => (weekdays as string[]).includes(d))) return null;
  if (holidays.length > maxHolidays || !holidays.every(isDate)) return null;

  let { hours, endDate, endTime } = defaultState;
  if (mode === 'due') {
    const value = p.get('hours') ?? '';
    hours = Number(value);
    if (!/^\d+(\.\d+)?$/.test(value) || !isHours(hours)) return null;
  } else {
    const end = dateTime(p.get('end'));
    if (!end) return null;
    ({ date: endDate, time: endTime } = end);
  }

  return {
    mode,
    startDate: start.date,
    startTime: start.time,
    hours,
    endDate,
    endTime,
    workStart: work.start,
    workEnd: work.end,
    days: weekdays.filter((d) => days.includes(d)),
    breakTime,
    holidays: [...new Set(holidays)].sort(),
    timeZone,
  };
}

export type CalculatorResult =
  | { ok: true; headline: string; detail: string }
  | { ok: false; message: string };

type ScheduleClass = new (...args: ConstructorParameters<typeof Schedule>) => Schedule;

const at = (date: string, time: string) => `${time} on ${longDate(date)}`;

function duration(ms: number): string {
  const total = Math.round(ms / 60_000);
  const h = Math.floor(total / 60);
  const m = total % 60;
  const hours = `${h} working ${h === 1 ? 'hour' : 'hours'}`;
  return m === 0 ? hours : `${hours} ${m} ${m === 1 ? 'minute' : 'minutes'}`;
}

export function calculate(ScheduleCtor: ScheduleClass, s: CalculatorState): CalculatorResult {
  const fail = (message: string): CalculatorResult => ({ ok: false, message });
  if (!isDate(s.startDate) || (s.mode === 'between' && !isDate(s.endDate))) {
    return fail('Enter dates between the years 1900 and 2999.');
  }
  if (s.mode === 'due' && !isHours(s.hours)) {
    return fail(`Enter at least one minute (0.02 hours), up to ${maxHours} hours.`);
  }
  if (s.holidays.length > maxHolidays) return fail(`Use at most ${maxHolidays} holidays.`);
  const problem = scheduleProblem(s);
  if (problem) return fail(problem);

  let schedule: Schedule | undefined;
  try {
    schedule = new ScheduleCtor({ timeZone: s.timeZone, rules: rules(s) });
    const start = instant(s.startDate, s.startTime, s.timeZone);
    const from = at(s.startDate, s.startTime);
    if (s.mode === 'due') {
      const due = local(schedule.add(start, Math.round(s.hours * 60) * 60_000), s.timeZone);
      return {
        ok: true,
        headline: `Due ${at(due.date, hhmm(due.minute))} (${s.timeZone})`,
        detail: `${duration(s.hours * 3_600_000)} after ${from}.`,
      };
    }
    const end = instant(s.endDate, s.endTime, s.timeZone);
    if (end < start) return fail('The end must not be before the start.');
    return {
      ok: true,
      headline: duration(schedule.between(start, end)),
      detail: `From ${from} to ${at(s.endDate, s.endTime)} (${s.timeZone}).`,
    };
  } catch (e) {
    return fail(errorMessage(e, s));
  } finally {
    schedule?.free();
  }
}
