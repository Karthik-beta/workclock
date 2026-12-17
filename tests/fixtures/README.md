# Shared test fixtures

`design_examples.json` holds every engine-level example from
[DESIGN.md](../../DESIGN.md) (the N and C examples are binding-specific and
live in the Python and JavaScript suites). The Rust, Python and JavaScript test
suites all run it, so the bindings cannot disagree on these cases.

- `schedules` maps a name to a schedule: a default `zone`, and lists of
  `workdays`, `breaks`, `holidays` and `specialdays`. A rule has `start` and
  `end` (`HH:MM`), `days` (`mon` … `sun`) and an optional `zone`. A holiday
  entry has `dates`, inclusive `ranges` of dates, or both, and an optional
  `zone`. A special day has `start`, `end`, `dates` and an optional `zone`.
- Each case has an `id` matching DESIGN.md, a `schedule` name and an `op`:
  - `between` with instants `a` and `b`; `expect.seconds` is the signed result.
  - `add` or `sub` with an instant `t` and a signed `seconds`; `expect.instant`
    is the result.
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
- Instants are RFC 3339 with an offset and are compared as instants, not as
  strings. Dates are `YYYY-MM-DD` calendar dates. A case that must fail has `expect.error`: `no_working_time`,
  `out_of_range` or `unknown_zone`.
