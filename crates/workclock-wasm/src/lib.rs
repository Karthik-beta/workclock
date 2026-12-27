// SPDX-FileCopyrightText: 2026 Karthik P
// SPDX-License-Identifier: MIT

//! WebAssembly bindings for workclock, built with wasm-pack into the `workclock`
//! npm package.
//!
//! Instants come in as `Date` objects, ISO 8601 strings with an offset,
//! `Temporal.Instant`s or `Temporal.ZonedDateTime`s, and go out as `Date`
//! objects; durations are numbers of milliseconds or `Temporal.Duration`s.
//! Dates are `YYYY-MM-DD` strings or `Temporal.PlainDate`s, and go out as
//! `YYYY-MM-DD` strings.
//!
//! The doc comments on exported items become the `JSDoc` of the generated
//! TypeScript declarations, so they are written for JavaScript users.

// The crate is not published and its docs are JSDoc: errors are documented
// with `@throws` tags, and the type names in their braces take no backticks.
#![allow(clippy::missing_errors_doc, clippy::doc_markdown)]

use jiff::civil::{Date, Time, Weekday};
use jiff::fmt::temporal::{Pieces, PiecesOffset};
use jiff::{SignedDuration, Timestamp};
use js_sys::{Array, Float64Array, Function, Object, Reflect};
use wasm_bindgen::prelude::*;
use wasm_bindgen::JsCast;
use workclock::{
    Break, CombinedSchedule as CoreCombined, Error, Holidays, Roll, Rule, Schedule as CoreSchedule,
    SpecialDay, Status, Weekdays, WorkDay,
};

mod holiday_rules;

/// The repository README's Rust example. It runs here because the README is
/// outside the published `workclock` crate.
#[doc = include_str!("../../../README.md")]
#[cfg(doctest)]
pub struct RepositoryReadmeDoctests;

/// The instants a `Date` can hold that the engine supports.
const RANGE: &str = "-009999-01-02T01:59:59Z to 9999-12-30T22:00:00Z";

/// The dates the engine supports, as they are printed.
const DATES: &str = "-009999-01-01 to 9999-12-31";

#[wasm_bindgen(typescript_custom_section)]
const TYPES: &str = r#"
/** Iterable as well as an iterator, so `for...of` and spreading work. */
export interface PeriodIterator {
  [Symbol.iterator](): PeriodIterator;
}

/** A day of the week. */
export type Weekday = "mon" | "tue" | "wed" | "thu" | "fri" | "sat" | "sun";

/**
 * Working hours (`"workday"`) or time off within them (`"break"`) on some days
 * of the week. Times are wall-clock times in the rule's time zone, written
 * `HH:MM`, `HH:MM:SS` or `HH:MM:SS.fff` on a 24-hour clock, such as `"09:00"`
 * or `"17:30:00"`.
 */
export interface HoursRule {
  type: "workday" | "break";
  /** Wall-clock start, such as `"09:00"`. */
  start: string;
  /** Wall-clock end; at or before `start` means the hours end the next day. */
  end: string;
  /**
   * Days on which the hours start. Defaults to Monday to Friday, for breaks
   * too, so a break on a weekend workday needs its own `days`.
   */
  days?: readonly Weekday[];
  /** IANA time zone; defaults to the schedule's. */
  timeZone?: string;
}

/** Dates that are not worked, each from 00:00 to the next 00:00. */
export interface HolidaysRule {
  type: "holidays";
  /** Dates such as `"2026-12-25"`. */
  dates: readonly string[];
  /** IANA time zone; defaults to the schedule's. */
  timeZone?: string;
}

/**
 * Other working hours on some dates, such as a short day before a holiday.
 * On each date the hours replace the workday hours that start on it, and
 * breaks and holidays still apply. A workday shift that started the day
 * before and runs into the date is kept. Several special days on one date
 * add up.
 *
 * @example
 * ```js
 * const christmasEve = { type: "specialday", start: "08:00", end: "12:00", dates: ["2026-12-24"] };
 * ```
 */
export interface SpecialDayRule {
  type: "specialday";
  /** Wall-clock start, such as `"08:00"`. */
  start: string;
  /** Wall-clock end; at or before `start` means the hours end the next day. */
  end: string;
  /** Dates such as `"2026-12-24"`. */
  dates: readonly string[];
  /** IANA time zone; defaults to the schedule's. */
  timeZone?: string;
}

/**
 * A holiday that comes back every year:
 *
 * - `"fixed"`: a month and day. 29 February exists in leap years only.
 * - `"nthWeekday"`: the `n`th weekday of a month, with `n` from 1 to 5. A month
 *   without a fifth one has no holiday.
 * - `"lastWeekday"`: the last weekday of a month.
 * - `"weekdayBefore"` and `"weekdayAfter"`: the closest weekday before or after
 *   a month and day, never that day itself.
 * - `"easter"` and `"orthodoxEaster"`: `offset` days after Western or Orthodox
 *   Easter Sunday, or before it if negative, from -100 to 100. Good Friday is
 *   -2.
 *
 * Months are 1 to 12. `firstYear` and `lastYear` are the first and last years
 * that have the holiday.
 */
export type RecurringHoliday = { firstYear?: number; lastYear?: number } & (
  | { type: "fixed"; month: number; day: number }
  | { type: "nthWeekday"; month: number; n: number; weekday: Weekday }
  | { type: "lastWeekday"; month: number; weekday: Weekday }
  | { type: "weekdayBefore" | "weekdayAfter"; month: number; day: number; weekday: Weekday }
  | { type: "easter" | "orthodoxEaster"; offset: number }
);

/**
 * Where a holiday on the weekend is observed: on its own date (`"none"`), on
 * the closest free day, or the later one if two are equally close
 * (`"nearest"`), or on the next or previous free day (`"next"`,
 * `"previous"`). A day is free if it is neither on the weekend nor already a
 * holiday.
 */
export type Observed = "none" | "nearest" | "next" | "previous";

/** What `new HolidayRules` takes. */
export interface HolidayRulesOptions {
  /** The holidays, in any order. */
  holidays: readonly RecurringHoliday[];
  /** Where holidays on the weekend are observed; defaults to `"none"`. */
  observed?: Observed;
  /** The days of the weekend; defaults to Saturday and Sunday. */
  weekend?: readonly Weekday[];
}

/**
 * One rule of a schedule. Working time is the time inside workdays, except
 * shifts that start on a special date, and inside special days, and outside
 * breaks and holidays.
 */
export type Rule = HoursRule | HolidaysRule | SpecialDayRule;

/** What `new Schedule` takes. */
export interface ScheduleOptions {
  /** IANA time zone for rules without their own; defaults to `"UTC"`. */
  timeZone?: string;
  /** The rules, in any order. */
  rules: readonly Rule[];
}

/**
 * A `Temporal.Instant` or `Temporal.ZonedDateTime`, native or from a polyfill.
 * Only `epochNanoseconds` is read, and it must be a whole number of
 * milliseconds.
 */
export interface TemporalInstantLike {
  readonly [Symbol.toStringTag]: "Temporal.Instant" | "Temporal.ZonedDateTime";
  readonly epochNanoseconds: bigint;
}

/**
 * A `Temporal.Duration` of hours, minutes, seconds and smaller units, adding
 * up to a whole number of milliseconds. Years, months, weeks and days are
 * rejected, because working time is elapsed time.
 */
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

/**
 * A `Date`, an ISO 8601 string with a UTC offset, or a `Temporal.Instant` or
 * `Temporal.ZonedDateTime`.
 */
export type Instant = Date | string | TemporalInstantLike;

/** Working time as a number of milliseconds, or as a `Temporal.Duration`. */
export type Duration = number | TemporalDurationLike;

/**
 * A `Temporal.PlainDate`, native or from a polyfill. Only its ISO date, as
 * `toString()` prints it, is read, so any calendar works.
 */
export interface TemporalPlainDateLike {
  readonly [Symbol.toStringTag]: "Temporal.PlainDate";
}

/**
 * A calendar date: a `YYYY-MM-DD` string, such as `"2026-01-05"`, or a
 * `Temporal.PlainDate`. Years before 0000 take the extended form
 * `-YYYYYY-MM-DD`, such as `"-000001-01-01"`; dates run from
 * `"-009999-01-01"` to `"9999-12-31"`. A `Date` is not a calendar date: it is
 * an instant, whose date depends on a time zone.
 */
export type PlainDate = string | TemporalPlainDateLike;

/**
 * How `addBusinessDays` moves a date that is not a business day when `n` is
 * 0: to the next business day (`"following"`), to the previous one
 * (`"preceding"`), or to the next or previous one unless that lands in
 * another month, then the other way (`"modifiedFollowing"`,
 * `"modifiedPreceding"`).
 */
export type Roll = "following" | "preceding" | "modifiedFollowing" | "modifiedPreceding";

/** A period: a maximal stretch of working time. */
export interface Period {
  start: Date;
  end: Date;
}

/**
 * Whether a schedule is open at an instant, and when that next changes.
 * `closesAt` or `opensAt` is `null` if it does not change within 366 days,
 * plus seven days per holiday date and per special date.
 */
