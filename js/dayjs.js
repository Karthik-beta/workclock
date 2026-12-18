// SPDX-FileCopyrightText: 2026 Karthik P
// SPDX-License-Identifier: MIT

import { NoWorkingTimeError, Schedule } from "workclock";

const weekdays = ["sunday", "monday", "tuesday", "wednesday", "thursday", "friday", "saturday"];
const minute = 60_000;
const day = 86_400_000;

function unitName(unit) {
  switch (unit) {
    case "day": case "days": return "Days";
    case "hour": case "hours": return "Hours";
    case "minute": case "minutes": return "Minutes";
    default: throw new Error("Invalid Business Time Unit");
  }
}

export default function businessTime(_options, Dayjs, dayjs) {
  const calendars = new Map();
  let compiledKey;
  let compiled;

  function calendar() {
    const locale = dayjs.locale();
    if (!calendars.has(locale)) {
      const hours = Object.fromEntries(weekdays.map((name, index) => [
        name, index === 0 || index === 6 ? null : [{ start: "09:00:00", end: "17:00:00" }],
      ]));
      calendars.set(locale, { hours, holidays: [] });
    }
    return calendars.get(locale);
  }

  function scheduleFor(reference) {
    const timeZone = reference.isUTC?.() ? "UTC" : Intl.DateTimeFormat().resolvedOptions().timeZone;
    const { hours, holidays } = calendar();
    // The upstream getters expose live settings, so setters alone cannot invalidate the schedule.
    const key = JSON.stringify([timeZone, hours, holidays]);
    if (key !== compiledKey) {
      const rules = weekdays.flatMap((name) => (hours[name] ?? []).map(({ start, end }) => ({
        type: "workday", days: [name.slice(0, 3)], start, end,
      })));
      const next = rules.length
        ? new Schedule({ timeZone, rules: [...rules, { type: "holidays", dates: holidays }] })
        : null;
      compiled?.free();
      compiled = next;
      compiledKey = key;
    }
    return compiled;
  }

  function requireSchedule(reference) {
    const schedule = scheduleFor(reference);
    if (!schedule) throw new NoWorkingTimeError("the business calendar has no working hours");
    return schedule;
  }

  function inCalendar(reference, instant) {
    const local = dayjs(instant);
    return (reference.isUTC?.() ? local.utc() : local).locale(reference.locale());
  }

  function dateOf(reference, instant = reference.toDate()) {
    return inCalendar(reference, instant).format("YYYY-MM-DD");
  }

  function isBusinessTimeAt(schedule, reference, instant) {
    // The Day.js API includes ordinary closings. The engine's intervals are half-open.
    return schedule.isWorking(instant) ||
      (!calendar().holidays.includes(dateOf(reference, instant)) &&
        schedule.previousChange(instant)?.getTime() === instant.getTime());
  }

  function boundary(schedule, reference, instant, forward) {
    if (isBusinessTimeAt(schedule, reference, instant)) return instant;
    return forward ? schedule.nextPeriod(instant).start : schedule.previousPeriod(instant).end;
  }

  function shiftMinutes(reference, amount, forward) {
    const schedule = requireSchedule(reference);
    const start = reference.toDate();
    const ms = Math.round(amount * minute);
    const end = ms === 0
      ? boundary(schedule, reference, start, forward)
      : schedule.add(start, forward ? ms : -ms);
    return inCalendar(reference, end);
  }

  Object.assign(dayjs, {
    getHolidays: () => calendar().holidays,
    setHolidays(holidays) {
      calendar().holidays = holidays;
    },
    getBusinessTime: () => calendar().hours,
    setBusinessTime(hours) {
      calendar().hours = hours;
    },
  });

  Object.assign(Dayjs.prototype, {
    isHoliday() {
      return calendar().holidays.includes(dateOf(this));
    },
    isBusinessDay() {
      return scheduleFor(this)?.isBusinessDay(dateOf(this)) ?? false;
    },
    nextBusinessDay() {
      return this.addBusinessDays(1);
    },
    lastBusinessDay() {
      return this.addBusinessDays(-1);
    },
    addBusinessDays(amount) {
      if (amount === 0) return this.clone();
      const start = dateOf(this);
      const end = requireSchedule(this).addBusinessDays(start, amount);
      const days = (Date.parse(end) - Date.parse(start)) / day;
      return inCalendar(this, this.toDate()).add(days, "day");
    },
    subtractBusinessDays(amount) {
      return this.addBusinessDays(-amount);
    },
    isBusinessTime() {
      const schedule = scheduleFor(this);
      return schedule !== null && isBusinessTimeAt(schedule, this, this.toDate());
    },
    nextBusinessTime() {
      return inCalendar(this, boundary(requireSchedule(this), this, this.toDate(), true));
    },
    lastBusinessTime() {
      return inCalendar(this, boundary(requireSchedule(this), this, this.toDate(), false));
    },
    addBusinessMinutes(amount) {
      return shiftMinutes(this, amount, true);
    },
    subtractBusinessMinutes(amount) {
      return shiftMinutes(this, amount, false);
    },
    addBusinessHours(amount) {
      return this.addBusinessMinutes(amount * 60);
    },
    subtractBusinessHours(amount) {
      return this.subtractBusinessMinutes(amount * 60);
    },
    addBusinessTime(amount, unit) {
      return this[`addBusiness${unitName(unit)}`](amount);
    },
    subtractBusinessTime(amount, unit) {
      return this[`subtractBusiness${unitName(unit)}`](amount);
    },
    businessDaysDiff(comparator) {
      const schedule = scheduleFor(this);
      if (!schedule) return 0;
      const a = this.toDate();
      const b = comparator.toDate();
      if (!isBusinessTimeAt(schedule, this, a) && !isBusinessTimeAt(schedule, this, b) &&
        schedule.between(a, b) === 0) return 0;
      const forward = a <= b;
      const start = dateOf(this, boundary(schedule, this, forward ? a : b, false));
      const end = dateOf(this, boundary(schedule, this, forward ? b : a, true));
      return schedule.businessDays(start, end) * (forward ? 1 : -1) || 0;
    },
    businessMinutesDiff(comparator) {
      const elapsed = scheduleFor(this)?.between(this.toDate(), comparator.toDate()) ?? 0;
      return Math.trunc(elapsed / minute) || 0;
    },
    businessHoursDiff(comparator) {
      return this.businessMinutesDiff(comparator) / 60;
    },
    businessTimeDiff(comparator, unit) {
      return this[`business${unitName(unit)}Diff`](comparator);
    },
  });
}

// Node's require(esm) can pass the plugin directly to dayjs.extend().
export { businessTime as "module.exports" };
