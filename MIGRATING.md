# Migrating from businesstimedelta

workclock ships a compatibility layer for
[businesstimedelta](https://github.com/seppemans/businesstimedelta) 1.0.1.
Most code migrates with one line:

```python
import workclock.compat as businesstimedelta
```

`WorkDayRule`, `LunchTimeRule`, `HolidayRule`, `Rules` and `BusinessTimeDelta`
preserve the usual constructors, arithmetic and `hours`/`seconds` properties,
and treat naive datetimes as UTC. The
businesstimedelta test suite runs against `workclock.compat` in CI.

For new code, the typed API (`workclock.Schedule`) is smaller and stricter: it
rejects naive datetimes, returns a signed `between`
([#12](https://github.com/seppemans/businesstimedelta/issues/12)), and has
batch methods for lists and NumPy arrays. `Rules.difference` keeps
businesstimedelta's absolute value, so existing code sees no change there.

## Intentional differences

The table compares businesstimedelta 1.0.1 with `workclock.compat` and includes
both upstream bug fixes and other differences that can affect a migration.

| Case | businesstimedelta 1.0.1 | workclock.compat | Regression tests |
|---|---|---|---|
| Overnight shift, Monday 22:00–Tuesday 06:00 | Counts 0h. Adding 4h from the start lands on Wednesday 02:00. Subtracting 4h from the end raises `OverflowError`. | Counts 8h. Both moves land on Tuesday 02:00. | [Overnight shift](tests/python/upstream_issues/test_overnight_shift.py#L33) |
| No holiday within the five-year lookup window | Raises `TypeError` when the lookup runs out ([#8](https://github.com/seppemans/businesstimedelta/issues/8), [#10](https://github.com/seppemans/businesstimedelta/issues/10)). | Dates after the last holiday follow the regular work schedule. A standalone `HolidayRule` can find holidays beyond five years and raises `NoWorkingTimeError` when there is no holiday in the search direction. | [Add across a holiday](tests/python/upstream_issues/test_issue_8.py#L17), [difference after the last holiday](tests/python/upstream_issues/test_issue_10.py#L19), [standalone holiday lookup](tests/python/test_calendar_differentials.py#L320), [standalone exhaustion](tests/python/test_compat_holiday_rule.py#L167) |
| Work and holidays in different zones ([#9](https://github.com/seppemans/businesstimedelta/issues/9)) | Subtracting time can loop indefinitely. | Uses each rule's zone and counts the remaining working time. | [Mixed-zone subtraction](tests/python/upstream_issues/test_issue_9.py#L39) |
| Time off starts inside a shift and ends with the shift | Can count the time off as work. | Subtracts the union of the time-off blocks from the union of working hours. | [Break ending with the shift](tests/python/test_calendar_differentials.py#L107) |
| Empty `WorkDayRule`, such as 09:00–09:00 | `next()` and `previous()` return a zero-length block. `difference()` is zero and adding positive time keeps searching. | `difference()` is zero. Period searches and addition raise `NoWorkingTimeError`. | [Empty workday](tests/python/test_calendar_differentials.py#L126) |
| Combined rules with no open period near the query | The search has no overall bound. | Working-time searches raise `NoWorkingTimeError` after 366 days plus seven days per holiday date without finding work. | [Bounded search](tests/python/test_calendar_differentials.py#L148) |
| Zone of a datetime result | Can return the rule's zone. A result in another zone can still represent the same instant. | Returns the input's `tzinfo`, or UTC for a naive input. | [Result time zone](tests/python/test_calendar_differentials.py#L157), [naive input](tests/python/test_compat.py#L128) |
| Negative `BusinessTimeDelta` | Adding one moves the clock back from the start of the next block. Subtracting one moves it forward from the end of the previous block. | Adding a negative delta subtracts working time. Subtracting a negative delta adds it. | [Negative deltas](tests/python/test_calendar_differentials.py#L166) |
| Rule boundary in a repeated hour when daylight saving time ends | pytz's default chooses the second occurrence. | Chooses the first occurrence. | [Repeated shift start](tests/python/test_calendar_differentials.py#L179) |
| Holiday on a daylight saving transition date | Removes 24 hours from the holiday's start. | Uses the two local midnights, so the holiday may last 23 or 25 hours. | [DST holidays](tests/python/test_calendar_differentials.py#L190) |
| Holiday list or holiday object changes after construction | Reads `holidays` during each lookup, including a replacement attribute. | Reads and copies the dates at construction. | [Holiday snapshots](tests/python/test_calendar_differentials.py#L204) |
| A python-holidays object | Expands years on demand if the object allows it, during the five-year lookup. | Preloads expandable objects for 1970–2100 and copies any other dates the object already holds. For `expand=False`, supply the years up front, for example with `years=range(2026, 2031)`. | [Holiday preload and range](tests/python/test_calendar_differentials.py#L217), [end of the preload window](tests/python/test_compat.py#L100) |
| `datetime` objects in a holiday list | Accepts the list at construction. The date lookup ignores its datetime entries. | Raises `TypeError`. Supply `date` objects. | [Holiday date validation](tests/python/test_calendar_differentials.py#L235) |
| Working-day values outside integer weekdays 0–6 | Ignores values that never equal a weekday and accepts values such as `1.0` as Tuesday. | Raises `ValueError` for invalid weekday entries when computing with the rule. | [Weekday validation](tests/python/test_calendar_differentials.py#L243), [boolean weekdays](tests/python/test_compat.py#L63) |
| `Rules.next()` and `Rules.previous()` with overlapping shifts | Returns a block from one of the rules. | Merges the overlapping shifts into one continuous working period. | [Overlapping shifts](tests/python/test_calendar_differentials.py#L254) |
| `HolidayRule.previous(dt)` at the start of a holiday, or subtraction across holidays | Returns the holiday starting at `dt`, so subtraction can count that same holiday again. | Finds a holiday before `dt`. Subtraction across multiple holidays counts each block once. | [Holiday boundary and subtraction](tests/python/test_calendar_differentials.py#L280) |
| Supported rules in `Rules` | Calls the supplied rules' Python methods. A nested `Rules` can participate in the calculation. | By default, `WorkDayRule` supplies working time and `LunchTimeRule` and `HolidayRule` supply time off. Computations raise `TypeError` for nested `Rules`, holiday rules used as working time, custom rule classes and subclasses overriding the computation methods. Direct calls to an override still run. | [Nested rules](tests/python/test_calendar_differentials.py#L294), [custom and unsupported rules](tests/python/test_compat.py#L210) |
| One-shot iterable passed to `Rules` | Consumes it while collecting working rules and misses its time-off rules on the second pass. | Reads it once and uses both working time and time off. | [One-shot iterable](tests/python/test_calendar_differentials.py#L311) |
| Holiday lookup helpers | Exposes `HolidayRule.next_holiday()` and a `reverse` flag on `HolidayRule.next()`. | Use `HolidayRule.next()` and `HolidayRule.previous()`. | [Holiday search helpers](tests/python/test_calendar_differentials.py#L320) |
| Rule time zone argument | Defaults to `pytz.utc` and uses pytz's `localize()` to resolve boundaries. | Defaults to `datetime.timezone.utc`. Accepts IANA names, `zoneinfo.ZoneInfo`, pytz zones and `datetime.timezone.utc`. A fixed-offset `tzinfo` without an IANA name raises `TypeError`. | [Rule time zones](tests/python/test_calendar_differentials.py#L335) |
| Delta operators with unrelated operands | Equality can raise `AttributeError`. Subtraction returns `None` for an unsupported type. | Equality with an ordinary unrelated object is false. Subtraction raises `TypeError` for an unsupported type. | [Delta operands](tests/python/test_calendar_differentials.py#L349) |
| Errors reported by the calendar engine | Uses built-in exceptions. | Engine errors inherit from `WorkclockError`. `NoWorkingTimeError` and `UnknownZoneError` also inherit from `ValueError`, and `OutOfRangeError` from `OverflowError`. | [Error hierarchy](tests/python/test_calendar_differentials.py#L361), [holiday rule errors](tests/python/test_compat.py#L183) |

## Upgrading from 0.7 to 1.0

In Python, what 0.7 reported with a `DeprecationWarning` now raises. Run 0.7
with `python -W default::DeprecationWarning` to find these calls first.

| Input | 1.0 raises | Instead |
|---|---|---|
| An unsupported array type as the first argument of a batch method, such as a pandas `Index`, or a `Series` given to `status_many` | `TypeError` | `list(values)` |
| A string, naive `datetime` or `date` in or beside a NumPy array of instants | The error a list gives: `ValueError` for a naive `datetime`, `TypeError` for the others | A `datetime64` value or an aware `datetime` |
| A pandas `Timestamp` or `Timedelta` with digits below a microsecond, in `workclock.compat` too | `ValueError` | `value.floor("us")` |
