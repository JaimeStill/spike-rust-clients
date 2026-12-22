#!/usr/bin/env bash
# Says, for a workflow's GitHub output, whether a pull request changes a path the workflow cares about: run=true or
# run=false. Each path-bound workflow runs on every pull request, so that its gate job always reports and can be a
# required check; its other jobs run only when this says so. Anything but a pull request runs.
#
# usage: scripts/changed.sh REGEX   an extended regular expression, matched against each changed path from the top
# The pull request's merge commit is checked out with its parent, fetch-depth 2: its first parent is the base.
set -euo pipefail
[ $# -eq 1 ] || { sed -n '6p' "$0" >&2; exit 2; }
if [ "${GITHUB_EVENT_NAME:-}" != pull_request ]; then
  echo run=true
  exit 0
fi
changed=$(git diff --name-only HEAD^1 HEAD)
if matched=$(grep -E "$1" <<<"$changed"); then
  printf 'changed.sh: %s\n' "$matched" >&2
  echo run=true
else
  echo "changed.sh: no changed path matches $1" >&2
  echo run=false
fi
