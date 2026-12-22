#!/usr/bin/env bash
# Mutation testing of the lines the work changed, once a slice, at its end: cargo-mutants changes each changed line of
# a crate in each workspace the diff against origin/main reaches, one mutant at a time, and runs that workspace's
# tests against each. A mutant no test fails is MISSED: a change to that line that no test would see. It replaces the
# fault a builder injected by hand for each new test, with plant; it doesn't replace any test.
#
# usage: .agent/scripts/mutants.sh [BASE]   BASE defaults to origin/main.
#   MUTANTS_LIMIT, in seconds, bounds the whole run: 1200 unless set.
#   exit 0: every viable mutant was caught. 2: some were missed. 3: some timed out. 4: the tests fail without a
#   mutant. 1: the script or the run failed, or the time ran out; the summary says which.
#
# Like plant, it never touches the work: the work, with what isn't committed yet, is copied to .state/mutants/work,
# and cargo-mutants mutates that copy in place, building into .state/mutants/t, kept between runs. cargo-mutants' own
# copy holds one workspace alone, so a test that reads a file outside it doesn't build, and its jobs would share the
# top's target folder, which .cargo/config.toml names.
#
# A workspace's mutants meet that workspace's tests only: a platform crate tested from mikoshi/ alone shows MISSED.
# A new file isn't in the diff until `git add -N` names it. Each mutant rebuilds the test binaries that depend on its
# crate and runs the workspace's tests: about two minutes for a low crate in native/, measured on native-controls.
# The tests run as the check runs them, by the top's nextest settings, so the stress tests are left out (C10).
# The summary is in .state/mutants/summary.txt; each mutant's diff and log in .state/mutants/WORKSPACE/mutants.out/.
set -euo pipefail
top=$(git rev-parse --show-toplevel)
cd "$top"
base=$(git merge-base "${1:-origin/main}" HEAD)
state="$top/.state/mutants"
limit=${MUTANTS_LIMIT:-1200}
# Bounded in memory, since a mutant can fill it: a loop that never ends, or a limit that is gone. The run keeps to its
# own time, so this one is only a bound past it.
[ -n "${BOUNDED:-}" ] || exec .agent/scripts/bounded.sh --limit $((limit + 600)) "$top/.agent/scripts/mutants.sh" "$base"
mkdir -p "$state" "$top/.agent/tmp"
exec 9>"$state/busy"
flock -n 9 || { echo "mutants: another run is under way" >&2; exit 1; }

# The copy holds the work's files and nothing else: rsync's --files-from deletes nothing, so a file the work no
# longer has is removed from the copy here.
files="$state/files"
git ls-files -z --cached --others --exclude-standard | while IFS= read -r -d '' path; do
  if [ -e "$path" ] || [ -L "$path" ]; then printf '%s\0' "$path"; fi
done | sort -z >"$files"
mkdir -p "$state/work"
# A file is copied when its content differs, and dated now: with the work's own dates (rsync -a), Cargo took a build of
# the last run's last mutant for a build of the file it was put back to, and ran the tests on the mutant.
rsync -rlpD --checksum --from0 --files-from="$files" ./ "$state/work/"
(cd "$state/work" && find . -type f -printf '%P\0' | sort -z | comm -z -23 - "$files" | xargs -0r rm -f --)

export CARGO_TARGET_DIR="$state/t" TMPDIR="$top/.agent/tmp" NEXTEST_NO_TESTS=pass
summary="$state/summary.txt"
: >"$summary"
# The worst of the workspaces' outcomes, from best to worst: 0, 2 missed, 3 timed out, 4 the tests fail, 1 failed.
worst=0
worse() {
  local rank=" 0 2 3 4 1 "
  local now=${rank%% "$worst" *} new=${rank%% "$1" *}
  [ "${#new}" -le "${#now}" ] || worst=$1
}
deadline=$((SECONDS + limit))
for workspace in native mikoshi; do
  diff="$state/$workspace.diff"
  # cargo-mutants reads the a/ and b/ prefixes alone, whatever diff.mnemonicPrefix says.
  git diff --src-prefix=a/ --dst-prefix=b/ --relative="$workspace" "$base" -- "$workspace" >"$diff"
  [ -s "$diff" ] || continue
  out="$state/$workspace"
  rm -rf "$out"
  left=$((deadline - SECONDS))
  if [ "$left" -le 0 ]; then
    echo "mutants: the time ran out before $workspace" >>"$summary"
    worse 1
    continue
  fi
  echo "== $workspace: mutants of the lines in $diff, for up to ${left}s" >&2
  status=0
  timeout "$left" cargo mutants -d "$state/work/$workspace" --in-diff "$diff" --in-place \
    --test-workspace true --test-tool nextest --timeout 300 --no-shuffle -o "$out" \
    -- --config-file "$top/.config/nextest.toml" || status=$?
  results="$out/mutants.out"
  if [ ! -f "$results/caught.txt" ] && [ "$status" -eq 0 ]; then
    echo "$workspace: no mutant in the changed lines" >>"$summary"
    continue
  elif [ ! -f "$results/caught.txt" ]; then
    echo "mutants: $workspace ended without results, exit $status" >>"$summary"
    worse 1
    continue
  fi
  {
    [ "$status" -ne 124 ] || echo "mutants: $workspace's time ran out; what follows is what was tested"
    printf '%s: %s caught, %s missed, %s timed out, %s unviable\n' "$workspace" \
      "$(wc -l <"$results/caught.txt")" "$(wc -l <"$results/missed.txt")" \
      "$(wc -l <"$results/timeout.txt")" "$(wc -l <"$results/unviable.txt")"
    sed 's/^/  MISSED /' "$results/missed.txt"
    sed 's/^/  TIMEOUT /' "$results/timeout.txt"
  } >>"$summary"
  case "$status" in 0 | 2 | 3 | 4) worse "$status" ;; *) worse 1 ;; esac
done
[ -s "$summary" ] || echo "mutants: no crate's lines changed against $base" >"$summary"
cat "$summary"
exit "$worst"
