#!/usr/bin/env bash
# SPDX-FileCopyrightText: 2026 Karthik P
# SPDX-License-Identifier: MIT
#
# Applies verification/controls/<proof>.patch, which breaks the code under one
# Kani proof, and passes only if the proof then fails.
set -euo pipefail

proof=$1
patch=verification/controls/$proof.patch
git apply "$patch"
status=0
output=$(cargo kani --package workclock --exact --harness "proofs::$proof" 2>&1) || status=$?
git apply --reverse "$patch"

# A patch that does not compile also fails, but proves nothing.
if [[ $status -ne 0 && $output == *"VERIFICATION:- FAILED"* ]]; then
  echo "$proof fails on the broken code, as it should"
else
  echo "$output"
  echo "::error::$proof did not fail on the code $patch breaks"
  exit 1
fi
