# 0013. Free-threaded Python wheels

- Status: Accepted
- Date: 2026-12-04

## Context

[ADR 0005](0005-abi3-wheels-for-python.md) and
[ADR 0010](0010-abi3-wheels-for-python-3-11.md) publish one `cp311-abi3`
wheel per platform. The free-threaded build of CPython cannot load `abi3`
wheels, so on `python3.14t` or `python3.15t` pip and uv fall back to the
sdist, which needs a Rust toolchain.

[PEP 803](https://peps.python.org/pep-0803/) defines `abi3t`, a stable ABI
that both builds of CPython 3.15 and later can load. PyO3 0.29 added the
`abi3t` and `abi3t-py315` features, and maturin 1.14 builds `abi3t` wheels.
workclock already uses PyO3 0.30 and maturin 1.15.

The extension keeps no mutable state: `Schedule` is a frozen class around an
immutable engine schedule, and the batch methods release the GIL while they
run. PyO3 0.28 and later declare modules free-threading safe unless they opt
out.

Options considered:

- **Keep `abi3` only.** Free-threaded users keep building from source.
- **Add version-specific `cp314t` wheels** too. A wheel per Python version and
  platform for a build that CPython 3.14 still calls experimental; PEP 803
  makes them unnecessary from 3.15.
- **Add one `abi3t` wheel per platform**, built with a Python 3.15
  interpreter.

## Decision

Enable both `abi3-py311` and `abi3t-py315` in PyO3. A build with a Python
3.11 interpreter produces the `cp311-abi3` wheel as before, and a build with
a Python 3.15 interpreter produces a `cp315-abi3t` wheel. The release workflow
builds both on every platform, and CI runs the test suite on free-threaded
Python 3.15 as well. Free-threaded 3.14 keeps building from the sdist.

## Consequences

- `pip install workclock` on free-threaded CPython 3.15 or later gets a
  wheel. On the GIL build of 3.15 or later either wheel works.
- The release publishes two wheels per platform instead of one.
- New code in the extension must stay free of shared mutable state, or opt the
  module out of free-threading.
