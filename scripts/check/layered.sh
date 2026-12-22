#!/usr/bin/env bash
# Runs one step of the check, lint, docs or test, on what a plan names: the lines scripts/check/touched.py prints, in
# a file. A plan that says `all` runs the step whole, by its own script. Otherwise, in each workspace: Clippy and docs
# on the crates that changed; the tests of those and of the crates that depend on them; and a test file that changed
# alone, Clippy and its own binary's tests. CI's jobs and the agent's check:fast both run it.
#
# usage: scripts/check/layered.sh lint|docs|test PLAN [ARGS...]   ARGS go to nextest, for test
set -euo pipefail
[ $# -ge 2 ] || { sed -n '7p' "$0" >&2; exit 2; }
step=$1 plan=$(cat "$2")
shift 2
# shellcheck source=scripts/check/workspaces.sh
source "$(dirname "$0")/workspaces.sh"
top=$PWD
config="$top/.config/nextest.toml"
if grep -qx all <<<"$plan"; then
  exec "scripts/check/$step.sh" "$@"
fi
for workspace in native mikoshi; do
  # read -a, not mapfile: macOS's own bash is 3.2.
  read -r -a crates <<<"$(awk -v w="$workspace" '$1 == "crate" && $2 == w { printf "-p %s ", $3 }' <<<"$plan")"
  read -r -a reached <<<"$(awk -v w="$workspace" '($1 == "crate" || $1 == "dependent") && $2 == w { printf "-p %s ", $3 }' <<<"$plan")"
  files=$(awk -v w="$workspace" '$1 == "testfile" && $2 == w { print $3, $4 }' <<<"$plan")
  cd "$top/$workspace"
  case "$step" in
    lint)
      if [ ${#crates[@]} -gt 0 ]; then
        echo "== $workspace: clippy on ${crates[*]}" >&2
        cargo clippy --locked --all-targets "${crates[@]}" -- -D warnings
      fi
      while read -r package name; do
        [ -n "$package" ] || continue
        echo "== $workspace: clippy on $package's tests/$name.rs" >&2
        cargo clippy --locked -p "$package" --test "$name" -- -D warnings
      done <<<"$files"
      ;;
    docs)
      if [ ${#crates[@]} -gt 0 ]; then
        echo "== $workspace: docs of ${crates[*]}" >&2
        cargo doc --no-deps --locked "${crates[@]}"
      fi
      ;;
    test)
      if [ ${#reached[@]} -gt 0 ]; then
        echo "== $workspace: tests of ${reached[*]}" >&2
        cargo nextest run --locked --config-file "$config" --no-tests=pass "${reached[@]}" "$@"
      fi
      while read -r package name; do
        [ -n "$package" ] || continue
        echo "== $workspace: tests of $package's tests/$name.rs" >&2
        cargo nextest run --locked --config-file "$config" -p "$package" --test "$name" "$@"
      done <<<"$files"
      ;;
    *) echo "layered: no step $step" >&2; exit 2 ;;
  esac
done
