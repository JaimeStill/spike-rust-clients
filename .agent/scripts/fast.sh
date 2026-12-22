#!/usr/bin/env bash
# The check while working, layer by layer: what the work's diff against origin/main changed, by
# scripts/check/touched.py, decides what Clippy, the docs and the tests run on, by scripts/check/layered.sh, as CI's
# jobs do. The cheap steps, private, scripts, format, targets and deps, run whole: together they take seconds. Like the
# full check, it runs the suite and not the stress tests, which `mise run stress` runs. The full check, `mise run
# check`, still runs once before a push.
#
# usage: .agent/scripts/fast.sh [--own] [BASE]   BASE defaults to origin/main.
#   --own runs the tests of the crates that changed alone, and not of those that depend on them.
set -euo pipefail
own=0
if [ "${1:-}" = --own ]; then
  own=1
  shift
fi
top=$(git rev-parse --show-toplevel)
cd "$top"
base=$(git merge-base "${1:-origin/main}" HEAD)
lock="$(git rev-parse --git-common-dir)/mikoshi-build.lock"
mkdir -p .state/fast
plan=.state/fast/plan
python3 -I scripts/check/touched.py "$base" >"$plan"
[ "$own" -eq 0 ] || sed -i '/^dependent /d' "$plan"
sed 's/^/plan: /' "$plan" >&2

# The plan's table runs only when the plan is `all`, as a change to scripts/check/, the table included, makes it; CI's
# policy job runs it always, the backstop should touched.py ever fail to plan its own change.
grep -qx all "$plan" || export PLAN_TABLE=skip
for step in private scripts format; do
  "scripts/check/$step.sh"
done
unset PLAN_TABLE
# Runs "$@" under the build lock, within LIMIT seconds once the lock is held; the wait for it is bounded apart.
locked() {
  local limit=$1
  shift
  flock -w 3600 -E 75 "$lock" timeout "$limit" "$@" || {
    local status=$?
    [ "$status" -ne 75 ] || echo "fast: the build lock stayed held for an hour; $* didn't run" >&2
    return "$status"
  }
}
locked 900 scripts/check/targets.sh
locked 600 scripts/check/deps.sh
locked 1200 scripts/check/layered.sh lint "$plan"
locked 600 scripts/check/layered.sh docs "$plan"
locked 1800 scripts/check/layered.sh test "$plan"