export type Status = { isOpen: true; closesAt: Date | null } | { isOpen: false; opensAt: Date | null };

/**
 * Batch methods of `Schedule` and `CombinedSchedule`. Instants come as an
 * array of `Instant`s, returning numbers or
 * `Date`s, or as a `Float64Array` of milliseconds since the epoch, returning a
 * `Float64Array`. Durations come as one number for every item, or one per
 * item. A failing item throws, naming its index.
 */
export interface TimeBatchMethods {
  /**
   * `between` for each pair.
   * @throws {RangeError} If `a` and `b` differ in length.
   */
  betweenMany(a: Float64Array, b: Float64Array): Float64Array;
  betweenMany(a: readonly Instant[], b: readonly Instant[]): number[];
  betweenMany(a: Float64Array | readonly Instant[], b: Float64Array | readonly Instant[]): Float64Array | number[];
  /** `add` for each instant. */
  addMany(t: Float64Array, ms: Duration | readonly Duration[] | Float64Array): Float64Array;
  addMany(t: readonly Instant[], ms: Duration | readonly Duration[] | Float64Array): Date[];
  addMany(t: Float64Array | readonly Instant[], ms: Duration | readonly Duration[] | Float64Array): Float64Array | Date[];
  /** `sub` for each instant. */
  subMany(t: Float64Array, ms: Duration | readonly Duration[] | Float64Array): Float64Array;
  subMany(t: readonly Instant[], ms: Duration | readonly Duration[] | Float64Array): Date[];
  subMany(t: Float64Array | readonly Instant[], ms: Duration | readonly Duration[] | Float64Array): Float64Array | Date[];
  /** `status` for each instant. A `Float64Array` returns `Status` objects too. */
  statusMany(t: Float64Array | readonly Instant[]): Status[];
  /** `nextChange` for each instant; `NaN` in a `Float64Array` where it is `null`. */
  nextChangeMany(t: Float64Array): Float64Array;
  nextChangeMany(t: readonly Instant[]): (Date | null)[];
  nextChangeMany(t: Float64Array | readonly Instant[]): Float64Array | (Date | null)[];
  /** `previousChange` for each instant; `NaN` in a `Float64Array` where it is `null`. */
  previousChangeMany(t: Float64Array): Float64Array;
  previousChangeMany(t: readonly Instant[]): (Date | null)[];
  previousChangeMany(t: Float64Array | readonly Instant[]): Float64Array | (Date | null)[];
}

export interface CombinedSchedule extends TimeBatchMethods {}

/**
 * Batch methods on dates, which come as an array of `PlainDate`s. Day counts
 * come as one number for every item, or one per item. A failing item throws,
 * naming its index.
 */
export interface Schedule extends TimeBatchMethods {
  /** `isBusinessDay` for each date. */
  isBusinessDayMany(dates: readonly PlainDate[]): boolean[];
  /**
   * `businessDays` for each pair.
   * @throws {RangeError} If `a` and `b` differ in length.
   */
  businessDaysMany(a: readonly PlainDate[], b: readonly PlainDate[]): number[];
  /**
   * `addBusinessDays` for each date, with one `roll` for every date.
   * @throws {RangeError} If `dates` and `n` differ in length.
   */
  addBusinessDaysMany(dates: readonly PlainDate[], n: number | readonly number[], roll?: Roll): string[];
}
"#;

/// Returns the version of workclock this module was built from, such as
/// `"0.1.0"`.
#[wasm_bindgen]
#[must_use]
pub fn version() -> String {
    env!("CARGO_PKG_VERSION").to_owned()
}

/// Working time defined by rules, evaluated in IANA time zones.
///
/// Instants are `Date`s, ISO 8601 strings with a UTC offset,
/// `Temporal.Instant`s or `Temporal.ZonedDateTime`s, and durations are numbers
/// of milliseconds or `Temporal.Duration`s. Results are `Date`s and numbers of
/// milliseconds, exact to the millisecond. Dates are `YYYY-MM-DD` strings or
/// `Temporal.PlainDate`s, and come back as `YYYY-MM-DD` strings.
#[wasm_bindgen]
pub struct Schedule(CoreSchedule);

#[wasm_bindgen]
impl Schedule {
    /// Builds a schedule from its rules.
    ///
    /// @param options The default time zone and the rules.
    /// @throws {UnknownZoneError} If a time zone is not in the IANA database.
    /// @throws {NoWorkingTimeError} If the working hours minus the breaks are
    /// empty.
    /// @throws {TypeError} If `options` or a rule has the wrong shape or a field
    /// it does not take; the message names the rule, such as `rules[1]`.
    /// @throws {RangeError} If a time, day or date cannot be read.
    /// @example
    /// ```js
    /// const support = new Schedule({
    ///   timeZone: "Europe/London",
    ///   rules: [
    ///     { type: "workday", start: "09:00", end: "17:00" },
    ///     { type: "break", start: "12:00", end: "13:00" },
    ///     { type: "holidays", dates: ["2026-12-25", "2026-12-28"] },
    ///   ],
    /// });
    /// ```
    #[wasm_bindgen(constructor)]
    pub fn new(
        #[wasm_bindgen(unchecked_param_type = "ScheduleOptions")] options: &JsValue,
    ) -> Result<Schedule, JsValue> {
        if !options.is_object() {
            return Err(type_error(&format!(
                "expected an options object, got {}",
                show(options)
            )));
        }
        only_fields(options, &["timeZone", "rules"])?;
        let mut builder = CoreSchedule::builder();
        if let Some(zone) = optional_string(options, "timeZone")? {
            builder = builder.time_zone(zone);
        }
        let rules = property(options, "rules")?;
        if !Array::is_array(&rules) {
            return Err(type_error(&format!(
                "`rules` must be an array, got {}",
                show(&rules)
            )));
        }
        for (i, value) in Array::from(&rules).iter().enumerate() {
            builder = builder.rule(rule(&value).map_err(|e| prefixed(&format!("rules[{i}]"), e))?);
        }
        builder.build().map(Schedule).map_err(|e| build_error(&e))
    }

    /// Lists the working time of the shifts whose date is `date`.
    ///
    /// A workday shift's date is the date it starts on in its rule's time
    /// zone, and a special day's date is its own.
    ///
    /// @param date The date.
    /// @returns The periods of those shifts, minus breaks and holidays, in
    /// order. They are not clipped to `date`: a night shift runs into the next
    /// date. Empty for a date without working time of its own.
    /// @throws {TypeError} If `date` is not a string or a `Temporal.PlainDate`.
    /// @throws {RangeError} If `date` is not a `YYYY-MM-DD` date in the
    /// supported range.
    /// @example
    /// ```js
    /// support.hoursOn("2026-01-05");
    /// // [{ start: 09:00, end: 12:00 }, { start: 13:00, end: 17:00 }], as Dates
    /// ```
    #[wasm_bindgen(js_name = hoursOn, unchecked_return_type = "Period[]")]
    pub fn hours_on(
        &self,
        #[wasm_bindgen(unchecked_param_type = "PlainDate")] date: &JsValue,
    ) -> Result<JsValue, JsValue> {
        let periods = Array::new();
        for period in self.0.hours_on(plain_date(date)?) {
            periods.push(&period_object(period.start, period.end)?);
        }
        Ok(periods.into())
    }

    /// Tells whether a date is a business day: whether `hoursOn(date)` has any
    /// working time.
    ///
    /// @param date The date.
    /// @throws {TypeError} If `date` is not a string or a `Temporal.PlainDate`.
    /// @throws {RangeError} If `date` is not a `YYYY-MM-DD` date in the
    /// supported range.
    /// @example
    /// ```js
    /// support.isBusinessDay("2026-12-24"); // true
    /// support.isBusinessDay("2026-12-25"); // false
    /// ```
    #[wasm_bindgen(js_name = isBusinessDay)]
    pub fn is_business_day(
        &self,
        #[wasm_bindgen(unchecked_param_type = "PlainDate")] date: &JsValue,
    ) -> Result<bool, JsValue> {
        Ok(self.0.is_business_day(plain_date(date)?))
    }

    /// Counts the business days from one date up to another.
    ///
    /// @param a The first date, counted if it is a business day.
    /// @param b The date to stop at, not counted.
    /// @returns The number of business days in `[a, b)`; negative when `b` is
    /// before `a`.
    /// @throws {TypeError} If a date is not a string or a `Temporal.PlainDate`.
    /// @throws {RangeError} If a date is not a `YYYY-MM-DD` date in the
    /// supported range.
    /// @example
    /// ```js
    /// support.businessDays("2026-12-21", "2026-12-28"); // 4
    /// ```
    #[wasm_bindgen(js_name = businessDays)]
    pub fn business_days(
        &self,
        #[wasm_bindgen(unchecked_param_type = "PlainDate")] a: &JsValue,
        #[wasm_bindgen(unchecked_param_type = "PlainDate")] b: &JsValue,
    ) -> Result<f64, JsValue> {
        Ok(count(self.0.business_days(plain_date(a)?, plain_date(b)?)))
    }

