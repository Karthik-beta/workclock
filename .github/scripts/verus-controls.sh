#!/usr/bin/env bash
# SPDX-FileCopyrightText: 2026 Karthik P
# SPDX-License-Identifier: MIT
#
# Applies each patch in verification/controls/verus, which breaks proved code,
# and passes only if Verus then rejects every one.
set -euo pipefail

accepted=0
for patch in verification/controls/verus/*.patch; do
  git apply "$patch"
  status=0
  output=$(cd verification && cargo verus verify --locked --fwd-verus-args-to roots -- --no-cheating 2>&1) || status=$?
  git apply --reverse "$patch"

  # A patch that does not compile also fails, but proves nothing.
  if [[ $status -ne 0 && $output =~ verified,\ [1-9][0-9]*\ errors ]]; then
    echo "rejected, as it should be: $patch (${BASH_REMATCH[0]})"
  else
    echo "$output"
    echo "::error::Verus did not reject the code $patch breaks"
    accepted=1
  fi
done
exit "$accepted"
