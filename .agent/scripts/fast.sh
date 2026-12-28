#!/usr/bin/env bash
# The check while working, layer by layer: what the work's diff against origin/main changed, by
# scripts/check/touched.py, decides what Clippy, the docs and the tests run on, by scripts/check/layered.sh, as CI's
# jobs do. The cheap steps, private, scripts, format and names, run whole. Like the full check, it runs the suite and not the
# stress tests, which `mise run stress` runs. CI runs the full check, on the draft: so what compiles for another system,
# the web, iOS, macOS and Windows, is left to it, and the bans between layers run here only where a manifest, a lock or
# the bans themselves changed (docs/decisions/0019-economical-tests.md).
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
mkdir -p .state/fast
plan=.state/fast/plan
python3 -I scripts/check/touched.py "$base" >"$plan"
[ "$own" -eq 0 ] || sed -i '/^dependent /d' "$plan"
sed 's/^/plan: /' "$plan" >&2

# The scripts' own tests, the plan's table among them, run only when a script changed or the plan is `all`; CI's policy
# job runs them always.
scripts=(scripts .agent/scripts)
changed=$(git diff --name-only "$base" -- "${scripts[@]}" && git ls-files --others --exclude-standard -- "${scripts[@]}")
[ -n "$changed" ] || grep -qx all "$plan" || export PLAN_TABLE=skip
for step in private scripts format names; do
  "scripts/check/$step.sh"
done
unset PLAN_TABLE
bounded() { .agent/scripts/bounded.sh --limit "$@"; }
manifests=(':(glob)**/Cargo.toml' ':(glob)**/Cargo.lock' ':(glob)**/deny.toml' scripts/check/deps.sh)
changed=$(git diff --name-only "$base" -- "${manifests[@]}" && git ls-files --others --exclude-standard -- "${manifests[@]}")
[ -z "$changed" ] || bounded 600 scripts/check/deps.sh
bounded 1200 scripts/check/layered.sh lint "$plan"
bounded 600 scripts/check/layered.sh docs "$plan"
bounded 1800 scripts/check/layered.sh test "$plan"