    /// Moves a date by a number of business days.
    ///
    /// @param date The date to move from; it is never counted itself.
    /// @param n Business days to move; a negative number moves back. With 0,
    /// `date` is rolled to a business day.
    /// @param roll How to roll `date` when `n` is 0; defaults to
    /// `"following"`.
    /// @returns The `n`th business day after `date`, or before it, as
    /// `YYYY-MM-DD`.
    /// @throws {NoWorkingTimeError} If no business day is found within 366
    /// days, plus seven days per holiday date and per special date.
    /// @throws {OutOfRangeError} If the result is outside the supported dates.
    /// @throws {TypeError} If `date` is not a string or a `Temporal.PlainDate`,
    /// `n` is not a number or `roll` is not a string.
    /// @throws {RangeError} If `date` is malformed, `n` is not a whole number
    /// within ±`Number.MAX_SAFE_INTEGER`, or `roll` is not a known roll.
    /// @example
    /// ```js
    /// support.addBusinessDays("2026-12-24", 1); // "2026-12-29"
    /// support.addBusinessDays("2026-12-26", 0, "preceding"); // "2026-12-24"
    /// ```
    #[wasm_bindgen(js_name = addBusinessDays)]
    pub fn add_business_days(
        &self,
        #[wasm_bindgen(unchecked_param_type = "PlainDate")] date: &JsValue,
        #[wasm_bindgen(unchecked_param_type = "number")] n: &JsValue,
        #[wasm_bindgen(unchecked_optional_param_type = "Roll")] roll: &JsValue,
    ) -> Result<String, JsValue> {
        let date = plain_date(date)?;
        let (n, roll) = (day_count(n)?, roll_value(roll)?);
        let result = self.0.add_business_days(date, n, roll);
        result
            .map(|d| d.to_string())
            .map_err(|e| date_error(&e, date))
    }

    /// Finds the business day an instant counts towards, such as the day an
    /// order is booked on.
    ///
    /// @param t The instant, read as a date and time in the schedule's
    /// `timeZone`.
    /// @param cutoff A time such as `"15:00"`; an instant at or after it on
    /// its date counts towards the next date.
    /// @returns That date, or the next business day after it, as
    /// `YYYY-MM-DD`.
    /// @throws {NoWorkingTimeError} If no business day is found within 366
    /// days, plus seven days per holiday date and per special date.
    /// @throws {OutOfRangeError} If `t` or the result is outside the supported
    /// range.
    /// @throws {TypeError} If `t` is not a `Date`, a string or a Temporal
    /// instant, or `cutoff` is not a string.
    /// @throws {RangeError} If `t` or `cutoff` is malformed.
    /// @example
    /// ```js
    /// support.businessDateOf("2026-12-24T16:00:00Z", "15:00"); // "2026-12-29"
    /// ```
    #[wasm_bindgen(js_name = businessDateOf)]
    pub fn business_date_of(
        &self,
        #[wasm_bindgen(unchecked_param_type = "Instant")] t: &JsValue,
        #[wasm_bindgen(unchecked_optional_param_type = "string")] cutoff: &JsValue,
    ) -> Result<String, JsValue> {
        let t = instant(t)?;
        let cutoff = if cutoff.is_undefined() {
            None
        } else {
            let text = cutoff.as_string().ok_or_else(|| {
                type_error(&format!("`cutoff` must be a string, got {}", show(cutoff)))
            })?;
            Some(parse_time(&text, "cutoff")?)
        };
        let result = self.0.business_date_of(t, cutoff);
        result.map(|d| d.to_string()).map_err(|e| date_error(&e, t))
    }

    /// Returns `isBusinessDay` for each date.
    ///
    /// @throws What `isBusinessDay` throws, with the failing item's index in
    /// the message.
    #[wasm_bindgen(js_name = isBusinessDayMany, skip_typescript)]
    pub fn is_business_day_many(&self, dates: &JsValue) -> Result<JsValue, JsValue> {
        let dates = plain_dates(dates)?;
        let results = dates
            .into_iter()
            .map(|d| JsValue::from_bool(self.0.is_business_day(d)));
        Ok(results.collect::<Array>().into())
    }

    /// Returns `businessDays` for each pair of `a` and `b`.
    ///
    /// @throws {RangeError} If `a` and `b` differ in length.
    /// @throws What `businessDays` throws, with the failing item's index in
    /// the message.
    #[wasm_bindgen(js_name = businessDaysMany, skip_typescript)]
    pub fn business_days_many(&self, a: &JsValue, b: &JsValue) -> Result<JsValue, JsValue> {
        let (a, b) = (plain_dates(a)?, plain_dates(b)?);
        same_length(a.len(), b.len())?;
        let results = a
            .into_iter()
            .zip(b)
            .map(|(a, b)| JsValue::from_f64(count(self.0.business_days(a, b))));
        Ok(results.collect::<Array>().into())
    }

    /// Returns `addBusinessDays` for each date.
    ///
    /// @throws {RangeError} If `dates` and `n` differ in length.
    /// @throws What `addBusinessDays` throws, with the failing item's index in
    /// the message.
    #[wasm_bindgen(js_name = addBusinessDaysMany, skip_typescript)]
    pub fn add_business_days_many(
        &self,
        dates: &JsValue,
        n: &JsValue,
        roll: &JsValue,
    ) -> Result<JsValue, JsValue> {
        let dates = plain_dates(dates)?;
        let n = day_counts(n, dates.len())?;
        let roll = roll_value(roll)?;
        dates
            .into_iter()
            .zip(n)
            .enumerate()
            .map(|(i, (d, n))| {
                let result = self.0.add_business_days(d, n, roll);
                result
                    .map(|d| JsValue::from_str(&d.to_string()))
                    .map_err(|e| at(i, date_error(&e, d)))
            })
            .collect::<Result<Array, JsValue>>()
            .map(Into::into)
    }
}

/// Two schedules combined with `intersect`, `union` or `minus`.
///
/// It has the methods of `Schedule` that take instants, and can be combined
/// again. It has none that take dates, because no single schedule's shifts
/// decide its dates. The search bound is 366 days, plus seven days per holiday
/// date and per special date of every schedule in it. It can have no working
/// time, which is not an error: `between` is then 0, and `add` throws a
/// `NoWorkingTimeError`.
#[wasm_bindgen]
pub struct CombinedSchedule(CoreCombined);

