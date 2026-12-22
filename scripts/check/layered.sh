#!/usr/bin/env bash
# Runs one step of the check, lint, docs or test, on what a plan names: the lines scripts/check/touched.py prints, in
# a file. A plan that says `all` runs the step whole, by its own script. Otherwise, in each workspace: docs on the
# crates that changed; Clippy and the tests on those and on the crates that depend on them, since a change can make a
# dependent's code fail Clippy as well as its tests; and a test file that changed while its crate didn't, unless its
# crate runs already as a dependent, Clippy and the tests of its own binary: of the modules the plan names, where it
# names modules alone.
# Each package is built with the features the full check gives it, where every member's dev-dependencies unify
# theirs, so that a target with required-features builds as it does there. CI's jobs and the agent's check:fast both
# run it.
#
# usage: scripts/check/layered.sh lint|docs|test PLAN [ARGS...]   ARGS go to nextest, for test
set -euo pipefail
[ $# -ge 2 ] || { sed -n '11p' "$0" >&2; exit 2; }
step=$1 plan=$(cat "$2")
shift 2
# shellcheck source=scripts/check/workspaces.sh
source "$(dirname "$0")/workspaces.sh"
top=$PWD
config="$top/.config/nextest.toml"
if grep -qx all <<<"$plan"; then
  exec "scripts/check/$step.sh" "$@"
fi

# The packages of the workspace at hand whose lines are of the kinds given, one each.
named() {
  awk -v w="$workspace" -v kinds="$1" 'index(" " kinds " ", " " $1 " ") && $2 == w && !seen[$3]++ { print $3 }' <<<"$plan"
}

# The arguments that select the packages given, with the features the whole workspace's resolve enables on each.
select_packages() {
  [ $# -gt 0 ] || return 0
  printf -- '-p\n%s\n' "$@"
  # jq, which every runner has; tr, since jq on Windows ends its lines with CRLF.
  cargo metadata --format-version 1 --locked | jq -r --args '
    (.workspace_members as $members | [.packages[] | select(.id as $id | $members | index($id)) | {key: .id, value: .name}]
      | from_entries) as $names
    | [.resolve.nodes[] | ($names[.id]) as $name | select($name != null and ($ARGS.positional | index($name)))
      | .features[] | "\($name)/\(.)"]
    | sort | select(length > 0) | "--features=" + join(",")' "$@" | tr -d '\r'
}

for workspace in native mikoshi; do
  cd "$top/$workspace"
  # read -r, a line at a time, not mapfile: macOS's own bash is 3.2.
  # Assigned first, so that a failure in one stops the step: package names hold no space.
  # shellcheck disable=SC2046
  changed=$(select_packages $(named crate))
  # shellcheck disable=SC2046
  either=$(select_packages $(named "crate dependent"))
  crates=() reached=()
  while read -r arg; do [ -z "$arg" ] || crates+=("$arg"); done <<<"$changed"
  while read -r arg; do [ -z "$arg" ] || reached+=("$arg"); done <<<"$either"
  dependents=" $(named dependent | tr '\n' ' ') "
  # Each binary once, with the modules of it that changed, joined by |, or nothing where it changed whole.
  files=$(awk -v w="$workspace" '$1 == "testfile" && $2 == w {
      key = $3 " " $4
      if (!(key in seen)) { seen[key] = 1; order[++n] = key }
      if (NF < 5) whole[key] = 1; else modules[key] = modules[key] (modules[key] == "" ? "" : "|") $5
    }
    END { for (i = 1; i <= n; i++) { k = order[i]; print k, ((k in whole) ? "" : modules[k]) } }' <<<"$plan")
  case "$step" in
    lint)
      if [ ${#reached[@]} -gt 0 ]; then
        echo "== $workspace: clippy on ${reached[*]}" >&2
        cargo clippy --locked --all-targets "${reached[@]}" -- -D warnings
      fi
      while read -r package name _; do
        [ -n "$package" ] || continue
        case "$dependents" in *" $package "*) continue ;; esac
        echo "== $workspace: clippy on $package's test $name" >&2
        one=$(select_packages "$package")
        # shellcheck disable=SC2086 # one argument a line, none with a space
        cargo clippy --locked $one --test "$name" -- -D warnings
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
      while read -r package name modules; do
        [ -n "$package" ] || continue
        case "$dependents" in *" $package "*) continue ;; esac
        echo "== $workspace: tests of $package's test $name${modules:+, modules $modules}" >&2
        one=$(select_packages "$package")
        # nextest names a module's tests by their path in the binary; its default filter still leaves stress out.
        only=()
        [ -z "$modules" ] || only=(-E "test(/^($modules)::/)")
        # shellcheck disable=SC2086 # one argument a line, none with a space
        cargo nextest run --locked --config-file "$config" $one --test "$name" ${only[@]+"${only[@]}"} "$@"
      done <<<"$files"
      ;;
    *) echo "layered: no step $step" >&2; exit 2 ;;
  esac
done
