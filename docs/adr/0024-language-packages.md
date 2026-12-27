# 0024. Language packages on the C ABI

- Status: Proposed
- Date: 2026-12-23

## Context

The [roadmap](../../ROADMAP.md) puts workclock in C, C++, .NET, Java, Kotlin,
Ruby, PHP and Go in 0.6.0. Each package wraps the C ABI
([ADR 0020](0020-schedule-format-and-c-abi.md),
[contract](../../spec/contract-v1.md)). They need one answer to how the
native library is built, where the code lives, how a release reaches each
registry, and how a package shows that it agrees with the engine.

## Decision

### Native library

One workflow builds the library once per platform, and every package takes
its copy from those archives instead of compiling its own.

| Platform | Rust target | Built on | Runs on |
| --- | --- | --- | --- |
| Linux x86_64 | `x86_64-unknown-linux-gnu` | `ubuntu-22.04` | glibc 2.35 or later |
| Linux arm64 | `aarch64-unknown-linux-gnu` | `ubuntu-22.04-arm` | glibc 2.35 or later |
| macOS arm64 | `aarch64-apple-darwin` | `macos-latest` | macOS 11 or later, Rust's default for this target |
| Windows x86_64 | `x86_64-pc-windows-msvc` | `windows-latest` | needs the Visual C++ runtime |

The build image sets the glibc floor, so Linux builds use the oldest Ubuntu
image GitHub [offers](https://github.com/actions/runner-images#available-images).
When GitHub removes it, the floor rises or the build moves to a container. Alpine
and other musl systems, Intel Macs and Windows on Arm are not covered in
0.6.0.

### C and C++ archive

`.github/workflows/c-package.yml` builds
`workclock-c-<version>-<target>.tar.gz`:

```text
LICENSE
LICENSE-THIRD-PARTY.txt        notices of the Rust crates linked in
LICENSE-RUST-STD.html          notices of the Rust standard library
include/workclock.h
lib/pkgconfig/workclock.pc
lib/libworkclock_ffi.a         Linux and macOS, static
lib/libworkclock_ffi.so        Linux, shared (.dylib on macOS)
lib/workclock_ffi_static.lib   Windows, static
lib/workclock_ffi.lib          Windows, import library for the DLL
bin/workclock_ffi.dll          Windows, shared
```

- `.github/scripts/licenses.py` collects the crates' license files for each
  target and fails if a crate has none.
- The header comes from the existing cbindgen configuration.
- `workclock.pc` finds its prefix from its own location, so the archive works
  wherever it is unpacked. Its `Libs.private` line is the list of system
  libraries that rustc reports for static linking.
- On each platform the workflow unpacks the archive, deletes the build tree,
  then compiles and runs `crates/workclock-ffi/tests/client.c` against the
  shared and the static library. Linux and macOS go through pkg-config.
  Windows passes the paths to `cl` and reads only `Libs.private` from the
  pkg-config file, so pkg-config itself is untested there.

### Repository layout

| Package | Source | Registry |
| --- | --- | --- |
| C, C++ | `crates/workclock-ffi/` | GitHub Releases |
| .NET | `dotnet/` | NuGet |
| Java, Kotlin | `java/` | Maven Central |
| Ruby | `ruby/` | RubyGems |
| PHP | separate `workclock-php` repository | Packagist |
| Go | separate `workclock-go` repository | none, the Go module proxy reads the repository |

Go and Packagist install from a git repository, so the native libraries have
to be committed to the one they read. This repository holds no binaries.
Packagist also expects `composer.json` at the
[top of the repository](https://packagist.org/about).

A workflow in each of those two repositories downloads the archives from the
workclock release, verifies their attestations and opens a pull request with
them. It needs only that repository's own token, so no credential for another
repository is stored here.

### Version and ABI check

- Every package carries the version in the workspace `Cargo.toml`, and the
  release fails if one differs, as it does for npm today. Release candidates
  use the spelling each registry accepts. Maven Central has no prereleases,
  so a candidate is uploaded and validated there, then dropped unpublished.
- Every package calls `workclock_abi_version()` once, before any other call,
  and raises its language's load error if the result is not 1. The error names
  both versions. A package ships its own library, so a mismatch means that a
  different one was loaded.

### Conformance

Each package has a small replay program next to its tests. It reads the
[conformance stream](../../tests/fixtures/conformance.md), makes every call
through the package's public API, and writes a transcript that
`tests/fixtures/conformance.py check` compares byte for byte. It runs on all
four platforms against the packaged library. The C archive has no API above
the ABI, so `tests/fixtures/replay_c_abi.py` replays the stream through its
shared library.

### Provenance

The archives and packages are built in `build.yml`, so its signed provenance
covers them like the wheels, and `release.yml` verifies each file before a
job publishes it. NuGet.org
[adds its own signature](https://learn.microsoft.com/en-us/nuget/reference/signed-packages-reference)
to every package, which changes the file. The GitHub release therefore
carries the `.nupkg` that the attestation matches.

### What each registry needs from the maintainer

Checked on 2026-12-23.

| Registry | Credential in CI | Set up once by the maintainer |
| --- | --- | --- |
| NuGet | OIDC. [Trusted publishing](https://learn.microsoft.com/en-us/nuget/nuget-org/trusted-publishing) exchanges the workflow's token for an API key valid for one hour. | A nuget.org account and a policy naming the repository, `release.yml` and a `nuget` environment. |
| Maven Central | Stored secrets. The Portal requires a [user token](https://central.sonatype.org/publish/generate-portal-token/), created with an expiry date. Its documentation describes no OIDC publishing. | A Portal account, a [verified namespace](https://central.sonatype.org/register/namespace/), the token and a GPG key, because every file needs a [signature](https://central.sonatype.org/publish/requirements/). |
| RubyGems | OIDC. [Trusted publishing](https://guides.rubygems.org/trusted-publishing/) also covers a gem's first release through a pending publisher. | A RubyGems account and a pending publisher naming the gem, the repository, `release.yml` and a `rubygems` environment. |
| Packagist | None. It [reads tags](https://packagist.org/about) from the repository. Trusted publishing is [planned](https://blog.packagist.com/an-update-on-composer-packagist-supply-chain-security), and published versions are [immutable](https://blog.packagist.com/immutable-versions-on-packagist/). | The `workclock-php` repository, a Packagist account, one submission and the GitHub hook. |
| Go | None. A module is [published by pushing a tag](https://go.dev/doc/modules/publishing). | The `workclock-go` repository. |

The Maven namespace is `io.github.karthik-beta`, which Central verifies when
the account is created with GitHub. The Maven secrets live in a protected
GitHub environment that only the publishing job can read.

### Order of work

The C and C++ archives come first: `build.yml` calls `c-package.yml`
(since the other packages, through `bindings.yml`, which packs them), and the
release attaches the archives and an SBOM of the C library. This lands after
0.5.0 has shipped. The other packages follow, one pull request each.

## Consequences

- One build per platform means that every language runs the same tested
  library, and one platform's failure blocks all packages.
- Linux users on glibc older than 2.35 and on musl have to build from source.
- Maven Central is the only registry that needs stored secrets. They expire
  and have to be renewed.
- PHP and Go releases need a second step in another repository after the
  main release, and those repositories grow with every version.
