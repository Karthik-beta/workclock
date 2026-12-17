- `HolidayRules` describes holidays that come back every year, and
  `expand(years)` turns them into `Holidays`. A `RecurringHoliday` is a month and
  day, the nth or last weekday of a month, the weekday before or after a date,
  or a number of days from Western or Orthodox Easter, with an optional first
  and last year. Holidays on a weekend can be observed on the nearest, next or
  previous free day, never two on one day.
- Rust: `Holidays::dates` returns the dates of the rule, in order, and
  `Error::InvalidHolidayRule` reports a recurring holiday that no year can have.
