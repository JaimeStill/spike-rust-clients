#!/usr/bin/env bash
# Holds the client's screens to an earlier commit's: where everything stands on them, or how long a frame takes. A page
# that is laid out anew passes both (docs/decisions/0014-layout.md).
#
# usage: .agent/scripts/look-places.sh COMMIT [SCREEN...]            mise run look:places
#        .agent/scripts/look-places.sh --frames COMMIT [SCREEN...]   mise run look:frames
#
# SCREEN is a name that LOOK_SCREEN takes (mikoshi/mikoshi-preview/src/lib.rs), after more of the preview's state where
# that is wanted, as BENCH_COPIES=200,main. Without any, a session's are taken. Each is opened in 25 windows at two text
# sizes, and what differs by more than 2 units is listed, the largest first. A screen that the commit doesn't have is said.
# The frames are timed in a release build, three times by turns: each beside the other's, never beside another day's.
#
# The commit gets a worktree in .agent/scratch/places-base, which goes at the end; both are built in target/. What was
# found is in a new folder in .state/places/ each time. Each run takes the build lock by itself.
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
git worktree add --quiet --detach "$base" "$commit"
for settings in mise.toml mise.agent.toml; do mise trust --quiet "$base/$settings"; done
own=mikoshi/mikoshi-preview/src
# This work's own in both, so that both are looked at alike.
cp "$own/places.rs" "$base/$own/places.rs"
grep -q '^mod places;' "$base/$own/lib.rs" || printf '\n#[cfg(test)]\nmod places;\n' >>"$base/$own/lib.rs"

export CARGO_TARGET_DIR="$root/target" TMPDIR="$root/.agent/tmp"
profile=()
[ "$what" = places ] || profile=(--release)
# run TREE TEST [NAME=VALUE...]
run() {
  local tree="$1" test="$2"
  shift 2
  (cd "$tree/mikoshi" && env "$@" "$root/.agent/scripts/bounded.sh" cargo test --quiet --locked "${profile[@]}" \
    -p mikoshi-preview --lib -- --ignored --exact "places::$test" --nocapture)
}

turns=1
[ "$what" = places ] || turns=3
for ((turn = 1; turn <= turns; turn++)); do
  for side in base here; do
    tree=$root
    [ "$side" = here ] || tree=$base
    for screen in "${screens[@]}"; do
      IFS=, read -ra state <<<"$screen"
      state[-1]="LOOK_SCREEN=${state[-1]}"
      if [ "$what" = frames ]; then
        run "$tree" how_long_a_frame_takes "${state[@]}" 2>&1 | tee -a "$out/$side.log" |
          sed -n "s/^.*FRAME /$side $screen /p" | tee -a "$out/all"
        continue
      fi
      for text in Regular Largest; do
        to="$out/$side/$screen-$text.tsv"
        if ! run "$tree" where_everything_stands "${state[@]}" PREVIEW_TEXT="$text" PLACES_TO="$to" >"$to.log" 2>&1; then
          if [ "$side" = base ] && grep -q "no screen '" "$to.log"; then continue; fi
          tail -n 30 "$to.log" >&2
          exit 1
        fi
      done
    done
  done
done
python3 -I .agent/scripts/look-places.py "$what" "$out"
echo "look-places: ${out#"$root/"}"
