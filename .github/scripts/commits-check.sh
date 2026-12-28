#!/usr/bin/env bash
# SPDX-FileCopyrightText: 2026 Karthik P
# SPDX-License-Identifier: MIT
# Checks the titles or the sign-off of the commits in BASE..HEAD, by default the
# commits that main does not have. CI also sets FORK and OPENED_BY.
set -euo pipefail
BASE="${BASE:-$(git merge-base origin/main HEAD)}"
HEAD="${HEAD:-HEAD}"

case "${1:-}" in
  titles)
    pattern='((feat|fix|docs|test|refactor|perf|build|ci|chore|style|revert)(\([^()]+\))?!?: [^ ]|Revert ")'
    log="$(git log --format='%h %s' "$BASE..$HEAD")"
    echo "Checking $(git rev-list --count "$BASE..$HEAD") commits in $BASE..$HEAD"
    bad="$(grep -vE "^[0-9a-f]+ ($pattern)" <<< "$log" || true)"
    if [ -n "$bad" ] && [ "${FORK:-}" = true ]; then
      echo "::notice::Nothing to do: a maintainer rewords these commit titles before merging."
      echo "$bad"
    elif [ -n "$bad" ]; then
      echo "::error::These commits do not follow Conventional Commits (see CONTRIBUTING.md):"
      echo "$bad"
      echo "A merge commit from updating the branch fails too; rebase instead."
      exit 1
    fi
    ;;
  sign-off)
    bad=""
    for c in $(git rev-list "$BASE..$HEAD"); do
      author="$(git log -1 --format='%an <%ae>' "$c")"
      # Dependabot signs off with another address than it commits with.
      if [ "${OPENED_BY:-}" = 'dependabot[bot]' ] &&
        [ "$author" = 'dependabot[bot] <49699333+dependabot[bot]@users.noreply.github.com>' ]; then
        author='dependabot[bot] <support@github.com>'
      fi
      if ! git log -1 --format='%(trailers:key=Signed-off-by,valueonly)' "$c" | grep -qxF "$author"; then
        bad+="$(git log -1 --format='%h %s' "$c")"$'\n'
      fi
    done
    if [ -n "$bad" ]; then
      echo "::error::These commits lack 'Signed-off-by: <author>' (see CONTRIBUTING.md#sign-off):"
      printf '%s' "$bad"
      echo "Add it with: git rebase --signoff $BASE"
      exit 1
    fi
    ;;
  *)
    echo "usage: commits-check.sh titles|sign-off" >&2
    exit 2
    ;;
esac
