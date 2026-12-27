# Governance

workclock is a single-maintainer project. The maintainer makes the final
decision on every change, release and dispute, and explains it in the issue,
pull request or discussion where it came up.

## Roles

**Maintainer**: [@Karthik-beta](https://github.com/Karthik-beta).

- Reviews and merges pull requests, and keeps `main` releasable.
- Triages issues and answers discussions.
- Cuts releases with the [release process](https://github.com/Karthik-beta/workclock/wiki/Release-Process),
  signing each release tag.
- Handles vulnerability reports as described in [SECURITY.md](SECURITY.md).
- Records significant design decisions as ADRs in [`docs/adr/`](docs/adr/) and
  keeps [ROADMAP.md](ROADMAP.md) current.
- Enforces the [code of conduct](CODE_OF_CONDUCT.md).

**Contributors**: anyone who opens an issue, pull request or discussion.
Contributors follow [CONTRIBUTING.md](CONTRIBUTING.md) and the code of
conduct. A contributor with a record of merged, reviewed work may be invited
to become a maintainer; this file then lists them.

Before anyone is given write or admin access to the repository, approval
rights on a release environment, or ownership on crates.io, PyPI or npm, the
maintainer reviews their record in the project: merged, reviewed pull
requests and conduct in issues and discussions. They must use two-factor
authentication. Access starts at the lowest role that does the job and is
recorded in this file.

## Decisions

- Behaviour changes start as a change to [DESIGN.md](DESIGN.md), the
  specification, with examples.
- New dependencies and public API names are discussed in an issue first.
- Decisions with lasting effects are written down as ADRs.
- Disagreements are discussed in the open. If no consensus forms, the
  maintainer decides and records why.

## Continuity

The maintainer's GitHub account has a designated
[successor](https://docs.github.com/en/account-and-profile/setting-up-and-managing-your-personal-account-on-github/managing-access-to-your-personal-repositories/maintaining-ownership-continuity-of-your-personal-accounts-repositories),
who can take over the repository if the maintainer is unable to continue.
Releases to crates.io, PyPI, npm, NuGet and RubyGems are published from the
repository's release workflow through trusted publishing, with no personal
tokens, so whoever holds the repository can triage issues, merge changes and
publish releases within a week. Maven Central is the exception: its token
belongs to the maintainer's account and expires, so a successor needs access to
the namespace there and a new token.
