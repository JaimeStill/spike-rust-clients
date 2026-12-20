#!/usr/bin/env bash
# Measures the demonstration app on the Intel GPU, and prints what each run says.
#
# usage: scripts/measure-demo.sh [RUNS]
#
# Each of RUNS (1) goes through one message and a message each, without and with an accessibility tool
# listening, for `live`, `scroll`, and `changes`, after 200 earlier answers that differ from each other.
# crates/demo/src/bench.rs says what is counted. It holds the build lock, so that no build disturbs it.
set -euo pipefail
root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$root"
lock="$(git rev-parse --git-common-dir)/mikoshi-build.lock"
flock "$lock" cargo build --locked --release -p native-demo -j 8

for vendor in /sys/class/drm/renderD*/device/vendor; do
  if [ "$(cat "$vendor")" = 0x8086 ]; then
    node="/dev/dri/$(cut -d/ -f5 <<<"$vendor")"
  fi
done
[ -n "${node:-}" ] || { echo "measure-demo: no Intel GPU" >&2; exit 1; }

for ((run = 1; run <= ${1:-1}; run++)); do
  for split in 0 1; do
    for tool in without with; do
      for what in live scroll changes; do
        wait=18
        [ "$what" = live ] || wait=19
        [ "$what" != changes ] || wait=62
        name="measure-$what-$split-$tool"
        options=(--name "$name" --width 1280 --theme light --timeout 120 --step "wait $wait"
          --env WLR_RENDERER=gles2 --env WLR_RENDER_DRM_DEVICE="$node"
          --env LIBGL_ALWAYS_SOFTWARE=0 --env WGPU_BACKEND=vulkan
          --env BENCH="$what" --env BENCH_COPIES=200 --env BENCH_SPLIT="$split" --env BENCH_DISTINCT=1)
        [ "$tool" = without ] || options+=(--tree)
        echo "== run $run: $what, BENCH_SPLIT=$split, $tool an accessibility tool"
        log=".agent/shots/demo-built/$name/1280-light.log"
        # grim sometimes gives no picture while the window changes. A run is repeated only when that
        # left it without a result, and a result is printed whatever it says.
        for ((try = 1; ; try++)); do
          rm -f "$log"
          flock "$lock" scripts/look.sh demo-built live "${options[@]}" >/dev/null 2>&1 || true
          if grep -q '^end ' "$log" 2>/dev/null; then break; fi
          echo "try $try gave no result"
          [ "$try" -lt 4 ] || exit 1
        done
        cat "$log"
      done
    done
  done
done
