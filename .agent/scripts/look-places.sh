#!/usr/bin/env bash
# Holds the client's screens to an earlier commit's: where everything stands on them, or how long a frame takes. A page
# that is laid out anew passes both (docs/decisions/0014-layout.md).
#
# usage: .agent/scripts/look-places.sh COMMIT [SCREEN...]            mise run look:places
#        .agent/scripts/look-places.sh --frames COMMIT [SCREEN...]   mise run look:frames
#
# SCREEN is a name that LOOK_SCREEN takes (mikoshi/mikoshi-preview/src/lib.rs), after more of the preview's state where
# that is wanted, as BENCH_COPIES=200,main. Without any, a session's are taken. Each is opened in 25 windows at two text
# sizes, and what differs by more than 2 units is listed, the largest first. A state that the commit doesn't have is said,
# and neither compared nor timed there. What moved is for a person to judge, and ends with 0: it may have been meant. It ends
# with 1 where it can't be judged: nothing was compared, a side ran no test, or the two hold different windows.
# The frames are timed in a release build, three times by turns: each beside the other's, never beside another day's.
#
# The commit is measured by this work's places.rs, or by its own where only the imports differ.
# The commit gets a worktree in .agent/scratch/places-base, which goes at the end. It builds in .state/places/t, which
# stays, and this work in target/. What was found is in a new folder in .state/places/ each time. It takes the build
# lock for each build, and for each side; what is timed takes both lanes.
set -euo pipefail
root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$root"
what=places
if [ "${1:-}" = --frames ]; then
  what=frames
  shift
fi
[ $# -gt 0 ] || { sed -n '/^# usage:/,/^set /{/^#/p}' "$0" >&2; exit 2; }
commit=$(git rev-parse --verify --quiet "$1^{commit}") || { echo "look-places: no commit $1" >&2; exit 2; }
echo "compared with $commit"
shift
if [ $# -gt 0 ]; then
  screens=("$@")
elif [ "$what" = frames ]; then
  screens=("BENCH_COPIES=200,main" asking agents)
else
  screens=(main long working failing asking chosen doubted asking-side strange agents eight-agents eight-agents-long
    eight-agents-summer agent-unread agent-lost agent-nobody empty loading failed unsent gone cut-off item results)
fi

mkdir -p .agent/scratch .agent/tmp .state/places
out="$root/$(mktemp -d ".state/places/$what-XXXXXX")"
mkdir "$out/here" "$out/base"
base="$root/.agent/scratch/places-base"
leave() { git worktree remove --force "$base" 2>/dev/null || true; }
leave
trap leave EXIT
git worktree add --quiet --force --detach "$base" "$commit"
for settings in mise.toml mise.agent.toml; do mise trust --quiet "$base/$settings"; done
own=mikoshi/mikoshi-preview/src
# This work's own in both, so that both are looked at alike. Where only the imports differ, a crate has moved since, and
# the commit keeps its own.
without_imports() { grep -v '^use ' "$1"; }
if ! [ -f "$base/$own/places.rs" ] ||
  ! cmp -s <(without_imports "$own/places.rs") <(without_imports "$base/$own/places.rs"); then
  cp "$own/places.rs" "$base/$own/places.rs"
fi
grep -q '^mod places;' "$base/$own/lib.rs" || printf '\n#[cfg(test)]\nmod places;\n' >>"$base/$own/lib.rs"

unset CARGO_TARGET_DIR
export TMPDIR="$root/.agent/tmp"
bounded="$root/.agent/scripts/bounded.sh"
profile=() lane=()
if [ "$what" = frames ]; then
  profile=(--release) lane=(--alone)
fi
# Builds a side's tests in a target folder of its own, and says where the program of them is.
build() {
  (cd "$1/mikoshi" && CARGO_TARGET_DIR=$2 "$bounded" cargo test --locked "${profile[@]}" -p mikoshi-preview --lib --no-run \
    --message-format=json 2>"$out/build.log") |
    python3 -I -c 'import json, sys
for line in sys.stdin:
    it = json.loads(line)
    if it.get("executable") and it["target"]["name"] == "mikoshi_preview": print(it["executable"])'
}
# Runs a side over all the screens under one lock, since each takes a second or two.
# shellcheck disable=SC2016 # the inner shell expands these
each='set -euo pipefail
what=$1 side=$2 out=$3 program=$4
shift 4
# One that has no such test ends well too, having run none. A state that only the base lacks is left out.
run() {
  local log=$2
  if ! env "${state[@]}" "$program" --ignored --exact "places::$1" --nocapture >"$log" 2>&1; then
    [ "$side" = base ] && grep -q "no screen " "$log" && return 1
    tail -n 30 "$log" >&2
    exit 1
  fi
  grep -q "^test result: ok. 1 passed" "$log" || { echo "look-places: $side ran no test, see $log" >&2; exit 1; }
}
for screen in "$@"; do
  IFS=, read -ra state <<<"$screen"
  state[-1]="LOOK_SCREEN=${state[-1]}"
  if [ "$what" = frames ]; then
    log=$(mktemp "$out/$side/$screen.XXXXXX")
    if run how_long_a_frame_takes "$log"; then sed -n "s/^.*FRAME /$side $screen /p" "$log" >>"$out/all"; fi
    continue
  fi
  for text in Regular Largest; do
    to="$out/$side/$screen-$text.tsv"
    PREVIEW_TEXT=$text PLACES_TO=$to run where_everything_stands "$to.log" || true
  done
done'
program_of() { build "$@" || { echo "look-places: $1 doesn't build" >&2; tail -n 30 "$out/build.log" >&2; return 1; }; }
base_program=$(program_of "$base" "$root/.state/places/t")
here_program=$(program_of "$root" "$root/target")
[ -n "$base_program" ] && [ -n "$here_program" ] || { tail -n 30 "$out/build.log" >&2; exit 1; }
turns=1
[ "$what" = places ] || turns=3
for ((turn = 1; turn <= turns; turn++)); do
  (cd "$base/mikoshi/mikoshi-preview" && "$bounded" "${lane[@]}" bash -c "$each" each "$what" base "$out" "$base_program" "${screens[@]}")
  (cd "$root/mikoshi/mikoshi-preview" && "$bounded" "${lane[@]}" bash -c "$each" each "$what" here "$out" "$here_program" "${screens[@]}")
done
code=0
python3 -I .agent/scripts/look-places.py "$what" "$out" || code=$?
echo "look-places: ${out#"$root/"}"
exit "$code"
