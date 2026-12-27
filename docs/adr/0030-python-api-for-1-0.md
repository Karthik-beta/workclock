# 0030. The Python API for 1.0

- Status: Proposed
- Date: 2026-12-27

## Context

0.7 is the last release before 1.0 and settles what cannot change afterwards.
After 1.0, accepting more input or adding a method is a minor release. Turning
an answer into an error, or changing the type of a result, needs a new major
one. So the question for each part of the API is whether we would want to take
something back.

### What the batch methods did in 0.6

Observed with NumPy 2.5.5 and pandas 3.1.2. "Instant methods" are
`between_many`, `add_many`, `sub_many`, `status_many`, `next_change_many` and
`previous_change_many`; "date methods" are `is_business_day_many`,
`business_days_many` and `add_business_days_many`. The first argument decides
the type of the result.

| First argument | Instant methods | Date methods |
|---|---|---|
| Single value | `TypeError` | `TypeError` |
| List, tuple or other iterable | list; naive values and `NaT` are `ValueError` | list; a `datetime` is `TypeError` |
| NumPy `datetime64`, any unit | `datetime64[us]`, `timedelta64[us]`, or `(bool, datetime64[us])` from `status_many`, in UTC | only `datetime64[D]`; returns `bool`, `int64` or `datetime64[D]` |
| `NaT` in an array | `ValueError` with the item | the same |
| Digits below a microsecond | `ValueError` with the item | not applicable |
| Any shape, 0-d and empty included | shape kept; two arguments broadcast | the same |
| Read-only, strided, Fortran or big-endian | accepted; the input is copied and never written to | the same |
| Object array | converted by NumPy: naive as UTC, aware with NumPy's `UserWarning`, integers as microseconds, digits below a microsecond dropped | `date` objects only |
| String array | parsed as UTC | `TypeError` |
| Zone-aware pandas `Series` | `between_many`, `add_many` and `sub_many`: a `Series` with the same index and no name, `NaT` for a missing value. The others: a list | `TypeError` |
| Naive pandas `Series` | `ValueError` | `TypeError` |
| pandas `Index`, `Series` of objects, Polars `Series` | a list, read one item at a time | a list, for `date` objects |
| Masked array or `ndarray` subclass | `TypeError` | `TypeError` |

| Second argument | After a list | After a NumPy array | After a `Series` |
|---|---|---|---|
| Single value | `add_many`, `sub_many` and `add_business_days_many` only | accepted | accepted |
| List of the same length | accepted | accepted | `TypeError` |
| NumPy array | integer counts only | accepted | `TypeError` |
| `Series` | read as a sequence | converted by NumPy | needs an equal index |
| Masked array | read as a sequence | **the mask is ignored** | `TypeError` |
| `timedelta64` in months or years | `TypeError` | an array is converted at an average length | the same, also for a single value |
| `timedelta64` without a unit | `TypeError` | microseconds | microseconds |

### What the other projects document