/// The operations on instants, which `Schedule` and `CombinedSchedule` share.
/// wasm-bindgen has no inheritance between exported classes.
macro_rules! time_operations {
    ($class:ident) => {
        #[wasm_bindgen]
        impl $class {
            /// Combines the schedule with another by the working time they share.
            ///
            /// Schedules are combined as instants, so each keeps its own time zones.
            ///
            /// @param other The other schedule.
            /// @returns A schedule that is open when both are.
            /// @throws {TypeError} If `other` is not a schedule.
            /// @example
            /// ```js
            /// const office = (timeZone) =>
            ///   new Schedule({ timeZone, rules: [{ type: "workday", start: "09:00", end: "17:00" }] });
            /// const both = office("Europe/London").intersect(office("America/New_York"));
            /// both.between("2026-01-05T00:00:00Z", "2026-01-06T00:00:00Z"); // 10_800_000, 3 hours
            /// ```
            #[wasm_bindgen(unchecked_return_type = "CombinedSchedule")]
            pub fn intersect(
                &self,
                #[wasm_bindgen(unchecked_param_type = "Schedule | CombinedSchedule")]
                other: &JsValue,
            ) -> Result<JsValue, JsValue> {
                combine((&self.0).into(), "intersect", other)
            }

            /// Combines the schedule with another by the working time of either.
            ///
            /// @param other The other schedule.
            /// @returns A schedule that is open when at least one is.
            /// @throws {TypeError} If `other` is not a schedule.
            #[wasm_bindgen(unchecked_return_type = "CombinedSchedule")]
            pub fn union(
                &self,
                #[wasm_bindgen(unchecked_param_type = "Schedule | CombinedSchedule")]
                other: &JsValue,
            ) -> Result<JsValue, JsValue> {
                combine((&self.0).into(), "union", other)
            }

            /// Takes the working time of another schedule out of this one's.
            ///
            /// @param other The other schedule.
            /// @returns A schedule that is open when this one is and `other` is not.
            /// @throws {TypeError} If `other` is not a schedule.
            #[wasm_bindgen(unchecked_return_type = "CombinedSchedule")]
            pub fn minus(
                &self,
                #[wasm_bindgen(unchecked_param_type = "Schedule | CombinedSchedule")]
                other: &JsValue,
            ) -> Result<JsValue, JsValue> {
                combine((&self.0).into(), "minus", other)
            }

            /// The right-hand side of `combine`.
            #[wasm_bindgen(js_name = _combineAfter, skip_typescript)]
            #[must_use]
            pub fn combine_after(
                &self,
                left: CombinedSchedule,
                operator: &str,
            ) -> CombinedSchedule {
                CombinedSchedule(match operator {
                    "intersect" => left.0.intersect(&self.0),
                    "union" => left.0.union(&self.0),
                    _ => left.0.minus(&self.0),
                })
            }

            /// Measures the working time between two instants.
            ///
            /// @param a The start.
            /// @param b The end.
            /// @returns The working time in milliseconds; negative when `b` is before
            /// `a`.
            /// @throws {OutOfRangeError} If an instant is outside the supported range.
            /// @throws {TypeError} If an instant is not a `Date`, a string or a Temporal
            /// instant.
            /// @throws {RangeError} If an instant is an invalid `Date` or a string
            /// without a UTC offset.
            /// @example
            /// ```js
            /// support.between("2026-01-05T09:00:00Z", "2026-01-06T09:00:00Z"); // 25200000, 7 hours
            /// ```
            pub fn between(
                &self,
                #[wasm_bindgen(unchecked_param_type = "Instant")] a: &JsValue,
                #[wasm_bindgen(unchecked_param_type = "Instant")] b: &JsValue,
            ) -> Result<f64, JsValue> {
                let duration = self.0.between(instant(a)?, instant(b)?);
                Ok(millis(duration_millis(duration)?))
            }

            /// Finds the instant a given amount of working time after another.
            ///
            /// @param t The instant to count from.
            /// @param ms Working time in milliseconds; a negative amount counts back.
            /// @returns The earliest instant with `ms` of working time after `t`, or
            /// `t` itself when `ms` is zero. A negative `ms` returns `sub(t, -ms)`.
            /// @throws {NoWorkingTimeError} If no working time is found within 366
            /// days, plus seven days per holiday date and per special date.
            /// @throws {OutOfRangeError} If `t` or the result is outside the supported
            /// range.
            /// @throws {TypeError} If `t` is not a `Date`, a string or a Temporal
            /// instant, or `ms` is not a number or a `Temporal.Duration`.
            /// @throws {RangeError} If `t` is malformed, or `ms` is not a whole number
            /// of milliseconds within ±`Number.MAX_SAFE_INTEGER`, or is a
            /// `Temporal.Duration` with years, months, weeks or days.
            /// @example
            /// ```js
            /// const due = support.add("2026-12-24T16:30:00Z", 8 * 3_600_000);
            /// due.toISOString(); // "2026-12-30T09:30:00.000Z"
            /// ```
            pub fn add(
                &self,
                #[wasm_bindgen(unchecked_param_type = "Instant")] t: &JsValue,
                #[wasm_bindgen(unchecked_param_type = "Duration")] ms: &JsValue,
            ) -> Result<js_sys::Date, JsValue> {
                let t = instant(t)?;
                let result = self.0.add(t, duration_value(ms)?);
                result.map(date).map_err(|e| search_error(&e, t))
            }

            /// Finds the instant a given amount of working time before another.
            ///
            /// @param t The instant to count back from.
            /// @param ms Working time in milliseconds; a negative amount counts
            /// forward.
            /// @returns The latest instant with `ms` of working time before `t`, or
            /// `t` itself when `ms` is zero. A negative `ms` returns `add(t, -ms)`.
            /// @throws {NoWorkingTimeError} If no working time is found within 366
            /// days, plus seven days per holiday date and per special date.
            /// @throws {OutOfRangeError} If `t` or the result is outside the supported
            /// range.
            /// @throws {TypeError} If `t` is not a `Date`, a string or a Temporal
            /// instant, or `ms` is not a number or a `Temporal.Duration`.
            /// @throws {RangeError} If `t` is malformed, or `ms` is not a whole number
            /// of milliseconds within ±`Number.MAX_SAFE_INTEGER`, or is a
            /// `Temporal.Duration` with years, months, weeks or days.
            pub fn sub(
                &self,
                #[wasm_bindgen(unchecked_param_type = "Instant")] t: &JsValue,
                #[wasm_bindgen(unchecked_param_type = "Duration")] ms: &JsValue,
            ) -> Result<js_sys::Date, JsValue> {
                let t = instant(t)?;
                let result = self.0.sub(t, duration_value(ms)?);
                result.map(date).map_err(|e| search_error(&e, t))
            }

            /// Finds the period of working time at or after an instant.
            ///
            /// @param t The instant to search from.
            /// @returns The period that contains `t`, starting at `t`, or else the
            /// first one after it.
            /// @throws {NoWorkingTimeError} If no working time is found within 366
            /// days, plus seven days per holiday date and per special date.
            /// @throws {OutOfRangeError} If `t` is outside the supported range, or the
            /// search reaches its end.
            /// @throws {TypeError} If `t` is not a `Date`, a string or a Temporal
            /// instant.
            /// @throws {RangeError} If `t` is malformed.
            #[wasm_bindgen(js_name = nextPeriod, unchecked_return_type = "Period")]
            pub fn next_period(
                &self,
                #[wasm_bindgen(unchecked_param_type = "Instant")] t: &JsValue,
            ) -> Result<JsValue, JsValue> {
                let t = instant(t)?;
                let period = self.0.next_period(t).map_err(|e| search_error(&e, t))?;
                period_object(period.start, period.end)
            }

            /// Finds the period of working time at or before an instant.
            ///
            /// @param t The instant to search back from.
            /// @returns The period that contains `t`, ending at `t`, or else the last
            /// one before it.
            /// @throws {NoWorkingTimeError} If no working time is found within 366
            /// days, plus seven days per holiday date and per special date.
            /// @throws {OutOfRangeError} If `t` is outside the supported range, or the
            /// search reaches its start.
            /// @throws {TypeError} If `t` is not a `Date`, a string or a Temporal
            /// instant.
            /// @throws {RangeError} If `t` is malformed.
            #[wasm_bindgen(js_name = previousPeriod, unchecked_return_type = "Period")]
            pub fn previous_period(
                &self,
                #[wasm_bindgen(unchecked_param_type = "Instant")] t: &JsValue,
            ) -> Result<JsValue, JsValue> {
                let t = instant(t)?;
                let period = self.0.previous_period(t).map_err(|e| search_error(&e, t))?;
                period_object(period.start, period.end)
            }

            /// Tells whether an instant is working time.
            ///
            /// @param t The instant.
            /// @returns Whether `t` is working time. A period's start is working time
            /// and its end is not.
            /// @throws {OutOfRangeError} If `t` is outside the supported range.
            /// @throws {TypeError} If `t` is not a `Date`, a string or a Temporal
            /// instant.
            /// @throws {RangeError} If `t` is malformed.
            /// @example
            /// ```js
            /// support.isWorking("2026-01-05T09:00:00Z"); // true
            /// support.isWorking("2026-01-05T17:00:00Z"); // false
            /// ```
            #[wasm_bindgen(js_name = isWorking)]
            pub fn is_working(
                &self,
                #[wasm_bindgen(unchecked_param_type = "Instant")] t: &JsValue,
            ) -> Result<bool, JsValue> {
                Ok(self.0.is_working(instant(t)?))
            }

            /// Tells whether an instant is working time, and when that next changes.
            ///
            /// @param t The instant, such as `new Date()` for now.
            /// @returns `{ isOpen: true, closesAt }` in working time, and otherwise
            /// `{ isOpen: false, opensAt }`, with the instant `nextChange` returns.
            /// @throws {OutOfRangeError} If `t` is outside the supported range.
            /// @throws {TypeError} If `t` is not a `Date`, a string or a Temporal
            /// instant.
            /// @throws {RangeError} If `t` is malformed.
            /// @example
            /// ```js
            /// support.status("2026-01-05T10:00:00Z"); // { isOpen: true, closesAt: 12:00 as a Date }
            /// support.status("2026-01-05T12:30:00Z"); // { isOpen: false, opensAt: 13:00 as a Date }
            /// ```
            #[wasm_bindgen(unchecked_return_type = "Status")]
            pub fn status(
                &self,
                #[wasm_bindgen(unchecked_param_type = "Instant")] t: &JsValue,
            ) -> Result<JsValue, JsValue> {
                status_object(self.0.status(instant(t)?))
            }

            /// Finds when working time next starts or ends.
            ///
            /// @param t The instant to search from.
            /// @returns The first start or end of a period after `t`, or `null` if
            /// there is none within 366 days, plus seven days per holiday date and per
            /// special date, or before the end of the supported range.
            /// @throws {OutOfRangeError} If `t` is outside the supported range.
            /// @throws {TypeError} If `t` is not a `Date`, a string or a Temporal
            /// instant.
            /// @throws {RangeError} If `t` is malformed.
            /// @example
            /// ```js
            /// support.nextChange("2026-01-05T09:00:00Z"); // 12:00, as a Date
            /// ```
            #[wasm_bindgen(js_name = nextChange, unchecked_return_type = "Date | null")]
            pub fn next_change(
                &self,
                #[wasm_bindgen(unchecked_param_type = "Instant")] t: &JsValue,
            ) -> Result<JsValue, JsValue> {
                Ok(date_or_null(self.0.next_change(instant(t)?)))
            }

            /// Finds when working time last started or ended.
            ///
            /// @param t The instant to search back from.
            /// @returns The last start or end of a period at or before `t`, or `null`
            /// if there is none within 366 days, plus seven days per holiday date and
            /// per special date, or after the start of the supported range.
            /// @throws {OutOfRangeError} If `t` is outside the supported range.
            /// @throws {TypeError} If `t` is not a `Date`, a string or a Temporal
            /// instant.
            /// @throws {RangeError} If `t` is malformed.
            /// @example
            /// ```js
            /// support.previousChange("2026-01-05T10:00:00Z"); // 09:00, as a Date
            /// ```
            #[wasm_bindgen(js_name = previousChange, unchecked_return_type = "Date | null")]
            pub fn previous_change(
                &self,
                #[wasm_bindgen(unchecked_param_type = "Instant")] t: &JsValue,
            ) -> Result<JsValue, JsValue> {
                Ok(date_or_null(self.0.previous_change(instant(t)?)))
            }

            /// Lists the periods of working time between two instants.
            ///
            /// @param a The start of the range.
            /// @param b The end of the range.
            /// @returns The periods inside the range, in order, each clipped to it: a
            /// period that contains `a` starts at `a`, and one that runs past `b` ends
            /// at `b`. Empty if `b` is at or before `a`, or if the range has no
            /// working time; unlike `nextPeriod`, this never searches past the range.
            /// @throws {OutOfRangeError} If an instant is outside the supported range.
            /// @throws {TypeError} If an instant is not a `Date`, a string or a
            /// Temporal instant.
            /// @throws {RangeError} If an instant is malformed.
            /// @example
            /// ```js
            /// support.periods("2026-01-05T00:00:00Z", "2026-01-06T00:00:00Z");
            /// // [{ start: 09:00, end: 12:00 }, { start: 13:00, end: 17:00 }], as Dates
            /// ```
            #[wasm_bindgen(unchecked_return_type = "Period[]")]
            pub fn periods(
                &self,
                #[wasm_bindgen(unchecked_param_type = "Instant")] a: &JsValue,
                #[wasm_bindgen(unchecked_param_type = "Instant")] b: &JsValue,
            ) -> Result<JsValue, JsValue> {
                let (a, b) = (instant(a)?, instant(b)?);
                let periods = Array::new();
                for period in self.0.periods(a, b) {
                    periods.push(&period_object(period.start, period.end)?);
                }
                Ok(periods.into())
            }

            /// Iterates over the periods of working time between two instants.
            ///
            /// @param a The start of the range.
            /// @param b The end of the range.
            /// @returns The same periods as `periods`, computed as they are read, so
            /// memory stays bounded however long the range. The instants are checked
            /// here, not when the first period is read.
            /// @throws {OutOfRangeError} If an instant is outside the supported range.
            /// @throws {TypeError} If an instant is not a `Date`, a string or a
            /// Temporal instant.
            /// @throws {RangeError} If an instant is malformed.
            /// @example
            /// ```js
            /// const deadline = new Date("2027-01-01T00:00:00Z");
            /// for (const { start } of support.iterPeriods("2026-12-24T10:00:00Z", "9999-01-01T00:00:00Z")) {
            ///   if (start >= deadline) break;
            /// }
            /// ```
            #[wasm_bindgen(js_name = iterPeriods, unchecked_return_type = "PeriodIterator")]
            pub fn iter_periods(
                &self,
                #[wasm_bindgen(unchecked_param_type = "Instant")] a: &JsValue,
                #[wasm_bindgen(unchecked_param_type = "Instant")] b: &JsValue,
            ) -> Result<JsValue, JsValue> {
                let (lo, end) = (instant(a)?, instant(b)?);
                let iterator: JsValue = PeriodIterator {
                    schedule: (&self.0).into(),
                    lo,
                    end,
                    batch: Vec::new().into_iter(),
                }
                .into();
                // Inherit `[Symbol.iterator]`, and the iterator helpers where they exist.
                let class = Object::get_prototype_of(&iterator);
                let iterator_prototype = Object::get_prototype_of(&Array::new().values());
                let iterator_prototype = Object::get_prototype_of(&iterator_prototype);
                if !Object::is(&Object::get_prototype_of(&class), &iterator_prototype) {
                    Object::set_prototype_of(&class, &iterator_prototype);
                }
                Ok(iterator)
            }

            /// Returns `between` for each pair of `a` and `b`.
            ///
            /// @throws {RangeError} If `a` and `b` differ in length.
            /// @throws What `between` throws, with the failing item's index in the
            /// message.
            #[wasm_bindgen(js_name = betweenMany, skip_typescript)]
            pub fn between_many(&self, a: &JsValue, b: &JsValue) -> Result<JsValue, JsValue> {
                let (a, typed) = instants(a)?;
                let (b, _) = instants(b)?;
                same_length(a.len(), b.len())?;
                let ms = a
                    .into_iter()
                    .zip(b)
                    .enumerate()
                    .map(|(i, (a, b))| {
                        duration_millis(self.0.between(a, b))
                            .map(millis)
                            .map_err(|e| at(i, e))
                    })
                    .collect::<Result<Vec<f64>, JsValue>>()?;
                Ok(if typed {
                    Float64Array::from(&ms[..]).into()
                } else {
                    ms.into_iter()
                        .map(JsValue::from_f64)
                        .collect::<Array>()
                        .into()
                })
            }

            /// Returns `add` for each instant in `t`.
            ///
            /// @throws {RangeError} If `t` and `ms` differ in length.
            /// @throws What `add` throws, with the failing item's index in the
            /// message.
            #[wasm_bindgen(js_name = addMany, skip_typescript)]
            pub fn add_many(&self, t: &JsValue, ms: &JsValue) -> Result<JsValue, JsValue> {
                shift_many(t, ms, |t, d| self.0.add(t, d))
            }

            /// Returns `sub` for each instant in `t`.
            ///
            /// @throws {RangeError} If `t` and `ms` differ in length.
            /// @throws What `sub` throws, with the failing item's index in the
            /// message.
            #[wasm_bindgen(js_name = subMany, skip_typescript)]
            pub fn sub_many(&self, t: &JsValue, ms: &JsValue) -> Result<JsValue, JsValue> {
                shift_many(t, ms, |t, d| self.0.sub(t, d))
            }

            /// Returns `status` for each instant in `t`.
            ///
            /// @throws What `status` throws, with the failing item's index in the
            /// message.
            #[wasm_bindgen(js_name = statusMany, skip_typescript)]
            pub fn status_many(&self, t: &JsValue) -> Result<JsValue, JsValue> {
                let (t, _) = instants(t)?;
                t.into_iter()
                    .map(|t| status_object(self.0.status(t)))
                    .collect::<Result<Array, JsValue>>()
                    .map(Into::into)
            }

            /// Returns `nextChange` for each instant in `t`.
            ///
            /// @throws What `nextChange` throws, with the failing item's index in the
            /// message.
            #[wasm_bindgen(js_name = nextChangeMany, skip_typescript)]
            pub fn next_change_many(&self, t: &JsValue) -> Result<JsValue, JsValue> {
                change_many(t, |t| self.0.next_change(t))
            }

            /// Returns `previousChange` for each instant in `t`.
            ///
            /// @throws What `previousChange` throws, with the failing item's index in
            /// the message.
            #[wasm_bindgen(js_name = previousChangeMany, skip_typescript)]
            pub fn previous_change_many(&self, t: &JsValue) -> Result<JsValue, JsValue> {
                change_many(t, |t| self.0.previous_change(t))
            }
        }
    };
}

