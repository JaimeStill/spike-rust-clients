#!/usr/bin/env bash
# Takes every frame measurement README.md names. Run it from the repository's root, on Linux, with
# the render node of a GPU that sway can start on, or without one for software rendering alone.
set -euo pipefail

node=${1:-}
program=bakeoff/gpui/target/measure/release/bakeoff-gpui

# processor NAME FROM: the processor time the program takes from FROM seconds after it starts.
processor() {
  local pid='' ticks=0 first='' start
  until pid=$(pgrep -u "$USER" -fx "$program"); do sleep 0.05; done
  start=$EPOCHREALTIME
  while ticks=$(awk '{print $14 + $15}' "/proc/$pid/stat" 2>/dev/null) && [ -n "$ticks" ]; do
    last=$ticks
    if [ -z "$first" ] && awk "BEGIN{exit !($EPOCHREALTIME - $start > $2)}"; then first=$ticks; fi
    sleep 0.1
  done
  awk "BEGIN{printf \"$1, processor time from ${2}s: %.2f s\n\", ($last - $first) / $(getconf CLK_TCK)}"
}

# run NAME SCREEN KIND WAIT FROM [look's options]
run() {
  local name=$1 screen=$2 kind=$3 wait=$4 from=$5 counter
  shift 5
  processor "$name" "$from" &
  counter=$!
  mise run look -- gpui-measure "$screen" --name "$name" --width 1280 --theme light --timeout 60 \
    --env "LOOK_MEASURE=$kind" --step "wait $wait" "$@" >/dev/null
  wait "$counter"
  sed "s/^/$name: /" ".agent/shots/gpui-measure/$name/1280-light.log"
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
  for copies in 5 50 200; do
    run "$prefix-one-message-$copies" live stream 23 3.5 --env "LOOK_EARLIER=$copies" "$@"
    run "$prefix-own-messages-$copies" live stream 23 3.5 --env "LOOK_EARLIER=$copies" --env LOOK_SPLIT=1 "$@"
  done
}

flock "$(git rev-parse --git-common-dir)/mikoshi-build.lock" cargo build -j 8 --release --locked \
  --features measure --target-dir bakeoff/gpui/target/measure --manifest-path bakeoff/gpui/Cargo.toml
all software
if [ -n "$node" ]; then
  all gpu --env WLR_RENDERER=gles2 --env "WLR_RENDER_DRM_DEVICE=$node" --env LIBGL_ALWAYS_SOFTWARE=0
fi
