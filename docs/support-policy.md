# Support policy

One version number covers every package. This page says what workclock runs
on, when that changes, and what stays the same from 1.0. workclock is pre-1.0
and has one maintainer.

## Minimum versions

| Language | Minimum | CI tests | Released |
| --- | --- | --- | --- |
| Rust | 1.85 | 1.85 (core crate only), stable | crates.io |
| Python | CPython 3.11 | 3.11, 3.15, free-threaded 3.15 | PyPI |
| JavaScript | Node.js 22 | 22, 24, 26 | npm |
| C and C++ | C ABI 1 | C11 | GitHub releases |
| .NET | .NET 10 | 10 | NuGet |
| Java and Kotlin | JDK 25 | 25 | Maven Central |
| Ruby | Ruby 3.3 | 3.3, 4.0 | RubyGems |
| PHP ([workclock-php](https://github.com/Karthik-beta/workclock-php)) | PHP 8.3 | 8.3, 8.6 | not yet |
| Go ([workclock-go](https://github.com/Karthik-beta/workclock-go)) | Go 1.26 | 1.26, 1.27 | not yet |

No minimum browser or C compiler version is promised.

## Platforms

| Package | Ready-built for | Elsewhere |
| --- | --- | --- |
| Rust crate | source only; CI tests Linux, macOS and Windows | builds where Rust and jiff do |
| Python | Linux x86_64 and aarch64 (manylinux and musllinux), macOS x86_64 and arm64, Windows x64 | the sdist, which needs Rust |
| JavaScript | WebAssembly, for Node.js, bundlers and browsers | |
| C, C++, .NET, Java, Ruby, PHP, Go | Linux x86_64 and arm64 with glibc 2.35 or later, macOS 11 or later on arm64, Windows x64 with the Visual C++ runtime | build the C library from source; see each package's README |

## When a minimum rises

- Only in a minor or major release, never in a patch release. The CHANGELOG
  lists it under "Changed". This covers language versions, platforms and
  operating system floors.
- Rust: the new minimum is at least 12 months old, and an ADR records it
  ([ADR 0001](adr/0001-minimum-supported-rust-version.md)).
- Other languages: a version is dropped only after its vendor has ended
  support for it. Dropping it is not automatic, so a minimum can be older than
  what its vendor still fixes.
- A security fix that needs a newer version may break the two rules above. It
  is still released as a new minor.

## Versions and breaking changes

Releases follow [SemVer](https://semver.org/spec/v2.0.0.html). Before 1.0 a
minor release may break anything, and the CHANGELOG says what. From 1.0 only
a major release does.

Breaking:

- removing or renaming public API, or changing a signature, a type or a
  default;
- changing what [DESIGN.md](../DESIGN.md) says the answer is for an input;
- moving to an incompatible [jiff](https://docs.rs/jiff) release, because jiff
  types are in the Rust API ([ADR 0004](adr/0004-jiff-for-dates-times-and-zones.md));
- anything ruled out under [Fixed from 1.0](#fixed-from-10).

Not breaking:

- **A bug fix that changes answers** to match DESIGN.md. It may come in a patch
  release, listed under "Fixed".
- **Time zone data.** Governments change time zone rules, and answers follow
  them. This can happen in any release, or with no release when the system
  database is updated. The npm package uses the copy bundled in the release.
  The Python package uses the system copy, or its bundled one if there is
  none. The Rust crate and the native library use the system copy on Linux and
  macOS and a bundled one on Windows.
- A higher minimum version, as above.
- The text of error messages. Match on the error type or code.

## Deprecation

A deprecation is listed under "Deprecated" in the CHANGELOG, with what to use
instead, and marked in the code where the language has a way to.

- Before 1.0, deprecated API may go in any minor release. 1.0.0 removes what
  0.7 deprecates, all of it in Python
  ([ADR 0030](adr/0030-python-api-for-1-0.md)).
- From 1.0, it keeps working for the rest of that major version. It is removed
  only in a new major, after at least one minor release has carried the mark.

## Security fixes

[SECURITY.md](../SECURITY.md) says how to report and how fast to expect a fix.

- Before 1.0: the latest minor release only.
- From 1.0: the latest minor of the latest major. After a new major, the last
  minor of the one before it gets security fixes for 6 months.

## Fixed from 1.0

Until then these may change, listed in the CHANGELOG under "Changed"
([ADR 0020](adr/0020-schedule-format-and-c-abi.md)).

- **[C ABI](../spec/contract-v1.md) version 1.** No function is removed or
  renamed, and no signature or ownership rule changes. Functions may be added.
  Anything else needs ABI version 2 and a new major release.
- **[Schedule format](../spec/schedule-v1.md) version 1 and the C ABI
  requests.** What is accepted stays accepted, with the same meaning, and every
  1.x release reads it. Limits do not go down. Operations and optional members
  may be added in a minor release; older releases reject them. No new member
  is required.
- **Error codes.** A code is never renamed or reused, and a failure keeps its
  code unless the code contradicts the contract. New codes come only with new
  features.

CI compares the source with [`spec/baseline-v1.json`](../spec/baseline-v1.json)
and fails on a removal or a change.

## Other projects

- [jiff](https://github.com/BurntSushi/jiff#minimum-rust-version-policy) raises
  its minimum Rust only in minor releases, to a version at least a year old.
- [SPEC 0](https://scientific-python.org/specs/spec-0000/), which replaced
  [NEP 29](https://numpy.org/neps/nep-0029-deprecation_policy.html), drops a
  Python version 3 years after its release. workclock keeps one longer.
- Vendor schedules that "ended support" refers to:
  [Python](https://devguide.python.org/versions/),
  [Node.js](https://nodejs.org/en/about/previous-releases),
  [.NET](https://dotnet.microsoft.com/en-us/platform/support/policy/dotnet-core),
  [Java](https://adoptium.net/support),
  [Ruby](https://www.ruby-lang.org/en/downloads/branches/),
  [PHP](https://www.php.net/supported-versions.php) and
  [Go](https://go.dev/doc/devel/release).
