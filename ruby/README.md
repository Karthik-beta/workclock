# workclock for Ruby

A Ruby 3.3+ binding of the workclock [C ABI](https://github.com/Karthik-beta/workclock/blob/main/spec/contract-v1.md), using
Fiddle. It is on RubyGems from version 0.6.0:

```sh
gem install workclock
```

Each platform gem carries the native library for `x86_64-linux-gnu`,
`aarch64-linux-gnu` (glibc 2.35 or later), `arm64-darwin` or `x64-mingw-ucrt`
(needs the Visual C++ runtime). On other platforms, or when you use a checkout,
build the library from the repository root and point `WORKCLOCK_LIBRARY` at it:

```sh
cargo build -p workclock-ffi --locked --release
export WORKCLOCK_LIBRARY="$PWD/target/release/libworkclock_ffi.so" # .dylib on macOS, workclock_ffi.dll on Windows
```

```ruby
require "workclock"

schedule = Workclock::Schedule.from_json(<<~JSON)
  {"spec":1,"schedule":{"type":"rules","zone":"Europe/London","workdays":[
    {"start":"09:00","end":"17:00","days":["mon","tue","wed","thu","fri"]}]}}
JSON
due = schedule.add(Time.now, 4 * 3600)
schedule.close
```

Schedules are built from [schedule format v1](https://github.com/Karthik-beta/workclock/blob/main/spec/schedule-v1.md)
documents, including combined schedules. `Workclock::HolidayRules.expand`
takes one recurring holiday group, whose `years` is an inclusive `[first, last]`
pair and not a list of years. Errors are subclasses of
`Workclock::Error`, one for each ABI error code. A `Schedule` can be shared
between threads. `close` frees it, or the garbage collector does; using a
closed schedule raises `IOError`.

## Precision and range

- Instants are `Time`s and dates are `Date`s. Returned instants are in UTC.
- Durations are seconds. `between` returns a `Rational`, so that fractions of a
  second are exact; call `to_i` for whole seconds or `to_f` for a `Float`. `add`
  and `sub` take an `Integer` or a `Rational`, such as `3/2r` or `"1.5".to_r`.
- A `Float` duration raises `ArgumentError`, and so does a `Time` or `Rational`
  finer than a nanosecond, such as a `Time` made from a `Float`. Nothing is
  rounded.
- An instant outside `-9999-01-02 01:59:59 UTC` to
  `9999-12-30 22:00:00.999999999 UTC` raises `Workclock::Error::OutOfRange`.
- A cutoff is an `"HH:MM[:SS]"` string.

## Test

The test script reads pairs of conformance stream and transcript paths.
It loads the debug build of the library from `target/debug`.

```sh
cargo build -p workclock-ffi --locked
python3 tests/fixtures/conformance.py flatten target/conformance
ruby ruby/test/test.rb \
  target/conformance/workclock-conformance.jsonl target/conformance/ruby.jsonl
python3 tests/fixtures/conformance.py check \
  target/conformance/workclock-conformance.jsonl target/conformance/ruby.jsonl
```

## Package

`gem build` takes the native library from the archives that
`.github/workflows/c-package.yml` builds and never compiles it. From `ruby/`,
copy the repository's `LICENSE` here and each platform's library and its two
`LICENSE-*` files to `native/<platform>/`, then build one gem per platform:

```sh
WORKCLOCK_PLATFORM=x86_64-linux-gnu gem build workclock.gemspec
```

The version in `workclock.gemspec` must match the workspace version in
`Cargo.toml`, in RubyGems' spelling (`0.5.0-rc.2` is `0.5.0.rc.2`). CI runs the
same tests against the installed gem on all four platforms, with
`WORKCLOCK_INSTALLED=1`.