time_operations!(Schedule);
time_operations!(CombinedSchedule);

/// Combines `left` with `other`, a `Schedule` or `CombinedSchedule` object.
/// Rust cannot borrow an exported class from a `JsValue` of unknown type, so
/// this calls a method that both classes have.
fn combine(left: CoreCombined, operator: &str, other: &JsValue) -> Result<JsValue, JsValue> {
    Reflect::get(other, &"_combineAfter".into())
        .and_then(JsCast::dyn_into::<Function>)
        .and_then(|method| method.call2(other, &CombinedSchedule(left).into(), &operator.into()))
        .map_err(|_| type_error("other must be a Schedule or a CombinedSchedule"))
}

fn shift_many(
    t: &JsValue,
    ms: &JsValue,
    op: impl Fn(Timestamp, SignedDuration) -> Result<Timestamp, Error>,
) -> Result<JsValue, JsValue> {
    let (t, typed) = instants(t)?;
    let ms = durations(ms, t.len())?;
    let results = t
        .into_iter()
        .zip(ms)
        .enumerate()
        .map(|(i, (t, d))| op(t, d).map_err(|e| at(i, search_error(&e, t))))
        .collect::<Result<Vec<Timestamp>, JsValue>>()?;
    Ok(if typed {
        let ms: Vec<f64> = results.iter().map(|t| millis(t.as_millisecond())).collect();
        Float64Array::from(&ms[..]).into()
    } else {
        results.into_iter().map(date).collect::<Array>().into()
    })
}

fn change_many(
    t: &JsValue,
    find: impl Fn(Timestamp) -> Option<Timestamp>,
) -> Result<JsValue, JsValue> {
    let (t, typed) = instants(t)?;
    let changes = t.into_iter().map(find);
    Ok(if typed {
        let ms: Vec<f64> = changes
            .map(|change| change.map_or(f64::NAN, |t| millis(t.as_millisecond())))
            .collect();
        Float64Array::from(&ms[..]).into()
    } else {
        changes.map(date_or_null).collect::<Array>().into()
    })
}

const HOURS_FIELDS: &[&str] = &["type", "start", "end", "days", "timeZone"];

