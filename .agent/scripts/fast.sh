#!/usr/bin/env bash
# The check while working, layer by layer: what the work's diff against origin/main changed, by
# scripts/check/touched.py, decides what Clippy, the docs and the tests run on, by scripts/check/layered.sh, as CI's
# jobs do. The cheap steps, private, scripts, format and names, run whole. Like the full check, it runs the suite and not the
# stress tests, which `mise run stress` runs. CI runs the full check, on the draft: so what compiles for the web and iOS is
# left to it, and so is macOS and Windows, but for the lint of a crate whose change meets the system. That lint
# doesn't see a file that only its `mod` line ties to a system, nor the crates that depend on the changed one. The bans between
# layers run here only where a manifest, a lock or the bans themselves changed (docs/decisions/0019-economical-tests.md).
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
# A step of layered.sh takes the lane only where the plan holds a line of the kinds that the step runs on.
layered() { ! grep -qE "^($1)( |\$)" "$plan" || bounded "$2" scripts/check/layered.sh "$3" "$plan"; }
layered 'all|crate|dependent' 1200 lint

# An import that only Linux uses passes here and fails CI for macOS and Windows. So a crate is linted for them where a file
# of it that changed has a condition on the system, as it stands or in the base. Any other crate costs nothing.
systems() {
  local path crate
  { git diff --name-only --no-renames "$base" -- native mikoshi; git ls-files --others --exclude-standard -- native mikoshi; } |
    while IFS= read -r path; do
      crate=$(cut -d/ -f1,2 <<<"$path")
      [[ $path =~ \.(rs|toml)$ ]] && [ -f "$crate/Cargo.toml" ] || continue
      ! { cat "$path"; git show "$base:$path"; } 2>/dev/null | grep -E 'target_(os|family)|cfg.*\b(unix|windows)\b' >/dev/null ||
        echo "${crate#*/}"
    done | sort -u
}
for crate in $(systems); do
  code=0
  .agent/scripts/bounded.sh --light scripts/check/targets.sh "$crate" 2>&1 | tee .state/fast/systems >&2 || code=$?
  [ "$code" -ne 0 ] || continue
  [ "$code" -ne 124 ] ||
    echo "fast: the lint of $crate for macOS and Windows ran out of time; what was built stays, so run this again" >&2
  # Cargo's own 101 without a crate of ours named is a dependency that needs the system's own tools. Anything else, the
  # lane's ends among them, ends the check.
  [ "$code" -eq 101 ] && ! grep -qE 'could not compile .(native|mikoshi)-' .state/fast/systems || exit "$code"
  echo "fast: $crate can't be linted for macOS and Windows here; CI answers" >&2
done
layered 'all|crate' 600 docs
layered 'all|crate|dependent' 1800 test
