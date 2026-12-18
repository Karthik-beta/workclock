# Workclock conformance stream

`workclock-conformance.jsonl` contains the shared design examples in fixture
order. Each line is a standalone case with an `id`, a `schedule`, an operation
name in `op`, its arguments in `input`, and the expected result in `expected`.

- A schedule uses the workclock fixture fields `zone`, `workdays`, `breaks`,
  `holidays` and `specialdays`, with `"spec": 1`. For a combined schedule,
  `combine` is `[left, operator, right]` with both schedules embedded. The
  operator is `intersect`, `union` or `minus`. The embedded expression follows
  the shape of the named combinations in the source fixture. Its document
  shape and parser limits need to be checked against the schedule spec from
  [issue 291](https://github.com/Karthik-beta/workclock/issues/291) when it lands.
- `expand_holidays` has a null schedule and takes the recurring holiday rules,
  optional observation settings and an inclusive `years` pair in `input`.
  Its result has an ascending `dates` array or an `error` code.
- Operation inputs use RFC 3339 instants, calendar dates in `YYYY-MM-DD`, and
  whole seconds for durations. Results use the same fields as the design
  fixture. Instants in results are UTC with three fractional digits and a
  trailing `Z`. A successful `build` returns `{"built":true}`.
- A transcript contains one `{"id":"…","result":{…}}` object per case,
  in input order. Write compact UTF-8 JSON with keys in lexicographic order
  and one LF after every row, including the last.

The source fixture and replay runners are in the
[workclock repository](https://github.com/Karthik-beta/workclock/tree/main/tests/fixtures).
Use the checkout for the release that supplied the stream. From the repository
root in a POSIX shell with Rust, uv, Node and wasm-pack available:

```sh
uv sync --locked
npm --prefix js run build:node
dir="$(mktemp -d)"
python3 tests/fixtures/conformance.py flatten "$dir"
stream="$dir/workclock-conformance.jsonl"
CONFORMANCE_INPUT="$stream" CONFORMANCE_OUTPUT="$dir/rust.jsonl" \
  cargo test -p workclock --locked --test conformance replay -- --ignored --exact
uv run --locked python tests/python/replay_conformance.py "$stream" "$dir/python.jsonl"
node js/test/replay-conformance.ts "$stream" "$dir/js.jsonl"
python3 tests/fixtures/conformance.py check "$stream" \
  "$dir/rust.jsonl" "$dir/python.jsonl" "$dir/js.jsonl"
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
