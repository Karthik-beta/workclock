# workclock for .NET

A .NET 10 binding of the workclock [C ABI](https://github.com/Karthik-beta/workclock/blob/main/spec/contract-v1.md). It is
on NuGet from version 0.6.0:

```sh
dotnet add package Workclock
```

The NuGet package carries the native library for `linux-x64`, `linux-arm64`
(glibc 2.35 or later), `osx-arm64` and `win-x64` (needs the Visual C++ runtime).
On other platforms, or when you reference the project instead of the package,
build the library from the repository root and keep it where .NET can load it
(next to your application, for example):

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

Schedules are built from [schedule format v1](https://github.com/Karthik-beta/workclock/blob/main/spec/schedule-v1.md)
documents, including combined schedules. `HolidayRules.Expand` takes one
recurring holiday group, whose `years` is an inclusive `[first, last]` pair and
not a list of years. Errors are subclasses of `WorkclockException`, one for
each ABI error code. A `Schedule` can be shared between threads.

## Precision and range

- Returned instants are in UTC, whatever the offset of the input.
- Instants are `DateTimeOffset`s. A `DateTime` of kind `Utc` or `Local` works
  too. One of kind `Unspecified` throws `ArgumentException`, because converting
  it would use the time zone of the machine.
- `DateTimeOffset` and `TimeSpan` have 100 ns resolution, and durations keep all
  of it. A result that is finer, which needs schedule times with more than seven
  fraction digits, throws `OutOfRangeException` instead of being rounded. So do
  a result before year 1 and an instant after `9999-12-30T22:00:00.9999999Z`.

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

## Package

`dotnet pack` takes the native libraries from the archives that
`.github/workflows/c-package.yml` builds and never compiles them. Unpack all four
into one directory and pass its absolute path:

```sh
dotnet pack dotnet/Workclock/Workclock.csproj -p:NativeDirectory=/path/to/archives
```

The version in `Workclock.csproj` must match the workspace version in
`Cargo.toml`. CI runs the same tests against the packed package on all four
platforms, through `Workclock.Consumer`.