fn rule(value: &JsValue) -> Result<Rule, JsValue> {
    if !value.is_object() {
        return Err(type_error(&format!(
            "expected a rule object, got {}",
            show(value)
        )));
    }
    let zone = optional_string(value, "timeZone")?;
    Ok(match optional_string(value, "type")?.as_deref() {
        Some("workday") => {
            only_fields(value, HOURS_FIELDS)?;
            let (start, end, days) = hours(value)?;
            in_zone(WorkDay::new(start, end, days), zone, WorkDay::time_zone).into()
        }
        Some("break") => {
            only_fields(value, HOURS_FIELDS)?;
            let (start, end, days) = hours(value)?;
            in_zone(Break::new(start, end, days), zone, Break::time_zone).into()
        }
        Some("holidays") => {
            only_fields(value, &["type", "dates", "timeZone"])?;
            let rule = Holidays::new(dates(value, "holiday")?);
            in_zone(rule, zone, Holidays::time_zone).into()
        }
        Some("specialday") => {
            only_fields(value, &["type", "start", "end", "dates", "timeZone"])?;
            let (start, end) = (time(value, "start")?, time(value, "end")?);
            let rule = SpecialDay::new(start, end, dates(value, "special day")?);
            in_zone(rule, zone, SpecialDay::time_zone).into()
        }
        _ => {
            return Err(type_error(
                "rule `type` must be \"workday\", \"break\", \"holidays\" or \"specialday\"",
            ))
        }
    })
}

/// `rule` with its own time zone, if it names one.
fn in_zone<R>(rule: R, zone: Option<String>, time_zone: impl FnOnce(R, String) -> R) -> R {
    match zone {
        Some(zone) => time_zone(rule, zone),
        None => rule,
    }
}

fn property(object: &JsValue, key: &str) -> Result<JsValue, JsValue> {
    Reflect::get(object, &JsValue::from_str(key))
}

/// Rejects a field outside `known`, such as a misspelt `timezone`, which would
/// otherwise be ignored. One that is `undefined` counts as absent.
fn only_fields(object: &JsValue, known: &[&str]) -> Result<(), JsValue> {
    for key in Reflect::own_keys(object)?.iter() {
        let Some(name) = key.as_string() else {
            continue; // a symbol
        };
        if !known.contains(&name.as_str()) && !property(object, &name)?.is_undefined() {
            return Err(type_error(&format!(
                "unknown field `{name}`; expected `{}`",
                known.join("`, `")
            )));
        }
    }
    Ok(())
}

fn optional_string(object: &JsValue, key: &str) -> Result<Option<String>, JsValue> {
    let value = property(object, key)?;
    if value.is_undefined() {
        return Ok(None);
    }
    value
        .as_string()
        .map(Some)
        .ok_or_else(|| type_error(&format!("`{key}` must be a string, got {}", show(&value))))
}

fn hours(rule: &JsValue) -> Result<(Time, Time, Weekdays), JsValue> {
    let (start, end) = (time(rule, "start")?, time(rule, "end")?);
    let days = optional_weekdays(rule, "days")?.unwrap_or(Weekdays::MON_TO_FRI);
    Ok((start, end, days))
}

fn optional_weekdays(object: &JsValue, key: &str) -> Result<Option<Weekdays>, JsValue> {
    let days = property(object, key)?;
    if days.is_undefined() {
        return Ok(None);
    }
    if !Array::is_array(&days) {
        return Err(type_error(&format!(
            "`{key}` must be an array, got {}",
            show(&days)
        )));
    }
    let days = Array::from(&days);
    days.iter()
        .map(|day| weekday(&day))
        .collect::<Result<_, _>>()
        .map(Some)
}

fn time(rule: &JsValue, key: &str) -> Result<Time, JsValue> {
    let text =
        optional_string(rule, key)?.ok_or_else(|| type_error(&format!("`{key}` is required")))?;
    parse_time(&text, key)
}

/// `text` as a time; `key` names it in error messages.
fn parse_time(text: &str, key: &str) -> Result<Time, JsValue> {
    let parsed: Time = text.parse().map_err(|_| {
        range_error(&format!(
            "`{key}` must be a time such as \"09:00\", got {text:?}"
        ))
    })?;
    if parsed.subsec_nanosecond() % 1_000_000 != 0 {
        return Err(range_error(&format!(
            "`{key}` has digits below a millisecond, which cannot be represented, got {text:?}"
        )));
    }
    Ok(parsed)
}

fn weekday(day: &JsValue) -> Result<Weekday, JsValue> {
    match day.as_string().as_deref() {
        Some("mon") => Ok(Weekday::Monday),
        Some("tue") => Ok(Weekday::Tuesday),
        Some("wed") => Ok(Weekday::Wednesday),
        Some("thu") => Ok(Weekday::Thursday),
        Some("fri") => Ok(Weekday::Friday),
        Some("sat") => Ok(Weekday::Saturday),
        Some("sun") => Ok(Weekday::Sunday),
        _ => Err(range_error(&format!(
            "days must be \"mon\", \"tue\", ... or \"sun\", got {}",
            show(day)
        ))),
    }
}

/// The rule's `dates`; `noun` names the rule in error messages.
fn dates(rule: &JsValue, noun: &str) -> Result<Vec<Date>, JsValue> {
    let dates = property(rule, "dates")?;
    if !Array::is_array(&dates) {
        return Err(type_error(&format!(
            "`dates` must be an array, got {}",
            show(&dates)
        )));
    }
    Array::from(&dates)
        .iter()
        .map(|value| {
            let text = value.as_string().ok_or_else(|| {
                type_error(&format!(
                    "{noun} dates must be strings, got {}",
                    show(&value)
                ))
            })?;
            parse_date(&text).map_err(|_| {
                range_error(&format!(
                    "{noun} dates must look like \"2026-12-25\", got {text:?}"
                ))
            })
        })
        .collect()
}

/// A calendar date from a `YYYY-MM-DD` string or a `Temporal.PlainDate`.
fn plain_date(value: &JsValue) -> Result<Date, JsValue> {
    const EXPECTED: &str = "a \"YYYY-MM-DD\" string or a Temporal.PlainDate";
    match temporal_tag(value).as_deref() {
        // `year`, `month` and `day` are in the date's own calendar, but its
        // text starts with the ISO date in every calendar.
        Some("Temporal.PlainDate") => {
            let text = temporal_text(value);
            parse_date(text.split('[').next().unwrap_or_default())
        }
        Some(tag) => Err(type_error(&format!(
            "a {tag} is not a calendar date; pass {EXPECTED}"
        ))),
        None if value.is_instance_of::<js_sys::Date>() => Err(type_error(&format!(
            "a Date is an instant, not a calendar date; pass {EXPECTED}"
        ))),
        None => match value.as_string() {
            Some(text) => parse_date(&text),
            None => Err(type_error(&format!(
                "expected {EXPECTED}, got {}",
                show(value)
            ))),
        },
    }
}

/// `text` as a date: `YYYY-MM-DD`, or `±YYYYYY-MM-DD` with an extended year as
/// `Date` prints years before 0000.
fn parse_date(text: &str) -> Result<Date, JsValue> {
    let bytes = text.as_bytes();
    let year = if matches!(bytes.first(), Some(b'+' | b'-')) {
        7
    } else {
        4
    };
    let well_formed = bytes.len() == year + 6
        && bytes.iter().enumerate().all(|(i, &c)| match i {
            0 if year == 7 => true,
            _ if i == year || i == year + 3 => c == b'-',
            _ => c.is_ascii_digit(),
        });
    well_formed
        .then(|| text.parse().ok())
        .flatten()
        .ok_or_else(|| {
            range_error(&format!(
                "{text:?} is not a date such as \"2026-01-05\" in the supported range {DATES}"
            ))
        })
}

fn plain_dates(value: &JsValue) -> Result<Vec<Date>, JsValue> {
    if !Array::is_array(value) {
        return Err(type_error(&format!(
            "expected an array of dates, got {}",
            show(value)
        )));
    }
    Array::from(value)
        .iter()
        .enumerate()
        .map(|(i, value)| plain_date(&value).map_err(|e| at(i, e)))
        .collect()
}

/// `n` as a number of business days.
fn day_count(n: &JsValue) -> Result<i64, JsValue> {
    let number = n.as_f64().ok_or_else(|| {
        type_error(&format!(
            "`n` must be a number of business days, got {}",
            show(n)
        ))
    })?;
    integer(number).ok_or_else(|| {
        range_error(&format!(
            "`n` must be a whole number within ±Number.MAX_SAFE_INTEGER, got {}",
            number_text(number)
        ))
    })
}

/// `len` numbers of business days from one number, or from an array of them.
fn day_counts(value: &JsValue, len: usize) -> Result<Vec<i64>, JsValue> {
    if value.as_f64().is_some() {
        return Ok(vec![day_count(value)?; len]);
    }
    if !Array::is_array(value) {
        return Err(type_error(&format!(
            "`n` must be a number or an array of numbers, got {}",
            show(value)
        )));
    }
    let items = Array::from(value);
    same_length(len, items.length() as usize)?;
    items
        .iter()
        .enumerate()
        .map(|(i, n)| day_count(&n).map_err(|e| at(i, e)))
        .collect()
}

