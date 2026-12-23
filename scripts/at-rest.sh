#!/usr/bin/env bash
# Refuses when a job of bounded.sh runs, or waits to, on the work in the folder given: someone is still at it. The push
# hook asks, so that the lead doesn't push a commit that its author hasn't handed over. It sees a job and not an author
# who is editing, so context/leading.md's rule stands beside it. Linux alone: elsewhere it passes.
#
# usage: scripts/at-rest.sh FOLDER
set -euo pipefail
# A hook is run with git's variables set to its own repository, which would answer for every folder.
# shellcheck disable=SC2046
unset $(git rev-parse --local-env-vars)
top="$(git -C "${1:?at-rest takes a folder}" rev-parse --show-toplevel)"
for run in $(pgrep -f '^bash [^ ]*bounded\.sh( |$)' || true); do
  at="$(readlink "/proc/$run/cwd" 2>/dev/null)" || continue
  # Asked of git, since the worktrees stand in folders beneath the main one.
  if [ "$(git -C "$at" rev-parse --show-toplevel 2>/dev/null)" = "$top" ]; then
    echo "at-rest: a heavy job is on this work (process $run); push once it has ended and its author is done" >&2
    exit 1
  fi
done
