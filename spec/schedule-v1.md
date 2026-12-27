# Schedule format v1

A schedule document describes working time using the rules and operations in
[DESIGN.md](../DESIGN.md). The [JSON Schema](schedule-v1.schema.json) uses
Draft 2020-12.

The document is a single UTF-8 JSON object with `"spec": 1` and a `schedule`
object. Unknown and repeated object members are errors at every level. Write
integer fields as JSON integers without a fraction or exponent. Object
member order is insignificant.

```json
{
  "spec": 1,
  "schedule": {
    "type": "rules",
    "zone": "Europe/London",
    "workdays": [{"start": "09:00", "end": "17:00", "days": ["mon", "tue", "wed", "thu", "fri"]}],
    "breaks": [{"start": "12:00", "end": "13:00", "days": ["mon", "tue", "wed", "thu", "fri"]}],
    "holidays": [{"dates": ["2026-01-01"]}],
    "specialdays": [{"start": "09:00", "end": "12:00", "dates": ["2026-12-24"]}],
    "holiday_rules": [{
      "holidays": [{"type": "fixed", "month": 12, "day": 25}],
      "years": [2026, 2030],
      "observed": "next"
    }]
  }
}
```

## Rule schedules

Set `type` to `rules` and give the schedule's default `zone` as an IANA time
zone name. Use `UTC` for UTC. Each rule or recurring holiday group may
override the zone with its own `zone`. Omission or `null` inherits the
default. The five lists on a rule schedule default to empty when omitted.

| List | Entry |
| --- | --- |
| `workdays` | `start`, `end` and `days` give a shift and the weekdays on which it starts. |
| `breaks` | `start`, `end` and `days` give a break and the weekdays on which it starts. |
| `holidays` | `dates` lists local dates and `ranges` lists inclusive `[first, last]` pairs. Both lists default to empty. |
| `specialdays` | `start`, `end` and `dates` give the replacement shifts on the listed local dates. |
| `holiday_rules` | Each group expands recurring holidays to dates at construction. |

Weekdays are `mon`, `tue`, `wed`, `thu`, `fri`, `sat` and `sun`. Weekday lists
are sets. Times are `HH:MM` or `HH:MM:SS`, with an optional decimal point and
one to nine fractional digits after the seconds. Hours run from `00` to `23`
and minutes and seconds from `00` to `59`. When `end` is at or before
`start`, the interval ends on the following date.

Dates are Gregorian calendar dates with two-digit months and days. Use
`YYYY-MM-DD` for years `0000` through `9999`, and `-YYYYYY-MM-DD` for negative
years, from `-009999` through `-000001`. A holiday range must start on or
before its end. Every date in it counts as a holiday, including both ends.

### Recurring holiday groups

> **`years` is a first and a last year, not a list of years.** `[2026, 2030]`
> means 2026, 2027, 2028, 2029 and 2030, and a single year is written
> `[2026, 2026]`. The `expand` methods of the Rust, Python and JavaScript
> packages take the individual years instead: there `[2026, 2030]` means only
> 2026 and 2030, and the same five years are `2026..=2030` in Rust,
> `range(2026, 2031)` in Python and `[2026, 2027, 2028, 2029, 2030]` in
> JavaScript.

Each group requires `years`, an inclusive `[first, last]` pair, and `holidays`,
a list of the recurring rules below. Years are integers from −9999 through
9999. `observed` may be `none` (the default), `nearest`, `next` or `previous`.
`weekend` defaults to `sat` and `sun` when omitted or `null`. It must leave at
least one day free. Observation and resulting dates follow the
[recurring holiday rules in DESIGN.md](../DESIGN.md#recurring-holidays). The
group is expanded independently, then applied as a holiday rule in its zone.

| `type` | Required fields |
| --- | --- |
| `fixed` | `month`, `day` |
| `nth_weekday` | `month`, `n` (1 through 5), `weekday` |
| `last_weekday` | `month`, `weekday` |
| `weekday_before`, `weekday_after` | `month`, `day`, `weekday` |
| `easter`, `orthodox_easter` | `offset` (−100 through 100 days from Easter Sunday) |

Each rule may have `first_year` and `last_year` to restrict the years it
applies in. Omission or `null` leaves that end unrestricted. If the last year
is before the first, the rule contributes no dates.

## Combined schedules

Set `type` to `combined`. `left` and `right` are inline schedule objects,
each with its own `type`. Set `op` to `intersect`, `union` or `minus`. `minus`
returns the working time of `left` outside the working time of `right`.
Combinations use instants across time zones and may have an empty result.
They support the [time-based operations](../DESIGN.md#combined-schedules).

## Limits and validation

| Limit | Maximum |
| --- | ---: |
| UTF-8 document bytes, including whitespace | 65,536 |
| Schedule tree depth, counting the root as level 1 | 8 |
| Schedule nodes across the tree | 31 |
| Rule entries across the tree, including each recurring group and each rule within it | 128 |
| Date entries across the tree | 8,192 |
| Inclusive years per recurring group | 128 |
| Entries per weekday list | 7 |

Each explicit date and each date covered by a range counts, including
duplicates. Each recurring rule counts once per year in its group's range
plus two adjacent years, even when some candidates yield no date. These
limits apply before expansion.

Schema validation checks document structure and local field constraints.
The parser also checks the original JSON bytes, aggregate limits, real
calendar dates, ordered ranges, recurring holiday semantics, IANA zone
lookup, and whether each rule schedule can produce working time. A valid
combination can have an empty result even when each operand has working time.

In Rust, `workclock_ffi::parse_schedule(&[u8])` returns
`Result<ParsedSchedule, ParseError>`. `ParsedSchedule::Schedule` holds a
`workclock::Schedule` and `ParsedSchedule::Combined` holds a
`workclock::CombinedSchedule`. `ParseError` distinguishes JSON decoding,
unsupported versions, limit violations, invalid values and engine errors.
