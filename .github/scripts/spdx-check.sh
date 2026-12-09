#!/usr/bin/env bash
# SPDX-FileCopyrightText: 2026 Karthik P
# SPDX-License-Identifier: MIT
# Fails when a tracked source file has no SPDX license identifier.
set -euo pipefail
missing="$(git ls-files -z '*.rs' '*.py' '*.pyi' '*.ts' '*.tsx' '*.js' '*.mjs' '*.cjs' '*.sh' \
  | xargs -0 grep -L 'SPDX-License-Identifier: MIT' || true)"
if [ -n "$missing" ]; then
  echo "::error::source files without an SPDX header:"
  echo "$missing"
  exit 1
fi