fn roll_value(roll: &JsValue) -> Result<Roll, JsValue> {
    if roll.is_undefined() {
        return Ok(Roll::Following);
    }
    match roll.as_string().as_deref() {
        Some("following") => Ok(Roll::Following),
        Some("preceding") => Ok(Roll::Preceding),
        Some("modifiedFollowing") => Ok(Roll::ModifiedFollowing),
        Some("modifiedPreceding") => Ok(Roll::ModifiedPreceding),
        Some(_) => Err(range_error(&format!(
            "`roll` must be \"following\", \"preceding\", \"modifiedFollowing\" or \"modifiedPreceding\", got {}",
            show(roll)
        ))),
        None => Err(type_error(&format!(
            "`roll` must be a string, got {}",
            show(roll)
        ))),
    }
}

fn instant(value: &JsValue) -> Result<Timestamp, JsValue> {
    if let Some(tag) = temporal_tag(value) {
        return temporal_instant(value, &tag);
    }
    if let Some(date) = value.dyn_ref::<js_sys::Date>() {
        let ms = date.get_time();
        if ms.is_nan() {
            return Err(range_error("invalid Date"));
        }
        return from_millis(ms).ok_or_else(|| out_of_range(&String::from(date.to_iso_string())));
    }
    let Some(text) = value.as_string() else {
        return Err(type_error(&format!(
            "expected a Date, an ISO 8601 string, a Temporal.Instant or a Temporal.ZonedDateTime, got {}",
            show(value)
        )));
    };
    let t: Timestamp = text.parse().map_err(|_| {
        if is_instant_outside_range(&text) {
            out_of_range(&text)
        } else {
            range_error(&format!(
                "{text:?} is not an ISO 8601 instant with a UTC offset in the supported range {RANGE}, such as \"2026-01-05T09:00:00Z\""
            ))
        }
    })?;
    if t.subsec_nanosecond() % 1_000_000 != 0 {
        return Err(range_error(&format!(
            "{text:?} has digits below a millisecond, which a Date cannot hold"
        )));
    }
    whole_millis(t.as_millisecond()).ok_or_else(|| out_of_range(&text))
}

/// The `Symbol.toStringTag` of a Temporal object, such as
/// `"Temporal.Instant"`. Native Temporal and polyfills both set it.
fn temporal_tag(value: &JsValue) -> Option<String> {
    if !value.is_object() {
        return None;
    }
    let tag = Reflect::get(value, &js_sys::Symbol::to_string_tag())
        .ok()?
        .as_string()?;
    tag.starts_with("Temporal.").then_some(tag)
}

/// `value` as Temporal prints it, such as `2026-01-05T09:00:00Z`.
fn temporal_text(value: &JsValue) -> String {
    value
        .dyn_ref::<js_sys::Object>()
        .map(|object| String::from(object.to_string()))
        .unwrap_or_default()
}

/// The instant of a `Temporal.Instant` or `Temporal.ZonedDateTime`.
fn temporal_instant(value: &JsValue, tag: &str) -> Result<Timestamp, JsValue> {
    if tag != "Temporal.Instant" && tag != "Temporal.ZonedDateTime" {
        return Err(type_error(&format!(
            "a {tag} is not an instant; pass a Temporal.Instant or a Temporal.ZonedDateTime"
        )));
    }
    let ns = property(value, "epochNanoseconds")?;
    let ns = ns
        .dyn_ref::<js_sys::BigInt>()
        .and_then(|big| big.to_string(10).ok())
        .and_then(|digits| String::from(digits).parse::<i128>().ok())
        .ok_or_else(|| type_error(&format!("{tag} has no bigint `epochNanoseconds`")))?;
    let text = temporal_text(value);
    let t = Timestamp::from_nanosecond(ns).map_err(|_| out_of_range(&text))?;
    if t.subsec_nanosecond() % 1_000_000 != 0 {
        return Err(range_error(&format!(
            "{text} has digits below a millisecond, which a Date cannot hold"
        )));
    }
    whole_millis(t.as_millisecond()).ok_or_else(|| out_of_range(&text))
}

/// The working time of a `Temporal.Duration`, which may use hours and
/// smaller units only.
fn temporal_duration(value: &JsValue) -> Result<SignedDuration, JsValue> {
    let field = |name: &str| -> Result<i128, JsValue> {
        let number = property(value, name)?.as_f64().unwrap_or(f64::NAN);
        // Temporal keeps every field a whole number below 2^53 in magnitude.
        if number.fract() != 0.0 || number.abs() > 9_007_199_254_740_991.0 {
            return Err(type_error(&format!(
                "Temporal.Duration `{name}` must be a whole number"
            )));
        }
        #[allow(clippy::cast_possible_truncation)] // checked to be whole and in range
        Ok(number as i128)
    };
    let text = temporal_text(value);
    for name in ["years", "months", "weeks", "days"] {
        if field(name)? != 0 {
            return Err(range_error(&format!(
                "a Temporal.Duration of working time cannot have years, months, weeks or days, got {text}; use hours"
            )));
        }
    }
    let ns = field("hours")? * 3_600_000_000_000
        + field("minutes")? * 60_000_000_000
        + field("seconds")? * 1_000_000_000
        + field("milliseconds")? * 1_000_000
        + field("microseconds")? * 1_000
        + field("nanoseconds")?;
    if ns % 1_000_000 != 0 {
        return Err(range_error(&format!(
            "{text} has digits below a millisecond, which cannot be represented"
        )));
    }
    i64::try_from(ns / 1_000_000)
        .ok()
        .filter(|ms| ms.unsigned_abs() <= 9_007_199_254_740_991)
        .map(SignedDuration::from_millis)
        .ok_or_else(|| {
            range_error(&format!(
                "durations must be within ±Number.MAX_SAFE_INTEGER milliseconds, got {text}"
            ))
        })
}

/// Whether `text` is a well-formed date, time and offset that lies outside
/// the range of a `Timestamp`, such as "9999-12-31T23:00:00Z".
fn is_instant_outside_range(text: &str) -> bool {
    Pieces::parse(text).is_ok_and(|pieces| {
        pieces.time().is_some()
            && matches!(
                pieces.offset(),
                Some(PiecesOffset::Zulu | PiecesOffset::Numeric(_))
            )
    })
}

/// An instant `ms` milliseconds after the Unix epoch.
fn epoch(ms: f64) -> Result<Timestamp, JsValue> {
    // Also true for NaN and the infinities.
    if ms.fract() != 0.0 {
        return Err(range_error(&format!(
            "instants must be whole milliseconds since the epoch, got {}",
            number_text(ms)
        )));
    }
    from_millis(ms).ok_or_else(|| out_of_range(&number_text(ms)))
}

fn from_millis(ms: f64) -> Option<Timestamp> {
    integer(ms).and_then(whole_millis)
}

/// The instant `ms` milliseconds after the epoch, if it is inside the
/// supported range. jiff accepts the fraction of a second past either end of
/// that range, which Python rejects, so the bound is checked here.
fn whole_millis(ms: i64) -> Option<Timestamp> {
    const MIN: i64 = -377_705_023_201_000; // -009999-01-02T01:59:59Z
    const MAX: i64 = 253_402_207_200_000; // 9999-12-30T22:00:00Z
    (MIN..=MAX)
        .contains(&ms)
        .then(|| Timestamp::from_millisecond(ms).ok())
        .flatten()
}

/// Instants from an array of `Instant`s, or from a `Float64Array` of epoch
/// milliseconds; the flag is true for the latter.
fn instants(value: &JsValue) -> Result<(Vec<Timestamp>, bool), JsValue> {
    if let Some(array) = value.dyn_ref::<Float64Array>() {
        let t = array
            .to_vec()
            .into_iter()
            .enumerate()
            .map(|(i, ms)| epoch(ms).map_err(|e| at(i, e)))
            .collect::<Result<_, _>>()?;
        return Ok((t, true));
    }
    if !Array::is_array(value) {
        return Err(type_error(
            "expected an array of instants or a Float64Array",
        ));
    }
    let t = Array::from(value)
        .iter()
        .enumerate()
        .map(|(i, value)| instant(&value).map_err(|e| at(i, e)))
        .collect::<Result<_, _>>()?;
    Ok((t, false))
}

/// `len` durations from one number of milliseconds, or from an array or
/// `Float64Array` of them.
fn durations(value: &JsValue, len: usize) -> Result<Vec<SignedDuration>, JsValue> {
    if value.as_f64().is_some() || temporal_tag(value).is_some() {
        return Ok(vec![duration_value(value)?; len]);
    }
    if let Some(array) = value.dyn_ref::<Float64Array>() {
        let ms = array.to_vec();
        same_length(len, ms.len())?;
        return ms
            .into_iter()
            .enumerate()
            .map(|(i, ms)| duration(ms).map_err(|e| at(i, e)))
            .collect();
    }
    if !Array::is_array(value) {
        return Err(type_error(
            "expected milliseconds as a number, a Temporal.Duration, an array or a Float64Array",
        ));
    }
    let items = Array::from(value);
    same_length(len, items.length() as usize)?;
    items
        .iter()
        .enumerate()
        .map(|(i, item)| {
            if item.as_f64().is_none() && temporal_tag(&item).is_none() {
                return Err(at(
                    i,
                    type_error(&format!(
                        "durations must be numbers or Temporal.Duration objects, got {}",
                        show(&item)
                    )),
                ));
            }
            duration_value(&item).map_err(|e| at(i, e))
        })
        .collect()
}

