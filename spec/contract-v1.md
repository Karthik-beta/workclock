# C ABI v1

The `workclock-ffi` crate exposes the workclock engine to C and other FFI
callers. It accepts UTF-8 [schedule documents](schedule-v1.md) and requests,
and returns compact JSON. Schedule handles can be reused across requests.
The [schedule and operation semantics](../DESIGN.md) are shared with the
other bindings. The ABI and its JSON contract freeze at 1.0, as described in
[ADR 0020](../docs/adr/0020-schedule-format-and-c-abi.md).

## Build from source

From the repository root, build the static and shared libraries and generate
the C header with [cbindgen](https://github.com/mozilla/cbindgen/tree/v0.29.4).

```sh
cargo install --locked cbindgen@0.29.4
cargo build -p workclock-ffi --locked --release
cbindgen --config crates/workclock-ffi/cbindgen.toml --crate workclock-ffi --output target/workclock.h
```

Include `target/workclock.h` and link the `workclock_ffi` library in
`target/release/`. The shared library uses the platform's native format.
For static linking, `cargo rustc -p workclock-ffi --locked --release --lib
--crate-type staticlib -- --print native-static-libs` lists additional native
libraries to link. The [C client](../crates/workclock-ffi/tests/client.c) shows
the call sequence and runs against both forms on Linux in CI.

The `C package` workflow packs the header, both libraries and a pkg-config file
into one archive per platform and keeps them as workflow artifacts. They are
not part of a release yet; see
[ADR 0024](../docs/adr/0024-language-packages.md).

## Entry points

| Call | Arguments and result |
| --- | --- |
| `uint32_t workclock_abi_version(void)` | Returns `1`. Check it when loading the library. |
| `char *workclock_schedule_new(const uint8_t *data, size_t len, WorkclockSchedule **out)` | Builds a schedule document. Success writes an owned handle to `*out` and returns `{"built":true}`. Failure clears `*out` whenever `out` is non-null. |
| `char *workclock_call(const WorkclockSchedule *handle, const uint8_t *data, size_t len)` | Evaluates one request. Pass a live handle for schedule operations and `NULL` for `expand_holidays`. |
| `void workclock_schedule_free(WorkclockSchedule *handle)` | Frees a handle. `NULL` is accepted. |
| `void workclock_buffer_free(char *buffer)` | Frees a JSON result, including an error response. `NULL` is accepted. |

### Ownership and safety

- Pass the exact input length in bytes, excluding any terminator. A non-null
  input must be readable for that length in one allocation and remain unchanged
  until the call returns. Zero input bytes are invalid JSON. Each JSON input
  has a 65,536-byte limit, checked before reading it.
- Pass an aligned, writable output slot for `workclock_schedule_new` that
  does not overlap the input. Free any previous handle before reusing its slot.
  The library retains neither the slot nor the input bytes.
- A handle is opaque and immutable. Multiple threads may call
  `workclock_call` on the same handle. The owner waits for all calls to finish
  before freeing it. Each handle must be freed exactly once.
- Each non-null JSON result is an independent, NUL-terminated UTF-8 buffer.
  Read or copy it, then return the original pointer and the unchanged bytes
  exactly once to `workclock_buffer_free` from the same library instance.
  Buffers may outlive their handles, and all owned objects must be freed
  before unloading the library.
- Callers must provide valid pointers. The ABI can check nulls and lengths.
  Invalid pointers, aliasing with the output slot, concurrent mutation, and use
  after free are outside the contract and can cause undefined behavior.

## Requests

For example, `{"op":"add","input":{"t":"2026-01-09T16:00:00Z","seconds":7200}}`
adds 7,200 working seconds. The request and `input` must be JSON objects.
Unknown or repeated members and unknown operations are errors. Object member
order is insignificant.

Instants use RFC 3339 with seconds and an explicit `Z` or `±HH:MM` offset.
Fractions may have one to nine decimal digits. The ABI uses `-YYYYYY` for
negative years and rejects leap-second notation. Returned instants use UTC
with `Z` and retain subsecond precision. Dates and wall-clock times use the
[schedule format's syntax](schedule-v1.md#rule-schedules). Every number is a
signed 64-bit integer with no fraction or exponent. Periods are `[start,end]`
pairs of instants. A missing change is JSON `null`.

Instants run from `-009999-01-02T01:59:59Z` to
`9999-12-30T22:00:00.999999999Z`. An input outside them is an `invalid_value`,
a result outside them is `out_of_range`.

### Durations

A duration is two members, `seconds` and `nanoseconds`, and its length is their
exact sum, `seconds` + `nanoseconds` / 1,000,000,000.

- `nanoseconds` runs from −999,999,999 to 999,999,999.
- The two never have opposite signs. −1.5 s is `"seconds":-1` with
  `"nanoseconds":-500000000`, and −0.5 s is `"seconds":0` with
  `"nanoseconds":-500000000`.
- In the input of `add` and `sub`, `seconds` is required and `nanoseconds` is
  optional, with 0 as the default. A value outside the range or with the
  opposite sign is an `invalid_value`.
- In the result of `between`, `seconds` is always present. `nanoseconds` is
  present only when it is not 0, so read a missing member as 0. A caller that
  reads only `seconds` gets the duration truncated toward zero.

Nothing is rounded. The members of a `between` result are valid in `add` and
`sub`, and the results for adjacent ranges add up to the result for the whole
range.

| Operation | Members of `input` | Result object |
| --- | --- | --- |
| `between` | Instants `a`, `b` | `{"seconds": number}`, with `"nanoseconds": number` for a fraction of a second |
| `add`, `sub` | Instant `t`, `seconds`, optional `nanoseconds` | `{"instant": instant}` |
| `is_working` | Instant `t` | `{"working": boolean}` |
| `status` | Instant `t` | `{"status":{"is_open": boolean,"change": instant or null}}` |
| `next_period`, `previous_period` | Instant `t` | `{"period": period}` |
| `next_change`, `previous_change` | Instant `t` | `{"change": instant or null}` |
| `periods` | Instants `a`, `b` | `{"periods": [period, …]}` |
| `hours_on` | Calendar `date` | `{"periods": [period, …]}` |
| `is_business_day` | Calendar `date` | `{"business_day": boolean}` |
| `business_days` | Calendar dates `a`, `b` | `{"count": number}` |
| `add_business_days` | Calendar `date`, day count `n`, optional `roll` | `{"date": date}` |
| `business_date_of` | Instant `t`, optional wall-clock `cutoff` | `{"date": date}` |
| `expand_holidays` | A [recurring holiday group](schedule-v1.md#recurring-holiday-groups) with `years`, `holidays`, optional `observed` and optional `weekend`. Omit `zone` or pass `null`. | `{"dates": [date, …]}` in ascending order |

`roll` defaults to `following` and also accepts `preceding`,
`modified_following` and `modified_preceding`. Omit `cutoff` or use `null`
for no cutoff. `hours_on` through `business_date_of` require a rule schedule.
`periods` returns a limit error when the result would exceed 8,192 periods.
In `expand_holidays`, as in a document, `years` is an inclusive `[first, last]`
pair and not a list of years. Holiday expansion applies the same rules, year
and candidate-date limits as a document with a single recurring holiday group.

Each request may also do a fixed amount of work: 16,777,216 units, where a unit
is about one workday or break rule read on one local date. A week that repeats
the week before costs one unit per rule, and `add`, `sub` and `between` skip
whole 400-year cycles where they can. A request that needs more returns
`limit_exceeded`, whatever part of an answer it had found. The count depends
only on the schedule and the request, so the same request gives the same
answer on every machine that has the same time zone data. A limited call does
not affect other calls on the handle.

The limit is per request, and it is not a time limit. Building a schedule and
`expand_holidays` are not counted; the document limits bound them. The ABI has
no cancellation. Hosts that accept untrusted requests should still cap ranges,
durations, business-day counts and the number of requests. The Rust, Python and
JavaScript packages have no work limit.

## Errors

An ordinary failure returns `{"error":"code"}` in an owned JSON buffer.
Use the code for programmatic handling. Treat a null result pointer as an
internal failure. Schedule construction and request evaluation catch unwinding
Rust panics and return null. An aborting panic or allocation failure can still
terminate the host.

| Code | Meaning |
| --- | --- |
| `invalid_argument` | A required pointer is null, or `expand_holidays` received a handle. |
| `invalid_json` | Invalid UTF-8, malformed JSON or a document/request with the wrong shape, field names, field types or operation name. |
| `unsupported_version` | The schedule document's `spec` is an integer other than `1`. |
| `invalid_value` | A value failed semantic validation, for example an invalid instant, cutoff, calendar date or reversed holiday range. |
| `limit_exceeded` | A byte, schedule, holiday or period count limit was exceeded, or the request needs more work than one call may do. |
| `unsupported_operation` | The operation requires a rule schedule and received a combined schedule. |
| `unknown_zone` | The host time zone database does not recognize the specified zone. |
| `invalid_holiday_rule` | The engine rejected a recurring holiday rule or observation weekend. |
| `no_working_time` | The schedule has no working time or the search found none within its bound. |
| `out_of_range` | The engine cannot represent the result. |
| `internal_error` | The engine returned an unclassified error. |

## Conformance replay

A [C program](../crates/workclock-ffi/tests/replay.c) replays every fixed case
of the [shared conformance stream](../tests/fixtures/conformance.md) against
both library forms in CI. The nightly conformance run loads the Linux shared
library from Python and calls the C ABI for every fixed and generated case.
The checker compares the canonical C ABI transcript byte for byte alongside
the Rust, Python and JavaScript transcripts. The C client separately exercises
the generated header, ownership rules and selected operation results against
both the shared and static libraries.
