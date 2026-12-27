// SPDX-FileCopyrightText: 2026 Karthik P
// SPDX-License-Identifier: MIT

'use client';
import { X } from 'lucide-react';
import { useState } from 'react';
import { type ScheduleInputs, longDate, weekdays } from '@/lib/week-strip';
import { TimeInput, field } from './fields';

export const timeZones = [
  'UTC',
  'Europe/London',
  'Europe/Berlin',
  'America/New_York',
  'America/Chicago',
  'America/Los_Angeles',
  'America/Sao_Paulo',
  'Asia/Kolkata',
  'Asia/Singapore',
  'Asia/Tokyo',
  'Australia/Sydney',
];
const dayNames = ['Mon', 'Tue', 'Wed', 'Thu', 'Fri', 'Sat', 'Sun'];
const label = 'text-ui font-medium text-text-2';
const datePattern = /^\d{4}-\d{2}-\d{2}$/;

export function withHoliday(holidays: string[], date: string, on: boolean): string[] {
  return on ? [...new Set([...holidays, date])].sort() : holidays.filter((d) => d !== date);
}

/** Working hours, days, break, holidays and time zone, shared by the playground and calculator. */
export function ScheduleFields({
  idPrefix,
  value,
  onChange,
  disabled,
  timeZones: zones,
  errorId,
  onInvalidChange,
}: {
  idPrefix: string;
  value: ScheduleInputs;
  onChange: (patch: Partial<ScheduleInputs>) => void;
  disabled: boolean;
  timeZones: string[];
  errorId: string;
  onInvalidChange: (key: string, invalid: boolean) => void;
}) {
  const [newHoliday, setNewHoliday] = useState('');
  const setHoliday = (date: string, on: boolean) =>
    onChange({ holidays: withHoliday(value.holidays, date, on) });
  const timeProps = { errorId, onInvalidChange };

  return (
    <>
      <div className="flex flex-col gap-1.5">
        <span className={label}>Working hours</span>
        <div className="flex items-center gap-1.5">
          <TimeInput
            aria-label="Working hours start"
            value={value.workStart}
            onCommit={(v) => onChange({ workStart: v })}
            {...timeProps}
          />
          <span className="text-ui text-text-2">to</span>
          <TimeInput
            aria-label="Working hours end"
            value={value.workEnd}
            onCommit={(v) => onChange({ workEnd: v })}
            {...timeProps}
          />
        </div>
      </div>

      <div className="flex flex-col gap-1.5">
        <span id={`${idPrefix}-days`} className={label}>
          Working days
        </span>
        <div role="group" aria-labelledby={`${idPrefix}-days`} className="flex flex-wrap gap-1.5">
          {weekdays.map((day, i) => {
            const on = value.days.includes(day);
            return (
              <button
                key={day}
                type="button"
                aria-pressed={on}
                onClick={() =>
                  onChange({
                    days: on
                      ? value.days.filter((d) => d !== day)
                      : weekdays.filter((d) => d === day || value.days.includes(d)),
                  })
                }
                className={`h-9 w-11 rounded-md border text-ui ${
                  on ? 'border-text bg-text text-bg' : 'border-text-3 bg-bg text-text-2'
                }`}
              >
                {dayNames[i]}
              </button>
            );
          })}
        </div>
      </div>

      <div className="flex flex-col gap-1.5">
        <div className="flex items-center gap-2">
          <input
            id={`${idPrefix}-break`}
            type="checkbox"
            className="size-4 accent-[var(--wc-text)]"
            checked={value.breakTime !== null}
            onChange={(e) =>
              onChange({ breakTime: e.target.checked ? { start: '12:00', end: '13:00' } : null })
            }
          />
          <label htmlFor={`${idPrefix}-break`} className={label}>
            Break
          </label>
        </div>
        {value.breakTime && (
          <div className="flex items-center gap-1.5">
            <TimeInput
              aria-label="Break start"
              value={value.breakTime.start}
              onCommit={(v) => value.breakTime && onChange({ breakTime: { ...value.breakTime, start: v } })}
              {...timeProps}
            />
            <span className="text-ui text-text-2">to</span>
            <TimeInput
              aria-label="Break end"
              value={value.breakTime.end}
              onCommit={(v) => value.breakTime && onChange({ breakTime: { ...value.breakTime, end: v } })}
              {...timeProps}
            />
          </div>
        )}
      </div>

      <div className="flex flex-col gap-1.5">
        <label htmlFor={`${idPrefix}-holiday`} className={label}>
          Holidays
        </label>
        {value.holidays.length > 0 && (
          <ul className="flex flex-col gap-1">
            {value.holidays.map((d) => (
              <li key={d} className="flex items-center justify-between gap-2 text-ui text-text">
                {longDate(d, { short: true })}
                <button
                  type="button"
                  aria-label={`Remove ${longDate(d)}`}
                  className="flex size-6 items-center justify-center rounded-sm text-text-2 hover:text-text"
                  onClick={() => setHoliday(d, false)}
                >
                  <X className="size-4" />
                </button>
              </li>
            ))}
          </ul>
        )}
        <div className="flex gap-1.5">
          <input
            id={`${idPrefix}-holiday`}
            type="date"
            className={`${field} min-w-0 flex-1`}
            value={newHoliday}
            onChange={(e) => setNewHoliday(e.target.value)}
          />
          <button
            type="button"
            className={`${field} font-medium hover:border-text`}
            disabled={disabled || !datePattern.test(newHoliday)}
            onClick={() => {
              setHoliday(newHoliday, true);
              setNewHoliday('');
            }}
          >
            Add
          </button>
        </div>
      </div>

      <div className="flex flex-col gap-1.5">
        <label htmlFor={`${idPrefix}-zone`} className={label}>
          Time zone
        </label>
        <select
          id={`${idPrefix}-zone`}
          className={field}
          value={value.timeZone}
          onChange={(e) => onChange({ timeZone: e.target.value })}
        >
          {zones.map((z) => (
            <option key={z} value={z}>
              {z}
            </option>
          ))}
        </select>
      </div>
    </>
  );
}
