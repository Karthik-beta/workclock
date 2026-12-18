#!/usr/bin/env bash
# SPDX-FileCopyrightText: 2026 Karthik P
# SPDX-License-Identifier: MIT
set -euo pipefail

uv sync --locked
directory="$RUNNER_TEMP/conformance"
python3 tests/fixtures/conformance.py flatten "$directory"
CONFORMANCE_OUTPUT="$directory/generated.jsonl" \
  cargo test -p workclock --locked --test conformance generate -- --ignored --exact --nocapture
for stream in workclock-conformance generated; do
  input="$directory/$stream.jsonl"
  rust="$directory/$stream.rust.jsonl"
  python="$directory/$stream.python.jsonl"
  js="$directory/$stream.js.jsonl"
  CONFORMANCE_INPUT="$input" CONFORMANCE_OUTPUT="$rust" \
    cargo test -p workclock --locked --test conformance replay -- --ignored --exact
  uv run --locked python tests/python/replay_conformance.py "$input" "$python"
  node js/test/replay-conformance.ts "$input" "$js"
  count=()
  if [ "$stream" = generated ]; then count=(--count "$CONFORMANCE_COUNT"); fi
  python3 tests/fixtures/conformance.py check "$input" "$rust" "$python" "$js" "${count[@]}"
done