fn same_length(a: usize, b: usize) -> Result<(), JsValue> {
    if a == b {
        Ok(())
    } else {
        Err(range_error(&format!(
            "batch inputs differ in length: {a} and {b}"
        )))
    }
}

/// Prefixes an error's message with the index of the batch item that caused it.
fn at(index: usize, error: JsValue) -> JsValue {
    prefixed(&format!("item {index}"), error)
}

fn prefixed(prefix: &str, error: JsValue) -> JsValue {
    if let Some(error) = error.dyn_ref::<js_sys::Error>() {
        let message = String::from(error.message());
        error.set_message(&format!("{prefix}: {message}"));
    }
    error
}

/// `value` for an error message: strings quoted, numbers as they are, other
/// values as JSON or, failing that, by their type.
fn show(value: &JsValue) -> String {
    if let Some(text) = value.as_string() {
        return format!("{text:?}");
    }
    if let Some(big) = value.dyn_ref::<js_sys::BigInt>() {
        if let Ok(digits) = big.to_string(10) {
            return format!("{}n", String::from(digits));
        }
    }
    if let Some(number) = value.as_f64() {
        return number_text(number);
    }
    js_sys::JSON::stringify(value)
        .ok()
        .and_then(|json| json.as_string())
        .or_else(|| value.js_typeof().as_string())
        .unwrap_or_default()
}

fn number_text(number: f64) -> String {
    if number.is_infinite() {
        let sign = if number < 0.0 { "-" } else { "" };
        format!("{sign}Infinity")
    } else {
        // As JavaScript prints them, except that Rust never uses an exponent.
        number.to_string()
    }
}

/// `ms` as working time: a number of milliseconds, without the coercion
/// JavaScript would apply, or a `Temporal.Duration`.
fn duration_value(ms: &JsValue) -> Result<SignedDuration, JsValue> {
    if let Some(number) = ms.as_f64() {
        return duration(number);
    }
    match temporal_tag(ms).as_deref() {
        Some("Temporal.Duration") => temporal_duration(ms),
        Some(tag) => Err(type_error(&format!(
            "a {tag} is not a duration; pass milliseconds or a Temporal.Duration"
        ))),
        None => Err(type_error(&format!(
            "`ms` must be a number of milliseconds or a Temporal.Duration, got {}",
            show(ms)
        ))),
    }
}

fn duration(ms: f64) -> Result<SignedDuration, JsValue> {
    integer(ms)
        .map(SignedDuration::from_millis)
        .ok_or_else(|| {
            range_error(&format!(
                "durations must be whole numbers of milliseconds within ±Number.MAX_SAFE_INTEGER, got {}",
                number_text(ms)
            ))
        })
}

/// `value` as an `i64` if it is a whole number that a double holds exactly.
fn integer(value: f64) -> Option<i64> {
    const LIMIT: f64 = 9_007_199_254_740_991.0; // Number.MAX_SAFE_INTEGER
    #[allow(clippy::cast_possible_truncation)] // checked to be whole and in range
    (value.fract() == 0.0 && value.abs() <= LIMIT).then_some(value as i64)
}

fn duration_millis(duration: SignedDuration) -> Result<i64, JsValue> {
    i64::try_from(duration.as_millis()).map_err(|_| engine_error(&Error::OutOfRange))
}

#[allow(clippy::cast_precision_loss)] // every instant in jiff's range is below 2^53 ms
fn millis(ms: i64) -> f64 {
    ms as f64
}

#[allow(clippy::cast_precision_loss)] // jiff's range has fewer than 2^53 dates
fn count(days: i64) -> f64 {
    days as f64
}

fn date(t: Timestamp) -> js_sys::Date {
    js_sys::Date::new(&JsValue::from_f64(millis(t.as_millisecond())))
}

/// How many periods `PeriodIterator` computes at a time.
const PERIOD_BATCH: usize = 1024;

/// The periods of `iterPeriods`, computed a batch at a time.
#[wasm_bindgen]
pub struct PeriodIterator {
    schedule: CoreCombined,
    /// Where the next batch starts.
    lo: Timestamp,
    end: Timestamp,
    batch: std::vec::IntoIter<std::ops::Range<Timestamp>>,
}

#[wasm_bindgen]
impl PeriodIterator {
    /// The next period, as the iterator protocol expects.
    #[allow(clippy::should_implement_trait)] // JavaScript's iterator protocol, not Rust's
    #[wasm_bindgen(unchecked_return_type = "IteratorResult<Period, undefined>")]
    pub fn next(&mut self) -> Result<JsValue, JsValue> {
        if self.batch.len() == 0 && self.lo < self.end {
            let batch: Vec<_> = self
                .schedule
                .periods(self.lo, self.end)
                .take(PERIOD_BATCH)
                .collect();
            // Periods are maximal, so the next one starts after the last one ends.
            self.lo = match batch.last() {
                Some(last) if batch.len() == PERIOD_BATCH => last.end,
                _ => self.end,
            };
            self.batch = batch.into_iter();
        }
        let result = Object::new();
        let next = self.batch.next();
        Reflect::set(&result, &"done".into(), &next.is_none().into())?;
        if let Some(period) = next {
            Reflect::set(
                &result,
                &"value".into(),
                &period_object(period.start, period.end)?,
            )?;
        }
        Ok(result.into())
    }
}

fn date_or_null(t: Option<Timestamp>) -> JsValue {
    t.map_or(JsValue::NULL, |t| date(t).into())
}

fn status_object(status: Status) -> Result<JsValue, JsValue> {
    let (is_open, key, change) = match status {
        Status::Open { closes_at } => (true, "closesAt", closes_at),
        Status::Closed { opens_at } => (false, "opensAt", opens_at),
    };
    let object = Object::new();
    Reflect::set(&object, &"isOpen".into(), &is_open.into())?;
    Reflect::set(&object, &key.into(), &date_or_null(change))?;
    Ok(object.into())
}

fn period_object(start: Timestamp, end: Timestamp) -> Result<JsValue, JsValue> {
    let period = js_sys::Object::new();
    Reflect::set(&period, &"start".into(), &date(start))?;
    Reflect::set(&period, &"end".into(), &date(end))?;
    Ok(period.into())
}

fn type_error(message: &str) -> JsValue {
    js_sys::TypeError::new(message).into()
}

fn range_error(message: &str) -> JsValue {
    js_sys::RangeError::new(message).into()
}

/// An `Error` named after the matching class in `errors.js`, with a `kind`
/// that the classes recognise in `instanceof` checks.
fn engine_error(error: &Error) -> JsValue {
    let (name, kind) = match error {
        Error::NoWorkingTime => ("NoWorkingTimeError", "no_working_time"),
        Error::OutOfRange => ("OutOfRangeError", "out_of_range"),
        Error::UnknownZone { .. } => ("UnknownZoneError", "unknown_zone"),
        _ => ("WorkclockError", "unknown"),
    };
    workclock_error(name, kind, &error.to_string())
}

/// A build error, saying why a schedule has no working time.
fn build_error(error: &Error) -> JsValue {
    match error {
        Error::NoWorkingTime => workclock_error(
            "NoWorkingTimeError",
            "no_working_time",
            "schedule has no working time: its working hours minus its breaks are empty",
        ),
        _ => engine_error(error),
    }
}

/// An error from a search that started at `t`, naming the search bound when
/// no working time was found.
fn search_error(error: &Error, t: Timestamp) -> JsValue {
    match error {
        Error::NoWorkingTime => workclock_error(
            "NoWorkingTimeError",
            "no_working_time",
            &format!(
                "no working time within 366 days, plus seven days per holiday date and per special date, of {t}"
            ),
        ),
        _ => engine_error(error),
    }
}

/// An error from a business-day search that started at `from`, naming the
/// search bound when no business day was found.
fn date_error(error: &Error, from: impl std::fmt::Display) -> JsValue {
    match error {
        Error::NoWorkingTime => workclock_error(
            "NoWorkingTimeError",
            "no_working_time",
            &format!(
                "no business day within 366 days, plus seven days per holiday date and per special date, of {from}"
            ),
        ),
        Error::OutOfRange => workclock_error(
            "OutOfRangeError",
            "out_of_range",
            &format!("result is outside the supported dates {DATES}"),
        ),
        _ => engine_error(error),
    }
}

/// An `OutOfRangeError` for an input instant, shown as `value`.
fn out_of_range(value: &str) -> JsValue {
    workclock_error(
        "OutOfRangeError",
        "out_of_range",
        &format!("{value} is outside the supported range {RANGE}"),
    )
}

fn workclock_error(name: &str, kind: &str, message: &str) -> JsValue {
    let js_error = js_sys::Error::new(message);
    js_error.set_name(name);
    // Setting a property on a fresh Error object cannot fail.
    let _ = Reflect::set(&js_error, &"kind".into(), &kind.into());
    js_error.into()
}
