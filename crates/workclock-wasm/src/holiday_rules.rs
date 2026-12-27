// SPDX-FileCopyrightText: 2026 Karthik P
// SPDX-License-Identifier: MIT

use js_sys::{Array, Object, Reflect};
use wasm_bindgen::prelude::*;
use workclock::{HolidayRules as CoreRules, Observed, RecurringHoliday};

use crate::{
    at, integer, only_fields, optional_string, optional_weekdays, prefixed, property, range_error,
    show, type_error, weekday,
};

/// Recurring holidays, and where those on a weekend are observed.
///
/// `expand` turns them into a `"holidays"` rule for the years a schedule needs.
#[wasm_bindgen]
pub struct HolidayRules(CoreRules);

#[wasm_bindgen]
impl HolidayRules {
    /// Reads recurring holidays.
    ///
    /// @param options The holidays and where they are observed.
    /// @throws {TypeError} If `options` or a holiday has the wrong shape or a
    /// field it does not take; the message names the holiday, such as
    /// `holidays[1]`.
    /// @throws {RangeError} If no year has a month, day, `n` or `offset`, a
    /// weekday or `observed` is unknown, or the weekend is all seven days.
    /// @example
    /// ```js
    /// const england = new HolidayRules({
    ///   holidays: [
    ///     { type: "easter", offset: -2 },
    ///     { type: "lastWeekday", month: 8, weekday: "mon" },
    ///     { type: "fixed", month: 12, day: 25 },
    ///     { type: "fixed", month: 12, day: 26 },
    ///   ],
    ///   observed: "next",
    /// });
    /// ```
    #[wasm_bindgen(constructor)]
    pub fn new(
        #[wasm_bindgen(unchecked_param_type = "HolidayRulesOptions")] options: &JsValue,
    ) -> Result<HolidayRules, JsValue> {
        if !options.is_object() {
            return Err(type_error(&format!(
                "expected an options object, got {}",
                show(options)
            )));
        }
        only_fields(options, &["holidays", "observed", "weekend"])?;
        let holidays = property(options, "holidays")?;
        if !Array::is_array(&holidays) {
            return Err(type_error(&format!(
                "`holidays` must be an array, got {}",
                show(&holidays)
            )));
        }
        let holidays = Array::from(&holidays)
            .iter()
            .enumerate()
            .map(|(i, value)| {
                recurring_holiday(&value).map_err(|e| prefixed(&format!("holidays[{i}]"), e))
            })
            .collect::<Result<Vec<_>, _>>()?;
        let mut rules = CoreRules::new(holidays).observed(observed(options)?);
        if let Some(weekend) = optional_weekdays(options, "weekend")? {
            rules = rules
                .weekend(weekend)
                .map_err(|e| range_error(&e.to_string()))?;
        }
        Ok(HolidayRules(rules))
    }

    /// Returns the holidays whose dates, once observed, fall in some years.
    ///
    /// `years` holds every year to include, so `[2026, 2030]` means only those
    /// two. The `years` of a schedule document is a `[first, last]` pair instead.
    ///
    /// The years next to each one are worked out too, so a holiday observed
    /// across New Year is included in the year it is observed in. Each date
    /// extends the search bound of a schedule by seven days, so expand only the
    /// years it needs. The rule is in the schedule's time zone; add a
    /// `timeZone` for another.
    ///
    /// @param years One year, or an array of them.
    /// @returns A rule for `new Schedule`, with its dates in order.
    /// @throws {TypeError} If a year is not a number.
    /// @throws {RangeError} If a year is not a whole number from -9999 to 9999.
    /// @example
    /// ```js
    /// const christmas = new HolidayRules({
    ///   holidays: [{ type: "fixed", month: 12, day: 25 }],
    /// });
    /// christmas.expand([2026, 2027]);
    /// // { type: "holidays", dates: ["2026-12-25", "2027-12-25"] }
    /// ```
    #[wasm_bindgen(unchecked_return_type = "HolidaysRule")]
    pub fn expand(
        &self,
        #[wasm_bindgen(unchecked_param_type = "number | readonly number[]")] years: &JsValue,
    ) -> Result<JsValue, JsValue> {
        let years = if Array::is_array(years) {
            Array::from(years)
                .iter()
                .enumerate()
                .map(|(i, value)| year(&value, "a year").map_err(|e| at(i, e)))
                .collect::<Result<Vec<_>, _>>()?
        } else {
            vec![year(years, "`years`")?]
        };
        let holidays = self.0.expand(years);
        let dates: Array = holidays
            .dates()
            .map(|date| JsValue::from_str(&date.to_string()))
            .collect();
        let rule = Object::new();
        Reflect::set(&rule, &"type".into(), &"holidays".into())?;
        Reflect::set(&rule, &"dates".into(), &dates)?;
        Ok(rule.into())
    }
}

