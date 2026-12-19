#!/usr/bin/env bash
# Takes every frame measurement README.md names. Run it from the repository's root, on Linux, with
# the render node of a GPU that sway can start on, or without one for software rendering alone. With
# `lengths` after the node, it takes only the long conversations, on that GPU.
#
# LOOK_TARGET names another target for the same program. One that doesn't build can run while the
# build lock is held, which keeps other builds from disturbing the numbers: set HOLD_LOCK=1 too.
set -euo pipefail

node=${1:-}
only=${2:-}
target=${LOOK_TARGET:-gpui-measure}
lock="$(git rev-parse --git-common-dir)/mikoshi-build.lock"
hold=()
if [ -n "${HOLD_LOCK:-}" ]; then hold=(flock "$lock"); fi
program=bakeoff/gpui/target/measure/release/bakeoff-gpui

# processor NAME FROM: the processor time the program takes from FROM seconds after it starts, and
# its resident memory at the end.
processor() {
  local pid='' ticks=0 first='' last=0 memory=0 start
  until pid=$(pgrep -u "$USER" -fx "$program"); do sleep 0.05; done
  start=$EPOCHREALTIME
  while ticks=$(awk '{print $14 + $15}' "/proc/$pid/stat" 2>/dev/null) && [ -n "$ticks" ]; do
    last=$ticks
    memory=$(awk '/^VmRSS/ {print int($2 / 1024)}' "/proc/$pid/status" 2>/dev/null) || true
    if [ -z "$first" ] && awk "BEGIN{exit !($EPOCHREALTIME - $start > $2)}"; then first=$ticks; fi
    sleep 0.1
  done
  awk "BEGIN{printf \"$1, processor time from ${2}s: %.2f s, resident ${memory:-0} MiB\n\", ($last - $first) / $(getconf CLK_TCK)}"
}

# run NAME SCREEN KIND WAIT FROM [look's options]
run() {
  local name=$1 screen=$2 kind=$3 wait=$4 from=$5 counter
  shift 5
  processor "$name" "$from" &
  counter=$!
  "${hold[@]}" mise run look -- "$target" "$screen" --name "$name" --width 1280 --theme light --timeout 60 \
    --env "LOOK_MEASURE=$kind" --step "wait $wait" "$@" >/dev/null
  wait "$counter"
  sed "s/^/$name: /" ".agent/shots/$target/$name/1280-light.log"
}

# all PREFIX [look's options]
all() {
  local prefix=$1 turn copies
  shift
  for turn in 1 2 3; do
    run "$prefix-scroll-$turn" main scroll 25 1.7 "$@"
    run "$prefix-live-$turn" live stream 23 3.5 "$@"
  done
  run "$prefix-live-held" live stream 23 3.5 --env LOOK_HOLD=5 "$@"
  lengths "$prefix" "$@"
}

# lengths PREFIX [look's options]: the stream is held for five seconds, which sets startup apart.
lengths() {
  local prefix=$1 turn copies
  shift
  for turn in 1 2 3; do
    for copies in 5 50 200; do
      run "$prefix-one-message-$copies-$turn" live stream 23 3.5 --env LOOK_HOLD=5 \
        --env "LOOK_EARLIER=$copies" "$@"
      run "$prefix-own-messages-$copies-$turn" live stream 23 3.5 --env LOOK_HOLD=5 \
        --env "LOOK_EARLIER=$copies" --env LOOK_SPLIT=1 "$@"
    done
  done
}

gpu=(--env WLR_RENDERER=gles2 --env "WLR_RENDER_DRM_DEVICE=$node" --env LIBGL_ALWAYS_SOFTWARE=0)
flock "$lock" cargo build -j 8 --release --locked \
  --features measure --target-dir bakeoff/gpui/target/measure --manifest-path bakeoff/gpui/Cargo.toml
if [ "$only" = lengths ]; then
  lengths gpu "${gpu[@]}"
  exit
fi
all software
if [ -n "$node" ]; then all gpu "${gpu[@]}"; fi
