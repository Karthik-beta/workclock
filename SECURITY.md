# Security policy

## Supported versions

workclock is pre-1.0. Security fixes go into the latest minor release only.

## Reporting a vulnerability

Please report vulnerabilities privately through
[GitHub private vulnerability reporting](https://github.com/Karthik-beta/workclock/security/advisories/new),
not in a public issue.

You can expect an acknowledgement within 7 days. Once a fix is released, the
advisory is published with credit to the reporter unless you ask otherwise.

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
  which `--bundle` reads instead of asking the GitHub API.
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
