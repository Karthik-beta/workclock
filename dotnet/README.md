# workclock for .NET

A .NET 8 binding of the workclock [C ABI](../spec/contract-v1.md). It is not
published to NuGet. Build the native library from the repository root and keep
it where .NET can load it (next to your application, for example):

```sh
cargo build -p workclock-ffi --locked --release
```

```csharp
using Workclock;

using var schedule = Schedule.FromJson("""
    {"spec":1,"schedule":{"type":"rules","zone":"Europe/London","workdays":[
      {"start":"09:00","end":"17:00","days":["mon","tue","wed","thu","fri"]}]}}
    """);

var due = schedule.Add(DateTimeOffset.UtcNow, TimeSpan.FromHours(4));
```

Schedules are built from [schedule format v1](../spec/schedule-v1.md)
documents, including combined schedules. `HolidayRules.Expand` takes one
recurring holiday group. Errors are subclasses of `WorkclockException`, one for
each ABI error code. A `Schedule` can be shared between threads.

## Precision and range

- Returned instants are in UTC, whatever the offset of the input.
- `Between` truncates toward zero to whole seconds.
- `Add` and `Sub` accept whole seconds only and throw `ArgumentException`
  otherwise.
- `DateTimeOffset` has 100 ns resolution. A result that is finer, which needs
  schedule times with more than seven fraction digits, throws
  `OutOfRangeException` instead of being rounded. So does a result before
  year 1.

## Test

The test program reads pairs of conformance stream and transcript paths.
It loads the debug build of the library from `target/debug`.

```sh
cargo build -p workclock-ffi --locked
python3 tests/fixtures/conformance.py flatten target/conformance
dotnet run --project dotnet/Workclock.Tests -- \
  target/conformance/workclock-conformance.jsonl target/conformance/dotnet.jsonl
python3 tests/fixtures/conformance.py check \
  target/conformance/workclock-conformance.jsonl target/conformance/dotnet.jsonl
```
