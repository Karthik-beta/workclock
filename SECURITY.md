# Security policy

## Supported versions

workclock is pre-1.0. Only the latest minor release is supported: it gets
bug and security fixes as patch releases until the next minor release comes
out, and from then on the previous minor release gets none. Each release
supports Rust 1.85 and later ([ADR 0001](docs/adr/0001-minimum-supported-rust-version.md)),
CPython 3.11 and later, and Node.js 22 and later.

## Reporting a vulnerability

Please report vulnerabilities privately through
[GitHub private vulnerability reporting](https://github.com/Karthik-beta/workclock/security/advisories/new),
not in a public issue.

You can expect an acknowledgement within 7 days. Once a fix is released, the
advisory is published with credit to the reporter unless you ask otherwise.

## How reports are handled

1. The maintainer acknowledges the report and reproduces it, adding a failing
   test in the advisory's private fork.
2. If it is confirmed, the fix is released to crates.io, PyPI, npm, NuGet,
   RubyGems and Maven Central together, aiming for 30 days from confirmation.
   The reporter sees the fix before release.
3. The GitHub security advisory is published with a CVE, the affected and
   fixed versions, and credit to the reporter.
4. A report that is not a vulnerability is closed with the reasons, and
   moved to a public issue if it is a bug.

## Dependency and code-scanning findings

- Every pull request runs `cargo deny` (RustSec advisories, licences,
  sources) and osv-scanner (Rust, Python and npm lockfiles) in the required
  `ci-ok` check, so a known vulnerability or disallowed licence in a
  dependency blocks the merge until it is fixed by upgrading, replacing or
  removing the dependency.
- A finding that reaches `main` later, through Dependabot or a new advisory,
  is fixed within 7 days if critical and 30 days otherwise. No release is
  tagged while one is open.
- A finding that does not affect workclock is suppressed only in `deny.toml`
  or an osv-scanner configuration, with the reason written next to it.
- CodeQL runs on every pull request and weekly; zizmor runs on every pull
  request, and clippy on every one that changes Rust code. Findings of high or critical severity are fixed before
  merging. Lower ones are fixed, or dismissed with a written reason, within
  30 days.

## Secrets and credentials

- Releases publish to PyPI, crates.io, npm, NuGet and RubyGems with OIDC
  trusted publishing, each job in its own GitHub environment and without a
  stored token.
- Maven Central has no trusted publishing. Its user token and the GPG key that
  signs its files are secrets of the `maven-central` environment, which only
  that job reads.
- The maintainer's SSH tag-signing key is kept on the maintainer's machine. It
  is rotated by replacing it in
  [`.github/allowed_signers`](.github/allowed_signers) in a pull request, and
  at once if it may have been exposed.
- A secret that a workflow ever needs is stored as a GitHub environment
  secret for the one job that uses it, never in the repository (secret
  scanning with push protection is on), and rotated yearly or on exposure.

## What to expect

workclock computes with the schedules and instants it is given. It:

- performs no network or process access, and reads no files other than the
  system time zone database (the Python and JavaScript packages bundle a copy
  and use it when there is no system one); the only environment variable it
  reads is `TZDIR`, through jiff, to find that database. The .NET, Ruby and
  Java packages also load their native library: Java first copies it to a new
  directory under `java.io.tmpdir`, and Ruby's `WORKCLOCK_LIBRARY` variable and
  Java's `workclock.library` property name another file to load;
- validates every rule when a schedule is built and every input at the call,
  rejecting what it cannot represent with an error instead of guessing;
- never panics or loops without end: every search is bounded, and the Rust
  engine forbids `unsafe` code.

The [C ABI contract](spec/contract-v1.md#ownership-and-safety) requires callers
to provide valid pointers and manage handle and buffer lifetimes. The ABI
limits JSON inputs, the work of each request and the number of periods in a
response, and catches unwinding panics during schedule construction and
request evaluation.

It does not sandbox the host program, check that holiday dates are correct,
or protect against a malicious time zone database on the host. Work grows
with the range or amount asked for, so a program that passes untrusted
ranges should limit them. Only the C ABI has a work limit of its own. See the
[security review](docs/security-review-2026-12.md) for the details.
[docs/assurance-case.md](docs/assurance-case.md) argues why these hold.

## Verifying releases

Release files are built by the reusable workflow
[`build.yml`](.github/workflows/build.yml), which also signs their build
provenance, and published by [`release.yml`](.github/workflows/release.yml)
with trusted publishing, except on Maven Central, which needs a stored token.

- **Release tags** after 0.4.0 are signed with the maintainer's SSH key in
  [`.github/allowed_signers`](.github/allowed_signers), and the release
  workflow stops on a tag without that signature, or whose commit has not
  passed CI on every platform. Check one with
  `git -c gpg.ssh.allowedSignersFile=.github/allowed_signers verify-tag <tag>`.
- **GitHub release files** after 0.4.0 have build provenance attestations:
  `gh attestation verify <file> --repo Karthik-beta/workclock`. Each release
  also attaches the signed attestation as `workclock-<version>.sigstore.json`,
  which `--bundle` reads instead of asking the GitHub API. From 0.5 the same
  bundle is also attached as `workclock-<version>.intoto.jsonl`, the name SLSA
  tools look for. From 0.5 the provenance is signed by `build.yml`, which the
  release workflow cannot alter (SLSA Build Level 3); add
  `--signer-workflow Karthik-beta/workclock/.github/workflows/build.yml` to
  check that, as the release workflow does before it publishes.
- **SBOMs** from 0.5: each release attaches a CycloneDX 1.5 SBOM of the Rust
  crates built into each package, `workclock-<version>-rust.cdx.json`,
  `-python.cdx.json` and `-npm.cdx.json`, and from 0.6 `-c.cdx.json` for the
  C library, which the .NET, Ruby and Java packages also carry. The provenance
  attestation covers them like the other release files.
- **Releases 0.1.3 to 0.4.0** came before attestations. Each has a
  `SHA256SUMS` file, signed with the same key as `SHA256SUMS.sig`. Check
  the signature, then the files:

  ```sh
  ssh-keygen -Y verify -f .github/allowed_signers -I karthikparam10@gmail.com \
    -n file -s SHA256SUMS.sig < SHA256SUMS
  sha256sum -c SHA256SUMS
  ```
- **PyPI** files carry attestations that name this repository and workflow,
  shown on each file's page on PyPI.
- **NuGet.org** adds its own signature to the package, which changes the file.
  The `.nupkg` attached to the GitHub release is the one the build provenance
  covers.
- **npm**: `npm audit signatures` checks the registry signature and the
  provenance of an installed `workclock`.
- **RubyGems** has no attestation for these gems; compare one with the copy on
  the GitHub release, which the build provenance covers.
- **Maven Central** files are signed with the project's GPG key. The jars and
  the pom attached to the GitHub release are the same files, and the build
  provenance covers them.
- **crates.io** has no signing; crates are published from the same workflow.
