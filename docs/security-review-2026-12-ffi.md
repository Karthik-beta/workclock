<!-- SPDX-FileCopyrightText: 2026 Karthik P -->
<!-- SPDX-License-Identifier: MIT -->

# Security review, December 2026 (JSON and C ABI)

Source review on 2026-12-18 for [#313][review], against
[SECURITY.md](../SECURITY.md#what-to-expect), the [assurance case](assurance-case.md)
and [ADR 0020](adr/0020-schedule-format-and-c-abi.md). The reviewed revisions
are [#349 at `cff57b8`][abi-revision] and its parser base
[#347 at `ae26625`][parser-revision]. The review inspected code, tests and
workflow definitions and read hosted check status. It ran no builds,
tests or workload measurements.

## Scope

- Schedule JSON, JSON Schema, request JSON and error mapping in
  [`workclock-ffi`](../crates/workclock-ffi), and the engine code reached by
  those inputs for zone lookup, holiday expansion and time or date searches.
- The five C entry points, the [ownership contract](../spec/contract-v1.md#ownership-and-safety),
  and the C, Miri, AddressSanitizer and fuzz coverage for the two changes.
- The public OpenSSF answers affected by these changes. Release artifacts,
  deployment and repository or registry settings were outside this source review.

## Findings

1. **Medium: query work can grow independently of response size (CWE-400).**
   The request dispatcher caps `periods` at 8,192 returned intervals and
   reads at most one extra interval to detect overflow. The engine may
   scan many chunks before the iterator yields an interval or reports
   exhaustion. Scalar results from `between`, `add`, `sub` and the
   business-day walks can also require work across a wide range. Calls
   that search for a change or period use an engine bound that can grow
   with the holiday and special dates in the schedule. These bounds make
   the work finite. The ABI supplies no per-call work budget or
   cancellation, so a synchronous call can occupy a worker in a host that
   accepts untrusted JSON. The contract already calls for host-side range and
   amount limits. Review those limits for search operations as well.
   [Request dispatch](../crates/workclock-ffi/src/request.rs#L163-L223),
   [period iteration](../crates/workclock/src/search.rs#L350-L383),
   [combined search bound](../crates/workclock/src/combined.rs#L422-L445),
   [business-day walks](../crates/workclock/src/schedule.rs#L566-L666).
2. **Construction and expansion have explicit input budgets.** Both ABI
   JSON entry points check the 65,536-byte cap before borrowing input. The
   decoders require JSON objects and use typed fields and enums, with
   unknown and repeated member checks. The parser applies shared limits of
   31 nodes, eight tree levels, 128 rules and 8,192 date entries after JSON
   decoding. It charges an inclusive holiday range before materializing
   dates, and charges recurring candidates for the requested years plus
   two adjacent years before expanding them. Each group spans at most
   128 years. The JSON decoder can allocate before those semantic limits
   are checked. The byte cap applies to that earlier phase. Dates,
   times and instants receive semantic checks, and zone names are
   resolved through jiff's time zone database. The schema describes the
   wire shape and local constraints. The Rust parser checks original bytes
   and aggregate limits.
   [Schedule entry point](../crates/workclock-ffi/src/lib.rs#L92-L105),
   [decode and construction](../crates/workclock-ffi/src/document.rs#L17-L64),
   [budgets and expansion](../crates/workclock-ffi/src/document.rs#L174-L407),
   [request decoder](../crates/workclock-ffi/src/request.rs#L138-L150),
   [instant validation](../crates/workclock-ffi/src/request.rs#L243-L264),
   [zone lookup](../crates/workclock/src/schedule.rs#L1002-L1006).
3. **Ownership follows the documented C caller contract.** Construction
   clears the writable output slot and transfers the boxed schedule only
   after the success response is ready. Calls borrow the input and a live
   immutable handle for the duration of the call. The result has its own
   allocation, and its dedicated free function reconstructs the original
   `CString`. The matching schedule free reconstructs the original
   `Box`. The caller is responsible for valid initialized memory,
   alignment and aliasing, keeping handles alive until all calls return,
   and returning each original allocation once to the same library
   instance. The source review found no ownership defect for callers
   meeting these obligations. The constructor and request path catch
   Rust unwinds and return null. An aborting panic or allocation failure
   can still terminate the host.
   [ABI implementation](../crates/workclock-ffi/src/abi.rs#L23-L129),
   [Rust slice safety](https://doc.rust-lang.org/std/slice/fn.from_raw_parts.html#safety),
   [Rust CString ownership](https://doc.rust-lang.org/std/ffi/struct.CString.html#method.from_raw),
   [Rust panic handling](https://doc.rust-lang.org/std/panic/fn.catch_unwind.html#notes).
4. **Low: request fuzz coverage stops short of the combined-schedule
   dispatcher.** `schedule_build` feeds arbitrary bytes to the schedule
   parser and separately exercises structured Rust construction.
   `ffi_requests` dispatches against one fixed rule schedule and a null
   handle. The C client exercises selected combination cases. This leaves
   arbitrary requests against combined schedules outside the
   current request target.
   [Construction target](../fuzz/fuzz_targets/schedule_build.rs),
   [Request target at the reviewed revision](https://github.com/Karthik-beta/workclock/blob/cff57b889ecfc20ec219baab6ec4d5fd4157c9d8/fuzz/fuzz_targets/ffi_requests.rs),
   [C client](../crates/workclock-ffi/tests/client.c).

## Statements corrected

The assurance case now describes JSON decoding and native callers as
distinct trust boundaries. It distinguishes validation and result-size limits
from execution cost, narrows the panic containment claim to the implemented
path, and records the scope and status of hosted FFI checks.

## Follow-up

- **Availability and fuzz coverage.** [#313][review] tracks findings 1
  and 4 for release recheck. [The follow-up to #349](https://github.com/Karthik-beta/workclock/commit/c10ffc0933abb8b6f8321e9749c52ce0addfd089)
  adds a combined schedule to the request fuzzer and documents host limits
  for ranges, amounts and searches. The expanded target passed its
  [CI fuzz job][rc-fuzz] on `d783c1c`. The ABI still has no per-call work
  budget. Reassess the need for one before release. No latency or memory
  threshold was measured for this review.
- **Shared-handle test.** CodeQL flagged a possible invalid pointer read in
  the Rust concurrency test. [The test change](https://github.com/Karthik-beta/workclock/commit/9f08acad3e17a7a5ac01473afd97f16532dd2cc3)
  confines the non-null sentinel to error cases. The success case starts
  with null and requires a schedule before spawning readers. On `d783c1c`,
  [CodeQL][rc-codeql] completed successfully and [`ffi-miri`][rc-miri] passed
  the revised test.
- **Hosted checks.** On 2026-12-18, the parser tests and fuzz job on
  [#347][parser-ci] and the Rust tests, `ffi-c`, `ffi-miri`, `ffi-asan`
  and fuzz job on [#349][abi-ci] were pending; both runs were later
  cancelled. On 2026-12-20, [CI on `main`][rc-ci] at `d783c1c`, the commit
  tagged v0.5.0-rc.1, passed the Rust tests on Linux, macOS and Windows,
  `ffi-c`, `ffi-miri`, `ffi-asan` and the four fuzz targets. The run as a
  whole failed on a website link check. The C link and sanitizer
  jobs are configured for Linux. Verify any other C targets
  before claiming C coverage on those platforms.
- **Fuzz integration.** Since the original review, [#337][fuzz-pr] added
  corpus reuse and a [shared runner](../fuzz/run.sh) with a 10-second
  input timeout and a 2,048 MB RSS limit. For [#304][fuzz-issue], verify
  both new targets on the integrated candidate and record the required
  CPU hours and coverage plateau in the [release log](../fuzz/README.md#release-evidence).
- **Conformance.** [#292][abi-issue] and [#296][conformance] remain
  open. The representative C client supplies smoke coverage. Full C
  JSON Lines replay and byte comparison with Rust, Python and JavaScript
  remain open. [#348][conformance-pr] adds the other three replayers.
- **OpenSSF Best Practices.** On 2026-12-18, the public project record
  reported Silver. Its `dynamic_analysis_unsafe` answer was N/A and
  cited the absence of C or C++ code. Reassess it for the unsafe ABI and
  C client, and cite successful candidate Miri and ASan runs when
  available. Recheck `dynamic_analysis_enable_assertions` against the
  assertion-enabled C client and other verified analysis, and update the
  `input_validation`, `assurance_case` and `security_review` evidence
  once the candidate documentation is published. External answers
  were read and remain pending release recheck.
  [Public project record][badge], [OpenSSF criteria][criteria].

**Update, 2026-12-27.** The full conformance stream is now replayed through
the C ABI and compared byte for byte with Rust, Python and JavaScript in CI
([#359](https://github.com/Karthik-beta/workclock/pull/359)). Finding 1 is
addressed: a request that passes a fixed amount of work now returns
`limit_exceeded`, in every operation that walks a range or searches
([ADR 0027](adr/0027-work-budget-per-call.md)). Hosts still need their own
limits on the number of requests, and on untrusted input to the Rust, Python
and JavaScript APIs, which have no work limit. The public OpenSSF answers have
not been rechecked.

AI assistance was used for source review, evidence gathering and drafting.
Maintainer review is pending.

[rc-ci]: https://github.com/Karthik-beta/workclock/actions/runs/50599860270
[rc-fuzz]: https://github.com/Karthik-beta/workclock/actions/runs/50599860270/job/156132155101
[rc-miri]: https://github.com/Karthik-beta/workclock/actions/runs/50599860270/job/156132086702
[rc-codeql]: https://github.com/Karthik-beta/workclock/actions/runs/50599860195
[review]: https://github.com/Karthik-beta/workclock/issues/313
[abi-revision]: https://github.com/Karthik-beta/workclock/tree/cff57b889ecfc20ec219baab6ec4d5fd4157c9d8
[parser-revision]: https://github.com/Karthik-beta/workclock/tree/ae2662504a2667757b7054a4f19ce16b6e99eec4
[parser-ci]: https://github.com/Karthik-beta/workclock/actions/runs/50229389504
[abi-ci]: https://github.com/Karthik-beta/workclock/actions/runs/50230101784
[fuzz-issue]: https://github.com/Karthik-beta/workclock/issues/304
[fuzz-pr]: https://github.com/Karthik-beta/workclock/pull/337
[abi-issue]: https://github.com/Karthik-beta/workclock/issues/292
[conformance]: https://github.com/Karthik-beta/workclock/issues/296
[conformance-pr]: https://github.com/Karthik-beta/workclock/pull/348
[badge]: https://www.bestpractices.dev/projects/17767.json
[criteria]: https://www.bestpractices.dev/en/criteria
