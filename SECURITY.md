# Security policy

## Supported versions

workclock is pre-1.0. Security fixes go into the latest minor release only.

## Reporting a vulnerability

Please report vulnerabilities privately through
[GitHub private vulnerability reporting](https://github.com/Karthik-beta/workclock/security/advisories/new),
not in a public issue.

You can expect an acknowledgement within 7 days. Once a fix is released, the
advisory is published with credit to the reporter unless you ask otherwise.

## How reports are handled

1. The maintainer acknowledges the report and reproduces it, adding a failing
   test in the advisory's private fork.
2. If it is confirmed, the fix is released to crates.io, PyPI and npm
   together, aiming for 30 days from confirmation. The reporter sees the fix
   before release.
3. The GitHub security advisory is published with a CVE, the affected and
   fixed versions, and credit to the reporter.
4. A report that is not a vulnerability is closed with the reasons, and
   moved to a public issue if it is a bug.

## What to expect

workclock computes with the schedules and instants it is given. It:

- performs no network or process access, and reads no files other than the
  system time zone database (the Python and JavaScript packages bundle a copy
  and use it when there is no system one); the only environment variable it
  reads is `TZDIR`, through jiff, to find that database;
- validates every rule when a schedule is built and every input at the call,
  rejecting what it cannot represent with an error instead of guessing;
- never panics or loops without end: every search is bounded, and the Rust
  engine forbids `unsafe` code.

It does not sandbox the host program, check that holiday dates are correct,
or protect against a malicious time zone database on the host. Work grows
with the range or amount asked for, so a program that passes untrusted
ranges should limit them; see the
[security review](docs/security-review-2026-12.md) for the details.
[docs/assurance-case.md](docs/assurance-case.md) argues why these hold.

## Verifying releases

Releases are built and published by
[`release.yml`](.github/workflows/release.yml) with trusted publishing, so no
long-lived tokens are involved.

- **Release tags** after 0.4.0 are signed with the maintainer's SSH key in
  [`.github/allowed_signers`](.github/allowed_signers), and the release
  workflow stops on a tag without that signature. Check one with
  `git -c gpg.ssh.allowedSignersFile=.github/allowed_signers verify-tag <tag>`.
- **GitHub release files** after 0.4.0 have build provenance attestations:
  `gh attestation verify <file> --repo Karthik-beta/workclock`. Each release
  also attaches the signed attestation as `workclock-<version>.sigstore.json`,
  which `--bundle` reads instead of asking the GitHub API. From 0.5 the same
  bundle is also attached as `workclock-<version>.intoto.jsonl`, the name SLSA
  tools look for.
- **SBOMs** from 0.5: each release attaches a CycloneDX 1.5 SBOM of the Rust
  crates built into each package, `workclock-<version>-rust.cdx.json`,
  `-python.cdx.json` and `-npm.cdx.json`. The provenance attestation covers
  them like the other release files.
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
- **npm**: `npm audit signatures` checks the registry signature and the
  provenance of an installed `workclock`.
- **crates.io** has no signing; crates are published from the same workflow.
