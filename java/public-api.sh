#!/usr/bin/env bash
# SPDX-FileCopyrightText: 2026 Karthik P
# SPDX-License-Identifier: MIT
# Usage: java/public-api.sh <workclock.jar>
# Lists the public classes of the jar with their public members.
set -euo pipefail

jar --list --file "$1" | sed -n 's|\.class$||p' | tr / . | LC_ALL=C sort \
  | xargs javap -public -cp "$1" \
  | awk '/^Compiled from/ {next} /\{$/ {shown = /^public/} shown'
