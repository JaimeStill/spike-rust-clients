#!/usr/bin/env bash
# Runs one step of the check, lint, docs or test, on what a plan names: the lines scripts/check/touched.py prints, in
# a file. A plan that says `all` runs the step whole, by its own script. Otherwise, in each workspace: docs on the
# crates that changed; Clippy and the tests on those and on the crates that depend on them, since a change can make a
# dependent's code fail Clippy as well as its tests.
# Each package is built with the features the full check gives it, where every member's dev-dependencies unify
# theirs, so that a target with required-features builds as it does there. CI's jobs and the agent's check:fast both
# run it.
# CHECK_EXCLUDE names crates that the step test leaves out, as test.sh does.
#
# usage: scripts/check/layered.sh lint|docs|test PLAN [ARGS...]   ARGS go to nextest, for test
set -euo pipefail
[ $# -ge 2 ] || { sed -n '/^# usage:/p' "$0" >&2; exit 2; }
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

case "$step" in
  lint | test) kinds="crate dependent" ;;
  docs) kinds=crate ;;
  *) echo "layered: no step $step" >&2; exit 2 ;;
esac
if [ "$step" = test ]; then
  begin_left_out
  for crate in ${CHECK_EXCLUDE:-}; do
    ! grep -q " $crate$" <<<"$plan" || echo "== not tested here, on this system: $crate" >&2
    plan=$(awk -v crate="$crate" '$3 != crate' <<<"$plan")
  done
fi
# As workspaces.sh does: a failure in native/ doesn't keep mikoshi/ from its turn.
failed=
for workspace in native mikoshi; do
  cd "$top/$workspace"
  # Assigned first, so that a failure in one stops the step: package names hold no space.
  # shellcheck disable=SC2046
  selected=$(select_packages $(named "$kinds"))
  [ -n "$selected" ] || continue
  # read -r, a line at a time, not mapfile: macOS's own bash is 3.2.
  crates=()
  while read -r arg; do crates+=("$arg"); done <<<"$selected"
  echo "== $workspace: $step of ${crates[*]}" >&2
  case "$step" in
    lint) cargo clippy --locked --all-targets "${crates[@]}" -- -D warnings || failed=${failed:-$?} ;;
    docs) cargo doc --no-deps --locked "${crates[@]}" || failed=${failed:-$?} ;;
    test) cargo nextest run --locked --config-file "$config" --no-tests=pass "${crates[@]}" "$@" || failed=${failed:-$?} ;;
  esac
done
exit "${failed:-0}"
