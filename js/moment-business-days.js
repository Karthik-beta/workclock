// SPDX-FileCopyrightText: 2026 Karthik P
// SPDX-License-Identifier: MIT

import moment from "moment";
import { NoWorkingTimeError, Schedule } from "workclock";

const weekdays = ["sun", "mon", "tue", "wed", "thu", "fri", "sat"];
const defaultWeekdays = [1, 2, 3, 4, 5];
const hours = { start: "09:00", end: "17:00" };

function civilDate(day) {
  // Format for the engine independently of the locale's numeral system.
  return day.clone().locale("en").format(day.year() < 0 ? "YYYYYY-MM-DD" : "YYYY-MM-DD");
}

// A Schedule requires a recurring workday (S19). Without one, the forced
// dates are the complete calendar, including dates also listed as holidays.
function forcedCalendar(forced) {
  const dates = [...forced].map((date) => moment.utc(date)).sort((a, b) => a - b);
  function before(date) {
    const cutoff = moment.utc(date);
    const index = dates.findIndex((day) => day >= cutoff);
    return index === -1 ? dates.length : index;
  }
  return {
    isBusinessDay: (date) => forced.has(date),
    businessDays: (a, b) => before(b) - before(a),
    addBusinessDays(date, amount) {
      const index = before(date) + amount - (amount > 0 && !forced.has(date) ? 1 : 0);
      if (dates[index] === undefined) throw new NoWorkingTimeError("no working time found");
      return civilDate(dates[index]);
    },
  };
}

function withSchedule(day, action) {
  // Moment stores custom updateLocale values on each locale object. Read the
  // receiver's locale on each call so locale changes follow Moment's rules.
  const locale = day.localeData();
  const days = weekdays.filter((_, index) => (locale._workingWeekdays ?? defaultWeekdays).includes(index));
  const parseDates = (values) => (values ?? [])
    .map((text) => moment.utc(text, locale._holidayFormat || "YYYY-MM-DD", day.locale(), true))
    .filter((value) => {
      const [year, month, date] = value.parsingFlags().parsedDateParts;
      return value.isValid() && year !== undefined && month !== undefined && date !== undefined;
    })
    .map(civilDate);
  const forced = new Set(parseDates(locale._forcedBusinessDays));
  if (!days.length) return action(forcedCalendar(forced));
  const holidays = parseDates(locale._holidays).filter((date) => !forced.has(date));
  const rules = [{ type: "workday", ...hours, days }];
  if (forced.size) rules.push({ type: "specialday", ...hours, dates: [...forced] });
  if (holidays.length) rules.push({ type: "holidays", dates: holidays });

  const schedule = new Schedule({ rules });
  try {
    return action(schedule);
  } finally {
    schedule.free();
  }
}

function move(day, amount) {
  if (!day.isValid() || amount === 0) return day;
  const date = civilDate(day);
  const target = withSchedule(day, (schedule) => schedule.addBusinessDays(date, amount));
  // Add a civil-day delta so Moment retains its wall time, offset and zone.
  return day.add(moment.utc(target).diff(moment.utc(date), "days"), "days");
}

function listDays(start, end) {
  if (!start.isValid() || !end.isValid()) return [];
  return withSchedule(start, (schedule) => {
    const days = [];
    for (let day = start; day <= end; day = day.clone().add(1, "day")) {
      if (schedule.isBusinessDay(civilDate(day))) days.push(day);
    }
    return days;
  });
}

moment.fn.isBusinessDay = function () {
  return this.isValid() && withSchedule(this, (schedule) => schedule.isBusinessDay(civilDate(this)));
};

moment.fn.businessAdd = function (amount, period = "days") {
  const day = this.clone();
  if (!day.isValid()) return day;
  if (moment.normalizeUnits(period) !== "day") {
    throw new RangeError("businessAdd measures calendar days");
  }
  const rounded = Math.round(Math.abs(amount));
  if (!Number.isSafeInteger(rounded)) throw new RangeError("business days must be finite and safe integers after rounding");
  return move(day, Math.sign(amount) * rounded);
};

moment.fn.businessSubtract = function (amount, period) {
  return this.businessAdd(-amount, period);
};

moment.fn.businessDiff = function (other, relative = false) {
  if (!this.isValid() || !other.isValid()) return 0;
  // Compare dates in the receiver's locale calendar even across clock times.
  const result = withSchedule(this, (schedule) => schedule.businessDays(civilDate(other), civilDate(this)));
  return relative ? result : Math.abs(result);
};

moment.fn.nextBusinessDay = function () {
  return move(this, 1);
};

moment.fn.prevBusinessDay = function () {
  return move(this, -1);
};

moment.fn.monthBusinessDays = function (partialEndDate) {
  if (partialEndDate && !partialEndDate.isValid()) return [];
  const end = this.clone().endOf("month");
  return listDays(this.clone().startOf("month"), partialEndDate && partialEndDate < end ? partialEndDate : end);
};

moment.fn.monthBusinessWeeks = function (fromToday = false) {
  const start = fromToday ? this.clone() : this.clone().startOf("month");
  const weeks = [];
  let weekStart;
  for (const day of listDays(start, this.clone().endOf("month"))) {
    const monday = civilDate(day.clone().startOf("isoWeek"));
    if (monday !== weekStart) {
      weeks.push([]);
      weekStart = monday;
    }
    weeks.at(-1).push(day);
  }
  return weeks;
};

export default moment;
export { moment as "module.exports" };