- NumPy `datetime64` has no time zone. Parsing a string with an offset is
  [deprecated and will raise](https://numpy.org/doc/stable/reference/arrays.datetime.html),
  and so are, since 2.5, `timedelta64` values without a unit. No release notes
  for NumPy 3 [exist yet](https://numpy.org/devdocs/release.html).
- pandas 3 [infers the unit of a column](https://pandas.pydata.org/docs/whatsnew/v3.0.0.html),
  usually microseconds rather than nanoseconds, and `to_numpy()` may return a
  [read-only array](https://pandas.pydata.org/docs/user_guide/migration.html#copy-on-write).
  Our results always have the unit `us`, and inputs are never written to, so
  neither changes an answer.
- The [array API standard](https://data-apis.org/array-api/latest/API_specification/data_types.html)
  has no date or duration types, so there is nothing to conform to, and other
  array libraries cannot hold our inputs.

## Decision

**The array rule for 1.x.** A NumPy array in gives NumPy arrays out, a
supported pandas `Series` gives a `Series`, and a sequence gives a list. Any
other array type is an error, so support for one can be added later without
changing the type of an existing result. Inside or beside a NumPy array, an
instant is a `datetime64` or an aware `datetime`, and an amount is a
`timedelta` or a `timedelta64` with a fixed length. Results are in UTC and in
microseconds. `NaT` stays an error in an array and a missing result in a
`Series`.

| Item | Problem | Change | Who it breaks | Migration |
|---|---|---|---|---|
| Unsupported array types as the first argument | A pandas `Index` or a `Series` gives a list from some methods. Returning a `Series` or an array later would break callers | `DeprecationWarning` in 0.7, `TypeError` in 1.0 | Code that passes an `Index`, an object `Series` or a Polars `Series`, or any `Series` to `status_many`, the change methods or the date methods | `list(values)` |
| Strings, naive `datetime`s and `date`s in or beside an array | Read as UTC without saying so, though a list rejects them. Strings with an offset will stop working in NumPy | `DeprecationWarning` in 0.7, an error in 1.0 | Code that mixes `datetime64` with naive Python values | `np.datetime64(value)`, or an aware `datetime` |
| pandas `Timestamp` and `Timedelta` with digits below a microsecond, alone or in a list | Digits are dropped silently, though a `Series` and an array reject them | `DeprecationWarning` in 0.7, `ValueError` in 1.0 | Code with nanosecond timestamps, `workclock.compat` included | `value.floor("us")` |
| The same values in or beside an array | The documented `ValueError` was missed | `ValueError` in 0.7 | The same, with arrays | the same |
| Numbers in object arrays, numeric strings, `timedelta64` as an instant or the reverse | Read as microseconds; documented as `TypeError` | `TypeError` in 0.7 | Nobody with a meaningful result | give the value a unit |
| `timedelta64` in months, in years or without a unit | Working time of an average month is not what anyone means | `TypeError` in 0.7 | Code that adds `np.timedelta64(1, "M")` | hours, or `add_business_days_many` |
| Masked values | The mask of a second argument was ignored, so hidden rows were calculated | `ValueError` in 0.7 | Code whose results were wrong | filter or fill the array |
| Array values too large for 64-bit microseconds | `OverflowError` with NumPy 2.5, and a wrapped, wrong value with 2.4 | `OutOfRangeError` in 0.7, which is an `OverflowError` | Code whose results were wrong | none needed |
| `RecurringHoliday(...)` | A public constructor with private, unchecked arguments, which also showed in `__match_args__` | `TypeError` in 0.7, as `CombinedSchedule()` | Undocumented calls | a class method, such as `RecurringHoliday.fixed(12, 25)` |

The rows that change at once either returned a wrong answer or were
documented as errors. The rest warn first, because their results can be right.
Everything deprecated here is removed in 1.0.0, not in a 0.7.x release.

**What 1.0 freezes as it is:**

- Every name in `__all__` of `workclock`, `workclock.compat` and
  `workclock.compat.business_duration`, with its parameters, defaults, types
  and exception bases. Names that start with an underscore, and names a module
  only imports, are private.
- `Schedule` and `CombinedSchedule` compare by identity. The rules, `Status`
  and the holiday classes compare and hash by value.
- `Rule`, `Roll` and `Observed` may gain members, and `Status` may gain
  attributes with defaults, in a minor release. `status_many` returns two
  arrays for an array and will not return more.
- Pickles are for the same version of workclock, for example between worker
  processes. To store a schedule, store what it is built from.
- The text of a `repr` or an error message is not part of the API.

**The snapshot.** `tests/python/support/public_api.txt` lists every public
name with its signature, overloads, fields and bases, written from the
installed package with the standard library. `test_public_api.py` compares it
in CI, so any change to it shows in review. The extension's stub,
`_workclock.pyi`, is a private module already kept as text and compared with
the compiled module by `stubtest`; of its names only `__version__` is public.

### Left alone

- **`NaT` in arrays.** Passing it through, as an early plan had it, would work
  for instants but not for `is_business_day_many` and `business_days_many`,
  whose `bool` and `int64` results have no missing value.
- **A single end for a list** in `between_many`, a `timedelta64` amount for a
  list, `ndarray` subclasses such as `memmap`, `DatetimeIndex` support and
  fixed-offset `time_zone`s. They are errors or deprecated today, so 1.x can
  add them.
- **Parameter names** such as `a`, `b`, `d` and `dt`. Short, but documented,
  and making them positional-only would break callers for no result.
- **Equality of schedules.** Two schedules can mean the same with different
  rules, so equality by rules would answer a question nobody asked, and it
  would change which entries a cache keyed by schedules shares.
- **`ValueError` for a weekday that is not an integer**, where a date that is
  not a date is a `TypeError`. Documented, and changing it breaks handlers.
- **`__module__`**, which shows `workclock._schedule`. Changing it for the rule
  classes breaks `typing.get_type_hints`, which looks names up there.
- **Names in the other bindings.** `is_open`, `closes_at`, `time_zone` and the
  method names match Rust and, in camel case, JavaScript.

## Consequences

- Code that runs on 0.7 without a `DeprecationWarning` runs on 1.0. Python
  hides these warnings outside `__main__` and test runners, so the release
  notes have to say how to show them: `python -W default::DeprecationWarning`.
- Object arrays are converted item by item, so they are as slow as lists. An
  array of `datetime64` is as fast as before.
- 1.0 needs one more pull request that turns the three warnings into errors.
- A deliberate API change takes one more step: writing the snapshot again.
