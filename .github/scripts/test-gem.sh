#!/usr/bin/env bash
# SPDX-FileCopyrightText: 2026 Karthik P
# SPDX-License-Identifier: MIT
# Usage: test-gem.sh GEMS GENERATED_CASES
#
# Installs this platform's gem from the directory GEMS into the current Ruby,
# tests it, and replays the shared fixture and the generated cases.
set -euo pipefail

case "$RUNNER_OS-$RUNNER_ARCH" in
  Linux-X64) platform=x86_64-linux-gnu ;;
  Linux-ARM64) platform=aarch64-linux-gnu ;;
  macOS-ARM64) platform=arm64-darwin ;;
  Windows-X64) platform=x64-mingw-ucrt ;;
  *) echo "::error::no gem for $RUNNER_OS-$RUNNER_ARCH"; exit 1 ;;
esac
ruby --version
# From the gems' directory, so a Windows path never reaches `gem`.
(cd "$1" && gem install --local ./workclock-*-"$platform".gem)

python="$(command -v python3 || command -v python)"
directory="$RUNNER_TEMP/conformance"
fixed="$directory/workclock-conformance.jsonl"
generated="$2"
"$python" tests/fixtures/conformance.py flatten "$directory"
WORKCLOCK_INSTALLED=1 ruby ruby/test/test.rb \
  "$fixed" "$directory/fixed.ruby.jsonl" \
  "$generated" "$directory/generated.ruby.jsonl"
"$python" tests/fixtures/conformance.py check "$fixed" "$directory/fixed.ruby.jsonl"
"$python" tests/fixtures/conformance.py check "$generated" "$directory/generated.ruby.jsonl" \
  --count "$CONFORMANCE_COUNT"
