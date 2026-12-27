# Shared test fixtures

[Workclock conformance stream](conformance.md) documents the JSON Lines export
of the design examples and how to replay it across bindings.

`design_examples.json` holds every engine-level example from
[DESIGN.md](../../DESIGN.md) (the N and C examples are binding-specific and
live in the Python and JavaScript suites). The Rust, Python and JavaScript test
suites all run it, so the bindings cannot disagree on these cases.
The schedule-format tests wrap these schedules in
[schedule format v1](../../spec/schedule-v1.md) and resolve the named combined
operands into inline nodes. Python tests validate them against the public
schema and Rust tests build them through the parser.

- `schedules` maps a name to a schedule: a default `zone`, and lists of
  `workdays`, `breaks`, `holidays` and `specialdays`. A rule has `start` and
  `end` (`HH:MM`), `days` (`mon` … `sun`) and an optional `zone`. A holiday
  entry has `dates`, inclusive `ranges` of dates, or both, and an optional
  `zone`. A special day has `start`, `end`, `dates` and an optional `zone`.
- Each case has an `id` matching DESIGN.md, a `schedule` name and an `op`:
  - `between` with instants `a` and `b`; `expect.seconds` is the signed result,
    with `expect.nanoseconds` for a fraction of a second.
  - `add` or `sub` with an instant `t`, a signed `seconds` and an optional
    `nanoseconds`; `expect.instant` is the result. Both durations follow the
    [C ABI's rules](../../spec/contract-v1.md#durations), and fixture values are
    whole milliseconds, which every binding can represent.
  - `next_period` or `previous_period` with an instant `t`; `expect.period` is
    the result as `[start, end]`.
  - `is_working` with an instant `t`; `expect.working` is the boolean result.
  - `status` with an instant `t`; `expect.status` has the boolean `is_open` and
    the next `change`, which is `null` when there is none.
  - `next_change` or `previous_change` with an instant `t`; `expect.change` is
    the result, or `null`.
  - `periods` with instants `a` and `b`; `expect.periods` is the list of
    periods, each `[start, end]`.
  - `hours_on` with a `date`; `expect.periods` is the list of periods, each
    `[start, end]`.
  - `is_business_day` with a `date`; `expect.business_day` is the boolean
    result.
  - `business_days` with dates `a` and `b`; `expect.count` is the signed
    result.
  - `add_business_days` with a `date`, a signed `n` and an optional `roll`
    (`following`, `preceding`, `modified_following` or
    `modified_preceding`; `following` when absent); `expect.date` is the
    result.
  - `business_date_of` with an instant `t` and an optional `cutoff`
    (`HH:MM`); `expect.date` is the result.
  - `build`, which only constructs the schedule.
- `combined_schedules` maps a name to `[left, operator, right]`, where `left` and
  `right` name a schedule or another combined schedule, and `operator` is
  `intersect`, `union` or `minus`. `combinations` is a list of cases like
  `cases` for them.
- Each entry of `expansions` has an `id` matching DESIGN.md and a set of
  recurring `holidays`, expanded over `years`, which is `[first, last]`.
  - `observed` is `none` (the default), `nearest`, `next` or `previous`, and
    `weekend` a list of days, `sat` and `sun` when absent.
  - A holiday has a `type`, with `month` and `day` for `fixed`; `month`, `n`
    and `weekday` for `nth_weekday`; `month` and `weekday` for `last_weekday`;
    `month`, `day` and `weekday` for `weekday_before` and `weekday_after`; and
    `offset` in days for `easter` and `orthodox_easter`. `first_year` and
    `last_year` are optional.
  - `expect.dates` is the list of dates, in order, or `expect.error` is
    `invalid_holiday_rule`.
- Instants are RFC 3339 with an offset and are compared as instants, not as
  strings. Dates are `YYYY-MM-DD` calendar dates. A case that must fail has `expect.error`: `no_working_time`,
  `out_of_range` or `unknown_zone`.

`easter.json` lists Western and Orthodox Easter Sunday for 1700 to 2200, as
computed by [python-dateutil](https://dateutil.readthedocs.io/en/stable/easter.html),
whose algorithm is not the one the engine uses. Its Western dates from 1900 to 2099
match the list that the
[US Census Bureau](https://www.census.gov/data/software/x13as/genhol/easter-dates.html)
publishes.
