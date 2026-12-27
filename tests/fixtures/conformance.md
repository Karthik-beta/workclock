# Workclock conformance stream

`workclock-conformance.jsonl` contains the shared design examples in fixture
order. Each line is a standalone case with an `id`, a `schedule`, an operation
name in `op`, its arguments in `input`, and the expected result in `expected`.

- A schedule document has `"spec": 1` and an embedded `schedule` node. A
  `"type": "rules"` node uses the fixture fields `zone`, `workdays`, `breaks`,
  `holidays` and `specialdays`. A `"type": "combined"` node has `left` and
  `right` nodes and an `op` set to `intersect`, `union` or `minus`.
  The stream follows the document shape proposed in
  [issue 291](https://github.com/Karthik-beta/workclock/issues/291).
  The replay adapters build schedules through each binding. The C ABI replay
  passes these documents directly to the shared library.
- `expand_holidays` has a null schedule and takes the recurring holiday rules,
  optional observation settings and an inclusive `years` pair in `input`.
  Its result has an ascending `dates` array or an `error` code.
- Operation inputs use RFC 3339 instants, calendar dates in `YYYY-MM-DD`, and
  [durations](https://github.com/Karthik-beta/workclock/blob/main/spec/contract-v1.md#durations)
  in `seconds` and an optional `nanoseconds`. All are whole milliseconds, the
  finest unit that every binding has. Results use the same fields as the design
  fixture. Instants in results are UTC with three fractional digits and a
  trailing `Z`. A successful `build` returns `{"built":true}`.
- A transcript contains one `{"id":"…","result":{…}}` object per case,
  in input order. Write compact UTF-8 JSON with keys in lexicographic order
  and one LF after every row, including the last.

The source fixture and replay runners are in the
[workclock repository](https://github.com/Karthik-beta/workclock/tree/main/tests/fixtures).
Use the checkout for the release that supplied the stream. From the repository
root on Linux with Rust, Python 3.11 or later, uv, Node and wasm-pack available:

```sh
uv sync --locked
npm --prefix js run build:node
cargo build -p workclock-ffi --locked
dir="$(mktemp -d)"
python3 tests/fixtures/conformance.py flatten "$dir"
stream="$dir/workclock-conformance.jsonl"
CONFORMANCE_INPUT="$stream" CONFORMANCE_OUTPUT="$dir/rust.jsonl" \
  cargo test -p workclock --locked --test conformance replay -- --ignored --exact
uv run --locked python tests/python/replay_conformance.py "$stream" "$dir/python.jsonl"
node js/test/replay-conformance.ts "$stream" "$dir/js.jsonl"
python3 tests/fixtures/replay_c_abi.py \
  "${CARGO_TARGET_DIR:-target}/debug/libworkclock_ffi.so" "$stream" "$dir/c-abi.jsonl"
python3 tests/fixtures/conformance.py check "$stream" \
  "$dir/rust.jsonl" "$dir/python.jsonl" "$dir/js.jsonl" "$dir/c-abi.jsonl"
```

Use Node 24 or later for native TypeScript stripping. To replay a downloaded
stream, set `stream` to its path. To regenerate a failing nightly run, use the
seed printed by Actions and run the steps again with the generated stream:

```sh
CONFORMANCE_COUNT=10000 CONFORMANCE_SEED=1 CONFORMANCE_OUTPUT="$dir/generated.jsonl" \
  cargo test -p workclock --locked --test conformance generate -- --ignored --exact --nocapture
stream="$dir/generated.jsonl"
```

The checker prints the first differing case and the exact bytes that differed.
Generated cases use Rust results as their expected answers and check binding
parity. The fixed cases use expected answers from the shared design fixture.
