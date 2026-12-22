#!/usr/bin/env bash
# The check while working: what the work's diff against origin/main touches, and nothing else. Formatting and Clippy
# on the crates that changed, the tests of those and of every crate that depends on them, in whichever workspace each
# is, and the scripts step when a script, a task or a workflow changed. The full check, `mise run check`, still runs
# once before a push.
#
# usage: .agent/scripts/fast.sh [BASE]   BASE defaults to origin/main; the diff is from where the work left it.
set -euo pipefail
top=$(git rev-parse --show-toplevel)
cd "$top"
base=$(git merge-base "${1:-origin/main}" HEAD)
lock="$(git rev-parse --git-common-dir)/mikoshi-build.lock"
config="$top/.config/nextest.toml"
touched=$(python3 -I .agent/scripts/touched.py "$base")

scripts/check/private.sh
if grep -qx scripts <<<"$touched"; then
  scripts/check/scripts.sh
fi
if grep -q '^other ' <<<"$touched"; then
  echo "check:fast: these aren't covered here, the full check covers them:" >&2
  sed -n 's/^other /  /p' <<<"$touched" >&2
fi
if grep -qx deps <<<"$touched"; then
  echo "check:fast: a manifest or deny.toml changed; the full check's deps step covers it" >&2
fi

ran=0
for workspace in native mikoshi; do
  mapfile -t crates < <(awk -v w="$workspace" '$1 == "crate" && $2 == w { print "-p"; print $3 }' <<<"$touched")
  mapfile -t tests < <(awk -v w="$workspace" '$1 == "test" && $2 == w { print "-p"; print $3 }' <<<"$touched")
  [ ${#crates[@]} -gt 0 ] || [ ${#tests[@]} -gt 0 ] || continue
  ran=1
  cd "$top/$workspace"
  if [ ${#crates[@]} -gt 0 ]; then
    echo "== $workspace: fmt and clippy on ${crates[*]}" >&2
    cargo fmt --check "${crates[@]}"
    timeout 1200 flock "$lock" cargo clippy --locked --all-targets "${crates[@]}" -- -D warnings
  fi
  if [ ${#tests[@]} -gt 0 ]; then
    echo "== $workspace: tests of ${tests[*]}" >&2
    timeout 1800 flock "$lock" cargo nextest run --locked --config-file "$config" --no-tests=pass "${tests[@]}"
  fi
  cd "$top"
done
[ "$ran" -eq 1 ] || echo "check:fast: no crate changed against $base" >&2
