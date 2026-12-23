# workclock for Ruby

A Ruby 3.3+ binding of the workclock [C ABI](../spec/contract-v1.md), using
Fiddle. It is not published to RubyGems. Build the native library from the
repository root and point `WORKCLOCK_LIBRARY` at it, unless the system loader
can already find it:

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

Schedules are built from [schedule format v1](../spec/schedule-v1.md)
documents, including combined schedules. `Workclock::HolidayRules.expand`
takes one recurring holiday group. Errors are subclasses of
`Workclock::Error`, one for each ABI error code. A `Schedule` can be shared
between threads. `close` frees it, or the garbage collector does; using a
closed schedule raises `IOError`.

## Precision and range

- Instants are `Time`s, dates are `Date`s and durations are whole `Integer`
  seconds. Returned instants are in UTC.
- `between` truncates toward zero to whole seconds.
- A `Time` finer than a nanosecond, such as one made from a `Float`, raises
  `Workclock::Error::OutOfRange` instead of being rounded.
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
