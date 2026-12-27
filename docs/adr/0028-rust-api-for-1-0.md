# 0028. The Rust API for 1.0

- Status: Accepted
- Date: 2026-12-27

## Context

1.0 freezes the public API of the `workclock` crate: from then on a breaking
change needs 2.0. The 1.x releases plan an SLA clock, `explain`, more schedule
algebra and more kinds of rules and holidays ([ROADMAP](../../ROADMAP.md)).
Each has to fit as an addition.

Every public item was checked against the
[Rust API Guidelines](https://rust-lang.github.io/api-guidelines/checklist.html)
and [Cargo's SemVer rules](https://doc.rust-lang.org/cargo/reference/semver.html).
Most of the API can grow already: every struct has private fields, `Error`,
`Rule`, `Roll` and `Observed` are `#[non_exhaustive]`, options are builder
methods rather than constructor arguments, and every public type is `Send`,
`Sync`, `Clone` and `Debug`.

## Decision

Two breaking changes in 0.7:

| Item | Problem | Change | Who it breaks, and how they migrate |
|---|---|---|---|
| `RecurringHoliday` | It is `Copy`, so it can never hold a `String`. `explain` is meant to say which holiday closes an instant, which needs a name. | Remove `Copy`; keep `Clone`. | Code that uses a value after moving it: call `.clone()`. |
| `Error::UnknownZone`, `Error::InvalidHolidayRule` | Their fields are fixed, so an error cannot later say which rule caused it. `#[non_exhaustive]` on the enum covers new variants, not new fields. | Mark both variants `#[non_exhaustive]`. | Patterns that name the fields: add `..`. Code that constructs these variants, such as test doubles, can no longer do so: return an error of its own, or get one from `build` or `RecurringHoliday::fixed`. |

Two additions that break nobody:

- The assertion in `lib.rs` that every public type is `Send` and `Sync` also
  covers `Unpin`, `UnwindSafe` and `RefUnwindSafe`. Losing one of those by
  adding a private field is a breaking change that no signature shows.
- The documentation of `Error` says that messages are not part of the API.

### jiff

`Timestamp`, `SignedDuration`, `civil::Date`, `civil::Time` and
`civil::Weekday` stay in the signatures, and `ZonedDateTime` is accepted
through `Into<Timestamp>`. So a workclock release that moves to jiff 2 is a
breaking change and needs workclock 2.0. Raising the minimum jiff 1.x version is
not one.

That is acceptable because jiff 1.0 is stable and
[commits to 1.x indefinitely](https://github.com/BurntSushi/jiff/blob/master/CHANGELOG.md).
Own types for instants and dates would remove the coupling, but every caller
would convert at each call, and the types would repeat jiff's. If jiff 2 comes,
workclock 1.x stays on jiff 1, and both jiff versions can be in one program.

`pub use jiff` is not added. It would help a program that uses two jiff
versions, and it can be added in any 1.x release.

### The snapshot

`crates/workclock/public-api.txt` lists the public API: declarations, derives,
attributes, fields, variants, methods, trait implementations, Cargo features
and dependencies. `.github/scripts/public_api.py check` compares it with the
source on every pull request, so a change to the API is a change to a file that
is reviewed.

The script reads the source with Python's standard library and builds nothing.
It does not expand macros, resolve paths or infer auto traits. It stops with an
error at a public module, a public trait and a glob or renamed re-export, which
the crate does not have.

It does not replace `cargo-semver-checks`, which decides whether a change is
breaking. That job is advisory now and becomes required for 1.0.

[cargo-public-api](https://github.com/cargo-public-api/cargo-public-api) is more
exact, because it reads rustdoc's JSON. It needs nightly Rust, a version of the
tool that matches that nightly, and a build of jiff. It is the replacement if
the crate gains what the script cannot read.

## Looked at and left alone

- **`Status` is exhaustive.** An instant is either open or closed, and a `match`
  without a wildcard arm is the point of the type. A paused SLA is a state of
  the SLA, not of the schedule. Its variants are not `#[non_exhaustive]` either,
  so callers can write `Status::Closed { opens_at: None }` in their tests.
- **`Error::NoWorkingTime` and `Error::OutOfRange`** can never gain fields.
  Callers compare results with them, and a new cause can be a new variant.
- **`Error` has no `source()`.** The jiff error behind an unknown zone adds
  nothing to the zone name, and `Error` is `Eq` and `Hash`, which `jiff::Error`
  is not. A cause worth reporting can be added as a field.
- **`Copy` on `Status`, `Roll`, `Observed` and `Weekdays`.** What they may gain,
  such as an offset for each weekday, is `Copy` too.
- **`Range<Timestamp>` for periods.** It cannot carry the rule behind a period,
  but `explain` can return its own type. A `Period` type would cost every caller
  the familiar `start..end`.
- **Infallible queries.** `between`, `is_working`, `status`, `next_change`,
  `periods` and `business_days` cannot report an error. A strict mode for dates
  past the holiday data needs new methods, or a check before the call.
- **`HolidayRules::expand` is infallible,** so a holiday kind whose table covers
  only some years needs a `try_expand`.
- **Argument types.** `impl Into<Timestamp>`, `impl Into<Rule>`,
  `impl Into<CombinedSchedule>` and `impl IntoIterator` accept new types as
  conversions are added. `days: Weekdays` stays concrete because callers pass
  `.collect()`, whose type is inferred from it.
- **Setters named after their field,** such as `time_zone`, leave no room for a
  getter of that name on the rule types. A getter would need another name, such
  as `zone_name`.
- **Names.** `minus`, `Break` and `Observed::None` match DESIGN.md and the other
  languages closely enough that a rename is not worth its cost.
- **Missing traits and conversions.** `PartialEq` for `Schedule`,
  `DoubleEndedIterator` for `Periods`, `Extend` for `ScheduleBuilder`, `|` for
  `Weekdays` and serde behind a feature can all be added in 1.x. `Ord` has no
  meaning for these types.
- **No Cargo features.** jiff's default features are always on. Moving them
  behind a feature of this crate after 1.0 would break users who set
  `default-features = false`. Nobody has asked for that choice.

## Consequences

- An SLA clock, `explain` with rule and holiday names, new rules, new holiday
  kinds and new algebra can be 1.x releases.
- A pull request that changes the API also changes `public-api.txt`.
- The Python binding no longer constructs `Error::UnknownZone`; its errors and
  messages are the same.
- Python, JavaScript and the C ABI keep their APIs.
