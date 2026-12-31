# Contributing to workclock

Thanks for helping. First-time contributors are welcome, and small changes such
as a typo or a clearer sentence count. By participating you agree to the
[code of conduct](CODE_OF_CONDUCT.md).

## Your first pull request

1. Fork the repository and make your change on a branch.
2. If you changed code, run the tests of the language you touched:
   [Rust](#rust), [Python](#python) or [JavaScript](#javascript). You don't need
   the other toolchains; CI runs the rest.
3. Commit with `git commit -s`, which adds the [sign-off](#sign-off) line.
4. Open a pull request and say what you changed and why.

That is enough. The rest of this page is reference, and you don't need to read
it first. If a check fails and you don't see why, or you don't know how to test
something, open the pull request anyway and ask there. A maintainer can help
with, or finish, the commit titles, the changelog entry, the documentation and
the other languages.

## Find something to work on

- Issues labelled
  [good first issue](https://github.com/Karthik-beta/workclock/labels/good%20first%20issue)
  are small and say where to start and how to check the result.
- [help wanted](https://github.com/Karthik-beta/workclock/labels/help%20wanted)
  issues are larger.
- For anything larger than a small fix, comment on the issue first so two people
  don't do the same work. A small fix needs no issue.
- If anything is unclear, ask in
  [Discussions](https://github.com/Karthik-beta/workclock/discussions).

## Ground rules

These are what a change meets by the time it is merged, not what you need before
you open a pull request.

- **No fix without a failing test.** A bug fix comes with a test that fails on
  the current code. If you can't write one, describe how to reproduce the bug.
  Upstream businesstimedelta issues are first reproduced against
  businesstimedelta 1.0.1. Include the issue number in the regression test name
  so a failure points back to the report. For example, a Python test for issue #123 could be named `test_issue_123_skips_a_holiday`.
- **New functionality comes with tests.** A new feature adds its DESIGN.md
  examples to the shared fixture and tests in every binding it reaches. You can
  start with one language.
- **Never weaken a test to make it pass.** If a test disagrees with the spec in
  `DESIGN.md`, raise it in the PR instead.
- **Discuss first** before adding a dependency or renaming public API.
- Record significant design decisions as ADRs in [`docs/adr/`](docs/adr/).

## Use of AI

AI tools are welcome, with two conditions:

- **Disclose it.** Say in the pull request or issue which parts were written
  with AI assistance.
- **A human reviews it.** You read, understand and test every line you submit,
  and can explain it in review. Changes that look generated and unreviewed are
  closed.

If an agent worked on your change, it leaves a short `HUMAN-CHECK.md` for you.
Read the change, work out one answer by hand, and delete the file; CI waits for
that. If you wrote the change yourself, you won't see the file.

If you work with a coding agent, point it at [AGENTS.md](AGENTS.md): the rules
it must follow and the checks that keep the project's security posture from
slipping.

## Workflow

1. Branch from `main`. Nothing is committed to `main` directly.
2. Keep commits small, one concern each, following
   [Conventional Commits 1.0.0](https://www.conventionalcommits.org/en/v1.0.0/).
   CI checks every commit subject in a pull request and accepts the types
   `feat`, `fix`, `docs`, `test`, `refactor`, `perf`, `build`, `ci`, `chore`,
   `style` and `revert`. Bring a branch up to date by rebasing; a merge commit
   fails the check.
3. Describe a user-facing change in a changelog fragment,
   `changelog.d/<slug>.<section>.md`, instead of editing
   [`CHANGELOG.md`](CHANGELOG.md), so pull requests do not conflict there.
   [`changelog.d/README.md`](changelog.d/README.md) shows the format
   ([Keep a Changelog 1.1.0](https://keepachangelog.com/en/1.1.0/) sections),
   `python3 .github/scripts/changelog.py check` checks it and
   `python3 .github/scripts/changelog.py preview` shows the next release's
   section.
4. Open a pull request. CI must pass. PRs are merged with *Rebase and merge* so
   that individual commits stay in history.

Versions follow [SemVer 2.0.0](https://semver.org/spec/v2.0.0.html), and the
Rust crate also follows Cargo's
[SemVer compatibility rules](https://doc.rust-lang.org/cargo/reference/semver.html).

## Dependencies

- A new dependency is proposed in an issue first, saying why it is needed,
  how well it is maintained and its licence, which must be one `deny.toml`
  allows.
- Dependencies come only from crates.io, PyPI and npm (`deny.toml` denies
  other registries and git sources). They are pinned in `Cargo.lock`,
  `uv.lock` and the `package-lock.json` files, and CI installs them with
  `--locked`, `uv sync --locked` and `npm ci`. GitHub Actions are pinned by
  commit SHA ([ADR 0002](docs/adr/0002-pin-github-actions-by-commit-sha.md)).
- Dependabot proposes updates weekly after a 7-day cooldown, and `cargo deny`
  and osv-scanner check every pull request for known vulnerabilities
  ([SECURITY.md](SECURITY.md#dependency-and-code-scanning-findings)).

## Sign-off

Every commit carries a `Signed-off-by` line with the author's name and email,
added by `git commit -s`. It certifies the
[Developer Certificate of Origin 1.1](https://developercertificate.org/): that
you wrote the change or otherwise have the right to submit it under the
project's licence. CI rejects a pull request with an unsigned commit; fix one
with `git rebase --signoff main`.

## Code review

Every change reaches `main` through a pull request that a maintainer reviews.
The `main` branch requires a passing `ci-ok` check and one approving review
of the latest push. A reviewer checks that:

- **The behaviour is specified.** A behaviour change updates DESIGN.md and the
  shared fixture, and every binding passes the new examples.
- **It is tested.** A fix starts with a test that failed before it; a feature
  adds tests in every binding it reaches. No test was weakened.
- **It is safe.** Untrusted input is validated, no new code can panic or loop
  without a bound, no `unsafe` is added, and new dependencies were discussed
  first and pass `cargo deny`.
- **The public API holds.** Names follow the conventions of each language,
  and breaking changes are listed in the CHANGELOG.
- **It is clear.** Comments explain why, not what; docs and examples match the
  code.

A change is accepted when CI passes and the reviewer has no open threads. A
change by a maintainer is reviewed by another maintainer where there is one;
while there is a single maintainer, that maintainer reviews their own pull
request against this list before merging.

### Landing pull requests

This is for the maintainer. After the review,
[`.github/scripts/land.py`](.github/scripts/land.py) merges one pull request, or
two to five of the maintainer's own with a single CI run. It needs the
[GitHub CLI](https://cli.github.com) and Git 2.40 or later:

```sh
python3 .github/scripts/land.py <number>... --dry-run
python3 .github/scripts/land.py <number>... --admin
```

The dry run prints which pull requests fit in a batch, and why the others don't.
A pull request from anyone else always merges on its own, so that GitHub shows
it as merged. A batch keeps every commit with its author and sign-off, is tested
on the current `main` and is merged with *Rebase and merge*; the originals are
then closed with "Landed in #N". `--admin` merges the maintainer's own without
the approving review that nobody can give their own pull request, and skips no
other check. If the command stops, run it again and it continues.

## Repository layout

[ARCHITECTURE.md](ARCHITECTURE.md) explains how the pieces fit together,
[GOVERNANCE.md](GOVERNANCE.md) who decides what, and [ROADMAP.md](ROADMAP.md)
where the project is heading.

- `DESIGN.md` is the specification. Every rule comes with examples, and a
  change in behaviour starts there.
- `tests/fixtures/design_examples.json` holds DESIGN.md's engine examples. The
  Rust, Python and JavaScript suites all run it, so a behaviour change updates
  DESIGN.md and the fixture together.
- `crates/workclock` is the engine and the crate published to crates.io. Its
  tests compare the engine with a brute-force oracle in
  `crates/workclock/tests/support`.
- `crates/workclock-py` is the PyO3 extension, `workclock._workclock`.
  `python/workclock` is the Python package built on it, including
  `workclock.compat`, and `tests/python` holds its tests, the ported
  businesstimedelta suite and the upstream issue reproductions.
- `crates/workclock-wasm` is the wasm-bindgen binding. `js` is the npm package
  that wraps its three builds, with its tests in `js/test`.
- `docs/adr` records design decisions. `benchmarks` holds the benchmarks and
  their results.
- `.github/workflows/ci.yml` runs on every pull request; `ci-ok` is the
  required check. [Which checks run](#which-checks-run) says which of its jobs
  a change starts. `.github/workflows/release.yml` publishes releases from
  the files `.github/workflows/build.yml` builds and signs; the [Release Process](https://github.com/Karthik-beta/workclock/wiki/Release-Process)
  wiki page describes it.

## Development

The commands below are the ones CI runs, except that CI runs `cargo fmt` with
`--check`. A [full run](#which-checks-run) runs the Rust and Python tests on
Linux, macOS and Windows, with Python 3.11 and 3.15, the Python tests on
free-threaded Python 3.15 on Linux, and the JavaScript tests on Node.js 22, 24
and 26.

### Which checks run

Heavy checks, such as fuzzing, benchmarks, coverage, the platform matrix and
packaging, run only in CI, and only for changes that can affect them. The table
in [`.github/scripts/ci_jobs.py`](.github/scripts/ci_jobs.py) maps each path to
groups of jobs: documentation runs the quick `lint` job and the tests that read
it, a binding runs its own checks, and any path the table does not list runs
every group. `lint` runs first, and the others start only if it passes, except
on a pull request from a fork, where they always start. `ci-ok` fails if `lint`
or a job the table asks for did not pass. A new path or job needs a row or group
there, which `ci_jobs_test.py` checks.

A pull request, and each push to `main`, tests on the oldest and newest
supported versions on Linux and on one macOS and one Windows runner. A full run
adds the other combinations, the Rust tests on macOS and Windows, free-threaded
Python and the reproducible wheels
([ADR 0032](docs/adr/0032-reduced-and-full-ci-runs.md)). It runs every night on
`main`, and opens or updates an issue if it fails. To start one on a branch or a
tag:

```sh
gh workflow run ci.yml --ref <branch or tag>
```

When a run fails, the summary of its `ci-ok` job says what failed and, where
there is one, the command that reproduces it. Two optional commands help too. The
first runs the quick checks on your branch in a few seconds, builds nothing and
skips any tool you don't have. The second prints that report for a pull request,
and needs the [GitHub CLI](https://cli.github.com):

```sh
python3 .github/scripts/ci_report.py preflight
python3 .github/scripts/ci_report.py explain <number>
```

A release needs a green full run of its commit, and stops with the command to
run if there is none.

Kani, mutation tests, the deep properties and the release builds have their own
workflows, which start on a schedule, for a release or on their own paths.

### Changed answers

A pull request that changes the engine, the C ABI or a dependency runs the
`answers` job. It asks the engine of `main` and the pull request's the same
300,000 questions and shows in its summary, and in `ci_report.py explain`,
which answers differ, such as "12 of 300,000 answers changed, all on days when
clocks go back". The questions come from a fixed seed, with a fixed share for
shift edges, clock changes and the ends of the supported range. This adds to the
tests and proofs and replaces none of them: it says what changed, not what is
right.

If answers change on purpose, say which ones in the changelog fragment, with the
words "answers change"; without them the job fails. A fix that changes answers
also adds its smallest example to `tests/fixtures/design_examples.json`, so that
every binding keeps it. On a pull request from a fork the job only shows a
notice, and a maintainer adds the fragment. "Not comparable" means that one of
the versions does not build or no longer takes the same requests, and needs the
fragment too.

To see one example with both answers, or to compare your branch, with Rust and
Python 3.11 or later (on Windows, Python also needs the `tzdata` package):

```sh
python3 .github/scripts/answers.py ask <case> <commit>
python3 .github/scripts/answers.py compare origin/main
```

### Flaky tests

Every Monday `.github/workflows/flaky.yml` reads the CI runs of the last 7 days
and lists in one issue, "ci: flaky tests", the tests that passed and failed on
the same commit. The issue opens only when there is something to list. The
report of a failed run marks the tests in it as `flaky`; the run still fails.

Failures of a runner, the network or another site have their own list. So have
random inputs that made a test fail, because those are real failures: fix the
code, and add the input to the fuzzing corpus or as a test of its own. A
failure whose log could not be read is listed apart and is not counted as flaky.

To measure a test, or to prove a fix on its branch, the maintainer runs it up to
50 times in a row on one platform:

```sh
gh workflow run deflake.yml --ref <branch> -f suite=rust -f platform=windows-latest -f test=<name>
```

`suite` is `rust`, `python` or `javascript`, and the name is the one its test
runner prints: `module::test`, `tests/python/test_a.py::test_a`, or
`test/a.test.ts > group > test`. Documentation examples, fuzz targets, the
website's browser tests and the other language packages are not covered. Fix the
cause of a flaky test: no retries, longer waits, skips or weaker checks.

### Rust

Requires stable Rust via [rustup](https://rustup.rs), plus
`cargo install --locked cargo-deny` and
`cargo install --locked cargo-machete@0.10.1`.

```sh
cargo fmt --all
cargo clippy --workspace --locked --all-targets --all-features -- -D warnings -W clippy::pedantic
cargo test --workspace --locked --all-features
RUSTDOCFLAGS="-D warnings" cargo doc --workspace --locked --no-deps --all-features
cargo deny check
cargo machete
```

CI also checks the minimum supported Rust version and coverage of the core
crate, which must stay at or above 90% of lines and 98% of regions:

```sh
cargo +1.85 check -p workclock --locked --all-features
cargo llvm-cov -p workclock --locked --all-features --fail-under-lines 90 --fail-under-regions 98
```

[ADR 0016](docs/adr/0016-coverage-scope-and-floors.md) adds floors for the
core crate's region coverage and the Python package's branch coverage: each is
the figure measured on the 0.5.0 release commit, rounded down to a whole
percent. Both floors are 98%, and CI fails below them. On `6e628aa`, tagged
v0.5.0, the
[CI run](https://github.com/Karthik-beta/workclock/actions/runs/52064552771)
measured 98.79% of regions and 98.79% of lines in the core crate, and 249 of
252 branches (98.8%) in the Python package.

These need `rustup toolchain install 1.85`, and
`cargo install --locked cargo-llvm-cov` with
`rustup component add llvm-tools-preview`.

On a pull request that changes the engine, CI also runs
[cargo-semver-checks](https://github.com/obi1kenobi/cargo-semver-checks)
against the latest release on crates.io (install with
`cargo install --locked cargo-semver-checks`). It is advisory until 1.0, so a
breaking change does not fail CI, but it should come with the version bump it
needs:

```sh
cargo semver-checks -p workclock
```

`crates/workclock/public-api.txt` lists the public API of the crate. CI fails if
it does not match the source, so that every change to the API is seen in
review ([ADR 0028](docs/adr/0028-rust-api-for-1-0.md)). After an intended
change, update it with Python 3.11 or later and commit it:

```sh
python3 .github/scripts/public_api.py write
```

### Fuzzing

`fuzz/` holds [cargo-fuzz](https://github.com/rust-fuzz/cargo-fuzz) targets,
outside the workspace. CI runs each target for a minute on pull requests that
change the engine, the C ABI or the targets, and `.github/workflows/fuzz.yml`
runs them for 15 minutes every night and uploads saved findings on failure.
libFuzzer needs Linux or macOS and nightly Rust;
install with `cargo install --locked cargo-fuzz`, then:

```sh
python3 fuzz/seed_corpus.py
cargo +nightly fuzz run operations fuzz/evolved/operations -- -timeout=10 -rss_limit_mb=2048
```

See [fuzz/README.md](fuzz/README.md) for corpus maintenance and release evidence.

### Python

Requires [uv](https://docs.astral.sh/uv/) and a Rust toolchain. `uv sync` builds
the extension with maturin and rebuilds it when Rust sources change.

```sh
uv sync --locked
uv run ruff check
uv run ruff format --check
uv run mypy
uv run python -m mypy.stubtest workclock._workclock
uv run pytest
```

`stubtest` checks that `_workclock.pyi` matches the compiled extension.
`test_public_api.py` compares every public name, signature and overload with
`tests/python/support/public_api.txt`. After an intended change, write that
file again and review its diff:

```sh
uv run python tests/python/support/public_api.py
```

The release builds two wheels per platform: an `abi3` wheel for CPython 3.11
and later, and, with the crate's `abi3t` feature and a Python 3.15
interpreter, an `abi3t` wheel that free-threaded CPython 3.15 and later can
load ([ADR 0013](docs/adr/0013-free-threaded-python-wheels.md)). To build the
second one locally:

```sh
uv python install 3.15
uvx maturin build --release --locked --features abi3t --interpreter "$(uv python find 3.15)"
```

Tests marked `slow` are deselected by default. Python's property tests run 40
random examples each on your machine, and the same 100 each time on pull
requests. The [deep property workflow](.github/workflows/deep-properties.yml)
runs nightly at 03:43 UTC and can also be started from the Actions tab. It runs
ten times the usual case count in Rust, 500 new examples per property in Python,
and 1,000 runs per property in JavaScript. Changes to the workflow or the
profile configuration also trigger a run on pull requests. Counterexamples
appear in the failed job's log. To run the slow Python tests or the deep
profile locally:

```sh
uv run pytest -m slow
uv run pytest --hypothesis-profile=deep
```

After the tests, the `python-test` CI job builds a wheel and installs it into
fresh projects outside the checkout. To reproduce it locally:

```sh
uv build --wheel --out-dir dist
cd "$(mktemp -d)"
uv init --bare --python 3.15 fresh-project
cd fresh-project
uv add /path/to/checkout/dist/workclock-*.whl
uv run python -c "import workclock; print(workclock.__version__)"
```

### JavaScript

Requires Node.js 22 or later, [wasm-pack](https://github.com/drager/wasm-pack)
and the `wasm32-unknown-unknown` target (`rustup target add wasm32-unknown-unknown`).

```sh
cd js
npm ci
npm run build
npm run typecheck
npm test
```

CI then installs the packed package into a fresh project and checks every
entry point from there, which catches a file missing from `files` in
`package.json`. From `js/`, in a POSIX shell:

```sh
npm pack
../.github/scripts/npm-install-check.sh workclock-*.tgz
```

### Website

The website in `website/` uses the package in `js/`, so it needs that
package's web build first, with the JavaScript requirements above. Without it,
`npm run dev` and `npm run build` fail to resolve `js/pkg/web`.

```sh
cd js
npm run build:web
cd ../website
npm ci
npm run types:check
npm run build
npm run check:agents
npm run test:a11y
```

CI also checks the site's links to its own pages and to files in this
repository. `.github/workflows/links.yml` checks the links to other sites every
week, and by hand on a branch.

`npm run dev` serves the site while you edit, and `test:a11y` needs
`npx playwright install chromium` once; on Linux, add `--with-deps` to install its system libraries too.

### Instruction counts

The `instructions` CI job counts the instructions the benchmark cases execute,
under Valgrind, on both the base and the head of a pull request that changes the
engine, the Python package or the benchmarks. It fails if
`single`, `year` or a `changes`, `holiday_expansion` or `combinations` case
executes over 3% more instructions in Rust, or `single`, `year` or
`business_duration` in Python.
The counts are on the job's summary page. To count locally on Linux or WSL, see
[Instruction counts](benchmarks/README.md#instruction-counts) in
`benchmarks/README.md`.

### Frozen contract

`python3 .github/scripts/contract_check.py` fails when something in
`spec/baseline-v1.json` is removed or changed: a C function, an error code, an
accepted input, a limit, the schedule schema or a shared-fixture answer.
Additions pass. For an intended change, and after adding to the contract before
a release, run it with `--update` and review the diff of the baseline.

### Language packages

CI compares the public API of each package with a snapshot
([ADR 0031](docs/adr/0031-language-packages-for-1-0.md)). After an intended
change, write the list again from the repository root and review its diff. Java
needs a jar of the compiled classes:

```sh
dotnet run --project dotnet/Workclock.Tests -- api > dotnet/public-api.txt
ruby ruby/test/test.rb api > ruby/public-api.txt
bash java/public-api.sh workclock.jar > java/public-api.txt
```

### Workflows

CI checks `.github/` with [zizmor](https://docs.zizmor.sh) for security
problems and with [actionlint](https://github.com/rhysd/actionlint), which also
runs shellcheck on every `run` script. Install the versions CI pins with
`cargo install --locked zizmor@1.31.1` and
`go install github.com/rhysd/actionlint/cmd/actionlint@v1.7.12`, then:

```sh
zizmor .github/
actionlint
```

## Standards

**Rust**

- [Rust API Guidelines](https://rust-lang.github.io/api-guidelines/).
- `rustfmt` with the default configuration.
- `cargo clippy --workspace --all-targets --all-features -- -D warnings -W clippy::pedantic`.
  Every `#[allow]` carries a comment explaining why.
- Every public item has rustdoc with a runnable example.
- `cargo deny` for licenses, banned and duplicate crates, sources and RustSec
  advisories.

**Python**

- PEP 8 and PEP 257, enforced by `ruff check` and `ruff format`.
- PEP 484 types, PEP 561 stubs, `mypy --strict` on stubs and tests.
- PEP 621 metadata, built with maturin following the PyO3 user guide.

**TypeScript**

- `strict` type checking, ESM output with generated `.d.ts` files.

**Every source file** starts with an [SPDX](https://spdx.dev/learn/handling-license-info/)
copyright and license header, which `.github/scripts/spdx-check.sh` checks in CI.
Files that cannot carry one are covered by [`REUSE.toml`](REUSE.toml), and CI
runs `reuse lint` so the repository stays [REUSE](https://reuse.software/)
compliant; third-party files keep their own license there.

```rust
// SPDX-FileCopyrightText: 2026 Karthik P
// SPDX-License-Identifier: MIT
```