fn observed(options: &JsValue) -> Result<Observed, JsValue> {
    match optional_string(options, "observed")?.as_deref() {
        None | Some("none") => Ok(Observed::None),
        Some("nearest") => Ok(Observed::Nearest),
        Some("next") => Ok(Observed::Next),
        Some("previous") => Ok(Observed::Previous),
        Some(other) => Err(range_error(&format!(
            "`observed` must be \"none\", \"nearest\", \"next\" or \"previous\", got {other:?}"
        ))),
    }
}

fn recurring_holiday(value: &JsValue) -> Result<RecurringHoliday, JsValue> {
    if !value.is_object() {
        return Err(type_error(&format!(
            "expected a holiday object, got {}",
            show(value)
        )));
    }
    let number = |key| whole(&property(value, key)?, &format!("`{key}`"));
    // A number too large for `i8` becomes one that no rule accepts.
    let small = |key| number(key).map(|n| i8::try_from(n).unwrap_or(i8::MAX));
    let day_of_week = || weekday(&property(value, "weekday")?);
    let kind = optional_string(value, "type")?;
    let fields: &[&str] = match kind.as_deref() {
        Some("fixed") => &["month", "day"],
        Some("nthWeekday") => &["month", "n", "weekday"],
        Some("lastWeekday") => &["month", "weekday"],
        Some("weekdayBefore" | "weekdayAfter") => &["month", "day", "weekday"],
        Some("easter" | "orthodoxEaster") => &["offset"],
        _ => {
            return Err(type_error(
                "holiday `type` must be \"fixed\", \"nthWeekday\", \"lastWeekday\", \"weekdayBefore\", \"weekdayAfter\", \"easter\" or \"orthodoxEaster\"",
            ))
        }
    };
    only_fields(
        value,
        &[&["type"], fields, &["firstYear", "lastYear"]].concat(),
    )?;
    let holiday = match kind.as_deref() {
        Some("fixed") => RecurringHoliday::fixed(small("month")?, small("day")?),
        Some("nthWeekday") => {
            RecurringHoliday::nth_weekday(small("month")?, small("n")?, day_of_week()?)
        }
        Some("lastWeekday") => RecurringHoliday::last_weekday(small("month")?, day_of_week()?),
        Some("weekdayBefore") => {
            RecurringHoliday::weekday_before(small("month")?, small("day")?, day_of_week()?)
        }
        Some("weekdayAfter") => {
            RecurringHoliday::weekday_after(small("month")?, small("day")?, day_of_week()?)
        }
        Some("easter") => RecurringHoliday::easter(number("offset")?),
        _ => RecurringHoliday::orthodox_easter(number("offset")?),
    };
    let mut holiday = holiday.map_err(|e| range_error(&e.to_string()))?;
    let first = property(value, "firstYear")?;
    if !first.is_undefined() {
        holiday = holiday.first_year(year(&first, "`firstYear`")?);
    }
    let last = property(value, "lastYear")?;
    if !last.is_undefined() {
        holiday = holiday.last_year(year(&last, "`lastYear`")?);
    }
    Ok(holiday)
}

/// `value` as a whole number; one too large for `i16` becomes `i16::MAX`, which
/// is past every limit.
fn whole(value: &JsValue, name: &str) -> Result<i16, JsValue> {
    let number = value
        .as_f64()
        .ok_or_else(|| type_error(&format!("{name} must be a number, got {}", show(value))))?;
    integer(number)
        .map(|n| i16::try_from(n).unwrap_or(i16::MAX))
        .ok_or_else(|| {
            range_error(&format!(
                "{name} must be a whole number, got {}",
                show(value)
            ))
        })
}

fn year(value: &JsValue, name: &str) -> Result<i16, JsValue> {
    let year = whole(value, name)?;
    if (-9999..=9999).contains(&year) {
        Ok(year)
    } else {
        Err(range_error(&format!(
            "{name} must be from -9999 to 9999, got {}",
            show(value)
        )))
    }
}
