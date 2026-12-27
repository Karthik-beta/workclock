# 0026. pandas and Polars columns

- Status: Proposed
- Date: 2026-12-27

## Context

The batch methods take lists or NumPy arrays. The website documents how to
convert a pandas or Polars column to UTC `datetime64` and back
([batch operations](https://workclock.karthik.nz/docs/guides/batch-operations/)),
but nothing in the library or its tests covers a column passed directly.

With workclock 0.5.0rc2 and pandas 2.3.3 and 3.1.2, a zone-aware `Series`
passed to `between_many`, `add_many` or `sub_many` already gives correct
answers, by accident: it is read as a sequence of `datetime`s. The result is
a plain list without the index, a single end for every row fails, `NaT`
raises a confusing error, and digits below a microsecond are dropped, which
the NumPy path refuses to do. It was also more than ten times slower than the
NumPy path on 200,000 rows in one local run, which is not a benchmark.

Polars reaches the engine by leaving the query or through a Python callback.
Its [expression plugins](https://docs.pola.rs/user-guide/plugins/expr_plugins/)
run compiled code inside the query without the GIL.
[Issue 391](https://github.com/Karthik-beta/workclock/issues/391) proposes one
for 0.6; the roadmap has it after 1.0.

## Decision

Build pandas support first: it is a small change in pure Python, and 0.7 takes
no new features. The Polars package follows on its own releases and never
holds up a workclock release.

### pandas

- `between_many`, `add_many` and `sub_many` recognise a `Series` with a
  zone-aware dtype, convert it to UTC and use the NumPy path. No new names.
- The result is a `Series` with the same index: `timedelta64[us]`, or
  datetimes in the zone of the input column.
- The second argument may be a `Series` with an equal index or a single
  value. Different indexes raise `ValueError`, as `businessDuration` does,
  rather than being aligned.
- A missing value gives a missing result, because open tickets are normal in
  a column. NumPy arrays keep rejecting `NaT`.
- A naive `Series` still raises `ValueError`; the message names
  `dt.tz_localize`. Digits below a microsecond raise `ValueError`.
- pandas is imported only when a `Series` is passed, and stays out of
  the dependencies. CI tests pandas 2.3 and the newest release.

Rejected: **docs alone**, because the obvious call works and is slow and lossy
without a warning; and **an
[accessor](https://pandas.pydata.org/docs/development/extending.html)**, a
second name for the same calls that also needs an import to register it.

### Polars

- **Package.** `polars-workclock` on PyPI, imported as `polars_workclock`,
  after `polars-xdt`, `polars-hash` and the other
  [community plugins](https://docs.pola.rs/user-guide/plugins/). It depends on
  `workclock` and `polars`; `workclock` gains no dependency.
- **Location.** A repository of its own,
  [workclock-polars](https://github.com/Karthik-beta/workclock-polars), like
  the PHP and Go bindings. The plugin has to contain Polars' Rust code, and
  that brings in crates with open security notices only Polars can resolve.
  Our required scan reads every lockfile in this repository, so there they
  would block unrelated pull requests. The plugin takes the schedule parser,
  `workclock-ffi`, and the shared fixtures from a workclock release tag, so
  the parser stays unpublished and nothing is copied.
- **API.** `between(schedule, start, end)` first, then `add` and `is_working`,
  as functions that return expressions. The package writes a `Schedule` as a
  [version 1 document](../../spec/schedule-v1.md), with that format's limits,
  and the plugin parses it. Combined schedules raise `TypeError` at first.
- **Supported versions.** The last minor release of the previous Polars major
  and everything in the current one: today `polars>=1.44`, with no upper
  bound. CI tests the oldest and newest, and weekly against a new release.
- **Plugin interface.** Polars
  [checks the plugin's interface version](https://github.com/pola-rs/polars/blob/py-2.2.0/crates/polars-plan/src/plans/aexpr/function_expr/plugin.rs)
  and refuses an unknown major one. It has been 0.1 since early 2024, and the
  `polars-xdt` 0.17.1 wheel of October 2025 ran for us on 1.44.2, 2.0.0 and
  2.2.0, streaming included. The package stays on 0.1, because
  [a higher minor version needs Polars 2.2](https://github.com/pola-rs/polars/pull/30709).
- **Rust version.** `polars` declares no minimum, so the package promises none
  and builds with a pinned stable toolchain. workclock's 1.85 does not change.
- **Nulls.** A null in any input gives a null.
- **Naive columns.** An error that names `dt.replace_time_zone`, which already
  lets the user choose what happens at ambiguous and skipped times. The
  package has no zone option of its own. Other dtypes are errors, not casts.
- **Time units.** `ms`, `us` and `ns` are all accepted, and the result has the
  finer unit of the two inputs, so nothing is rounded. A result that does not
  fit is an error. `add` keeps the column's zone.
- **Elementwise.** Expressions are marked elementwise, since each row depends
  only on itself and the schedule, so the streaming engine runs them
  natively. Polars may then also run them on
  [rows an earlier filter removed](https://github.com/pola-rs/polars/issues/31845).
  `between` fails only for instants or results out of range; for `add`, which
  can also find no working time, the docs say so.
- **Errors.** An invalid schedule raises when the expression is built. A
  failing row raises Polars' `ComputeError`, which is what Polars makes of any
  plugin error, with workclock's message and the value. It has no row number,
  because a streaming batch does not know its place in the column. Output
  types come from a function, not a fixed type, which
  [can abort the process](https://github.com/pola-rs/polars/issues/30650).
- **Wheels.** One `cp311-abi3` wheel for each platform workclock builds for.
  Polars has wheels for all of them, but none for free-threaded Python, so
  there is no `abi3t` wheel.
- **Tests.** Every `between` case of the shared fixture runs through real
  expressions, eager, lazy and streaming, in each unit that can hold its
  instants. `add` and `is_working` do the same when they arrive.

Rejected: **`map_batches` over `between_many`** as the only answer, because it
goes back through Python for every batch, though it needs no package and makes
a good recipe until then; **the plugin inside the `workclock` wheel**, which
puts a large Rust dependency into every install; **the plugin in this
repository**, because of the security notices above; and **writing the
interface by hand without `pyo3-polars`**, which means more `unsafe` code to
maintain.

### Retired if unused

The Polars package stays at 0.x, outside the 1.0 freeze. Six months after its
first release it is kept only if someone other than the maintainer has used
it in public: an issue, a pull request or a dependent project. Download counts
do not decide, because mirrors and CI inflate them. Retiring means a last
release that points to the recipe, then
[archiving the project on PyPI](https://docs.pypi.org/project-management/archiving-projects/):
nothing is yanked, and its repository is archived.

pandas support is part of `workclock` and follows its deprecation policy.

## Consequences

- An aware `Series` returns a `Series` where it returned a list. The list was
  never documented or typed, but the CHANGELOG records the change.
- `status_many`, the change methods and the business-day methods still read a
  `Series` as a sequence.
- Accepting this moves the Polars plugin in ROADMAP.md from 1.x to 0.6.
- The `polars` and `pyo3-polars` dependencies, the PyPI project and its first
  release each need the maintainer's approval.
- The plugin's repository has its own Dependabot, `cargo-deny` and licence
  settings, and states there which security notices wait for Polars. This
  repository's checks and Scorecard result do not depend on Polars.
- An engine change reaches the plugin only when it moves to a newer workclock
  release, so a problem between the two is found after that release.
- Polars publishes a minor release
  [about every two weeks and a major one about every six months](https://docs.pola.rs/development/versioning/),
  and its Rust crates are behind: 0.55.2, from August 2026, is the newest.
- To settle before its first release: the wheel size, and which stable Rust
  `polars` 0.55 needs.
