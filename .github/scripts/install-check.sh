#!/usr/bin/env bash
# SPDX-FileCopyrightText: 2026 Karthik P
# SPDX-License-Identifier: MIT
# Usage: install-check.sh INDEX_URL VERSION
#
# Installs workclock VERSION from the index with `uv pip install` and with
# `uv add`, and checks that each import reports that version.
set -euo pipefail
index="$1"
version="${2/-rc./rc}"
check='import workclock; print(workclock.__version__)'
cd "$(mktemp -d)"

uv venv --python 3.11 venv
source venv/bin/activate 2>/dev/null || source venv/Scripts/activate
# A new upload can take a few minutes to show up in the index, and one server of
# the index can have it before another does.
install() {
  for attempt in $(seq 10); do
    "$@" --no-cache "workclock==$version" && return
    [ "$attempt" -lt 10 ] || return 1
    sleep 30
  done
}
install uv pip install --index-url "$index"
test "$(python -c "$check")" = "$version"
deactivate

uv init --bare --python 3.13 project
cd project
install uv add --default-index "$index"
test "$(uv run python -c "$check")" = "$version"
