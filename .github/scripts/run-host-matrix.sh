#!/usr/bin/env bash
# SPDX-FileCopyrightText: 2026 Karthik P
# SPDX-License-Identifier: MIT

set -euo pipefail

sudo localedef -i fr_FR -f UTF-8 fr_FR.UTF-8

# Runs HOST_MATRIX_JOBS combinations at a time, one unless it is set.
logs="$(mktemp -d)"
pids=()
for zone in UTC Pacific/Apia Australia/Lord_Howe America/St_Johns; do
  test -f "/usr/share/zoneinfo/$zone"
  for locale in C.UTF-8 fr_FR.UTF-8; do
    while [ "$(jobs -rp | wc -l)" -ge "${HOST_MATRIX_JOBS:-1}" ]; do sleep 0.2; done
    printf '\nTesting with TZ=%s and LC_ALL=%s\n' "$zone" "$locale" > "$logs/${#pids[@]}"
    TZ="$zone" LANG="$locale" LC_ALL="$locale" "$@" >> "$logs/${#pids[@]}" 2>&1 &
    pids+=($!)
  done
done

status=0
for i in "${!pids[@]}"; do
  wait "${pids[$i]}" || status=1
  cat "$logs/$i"
done
exit "$status"
