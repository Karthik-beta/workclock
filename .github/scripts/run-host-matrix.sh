#!/usr/bin/env bash
# SPDX-FileCopyrightText: 2026 Karthik P
# SPDX-License-Identifier: MIT

set -euo pipefail

sudo localedef -i fr_FR -f UTF-8 fr_FR.UTF-8

for zone in UTC Pacific/Apia Australia/Lord_Howe America/St_Johns; do
  test -f "/usr/share/zoneinfo/$zone"
  for locale in C.UTF-8 fr_FR.UTF-8; do
    printf '\nTesting with TZ=%s and LC_ALL=%s\n' "$zone" "$locale"
    TZ="$zone" LANG="$locale" LC_ALL="$locale" "$@"
  done
done
