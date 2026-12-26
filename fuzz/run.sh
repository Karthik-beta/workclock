#!/usr/bin/env bash
# SPDX-FileCopyrightText: 2026 Karthik P
# SPDX-License-Identifier: MIT
set -euo pipefail

target=$1
duration=$2
triple=x86_64-unknown-linux-gnu
cargo fuzz build "$target" --target "$triple" --target-dir fuzz/target
fuzzer="fuzz/target/$triple/release/$target"
corpus="fuzz/evolved/$target"
artifacts="fuzz/artifacts/$target"
mkdir -p "$artifacts"
limits=(-timeout=10 -rss_limit_mb=2048 "-artifact_prefix=$artifacts/")
if [[ "${ALL_CORES:-false}" == true ]]; then
    # With -fork, libFuzzer goes on after a timeout or OOM unless told not to.
    limits+=("-fork=$(nproc)" -ignore_timeouts=0 -ignore_ooms=0)
fi

git rev-parse HEAD
TIMEFORMAT='CPU seconds (user + system): %U + %S'
time "$fuzzer" "$corpus" "${limits[@]}" -max_total_time="$duration" \
    -report_slow_units=1 -print_final_stats=1

if [[ "${MINIMIZE:-false}" == true ]]; then
    temp=$(mktemp -d)
    mkdir "$temp/minimized"
    "$fuzzer" "${limits[@]:0:3}" -merge=1 "$temp/minimized" "$corpus"
    mv "$corpus" "$temp/previous"
    mv "$temp/minimized" "$corpus"
fi
