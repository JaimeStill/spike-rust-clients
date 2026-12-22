#!/usr/bin/env bash
# Measures the client's screen on a made-up service, mikoshi-preview, on the Intel GPU, and prints what each run says.
#
# usage: .agent/scripts/measure-demo.sh [RUNS] [WHAT] [CORES] [NAMES]
#
# Each of RUNS (1) goes with and without an accessibility tool listening through WHAT:
#
#   parts   The conversation: `live`, `scroll`, and `changes`, after 200 earlier answers that differ from each
#           other.
#   screen  The whole screen after 200 earlier answers: an answer that streams beside the tree, scrolling, the
#           dialog, 5,000 contexts opening, in a narrow window the drawer, and a tool that comes while it runs.
#
# CORES, such as 0-3, are the processor's that it may use. `lscpu --extended` tells the quick from the slow ones.
# NAMES, such as 'dialog drawer', are what to measure of the whole screen, where that isn't all.
# mikoshi/mikoshi-preview/src/bench.rs says what is counted. It holds the build lock, so that no build disturbs it.
# bounded.sh runs it under nice and a memory limit, so on a busy machine it can't be compared with measures from before.
set -euo pipefail
root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$root"
bounded="$PWD/.agent/scripts/bounded.sh"
(cd mikoshi && "$bounded" cargo build --locked --release -p mikoshi-preview -j 8)

for vendor in /sys/class/drm/renderD*/device/vendor; do
  if [ "$(cat "$vendor")" = 0x8086 ]; then
    node="/dev/dri/$(cut -d/ -f5 <<<"$vendor")"
  fi
done
[ -n "${node:-}" ] || { echo "measure-demo: no Intel GPU" >&2; exit 1; }

pin=()
[ -z "${3:-}" ] || pin=(taskset --cpu-list "$3")

# measure TITLE NAME SCREEN WIDTH SECONDS OPTIONS...
measure() {
  local target=preview-built
  [ "$2" != screen-connect-with ] || target=preview-built-unheard
  local title="$1" name="measure-$2" screen="$3" width="$4" wait="$5" try log status
  shift 5
  echo "== run $run: $title${cores:+, on cores $cores}"
  log=".state/shots/$target/$name/$width-light.log"
  # grim sometimes gives no picture while the window changes. A run is repeated only when that
  # left it without a result, and a result is printed whatever it says. A run that bounded.sh didn't start has none
  # to give, and trying again would wait for the lock again.
  for ((try = 1; ; try++)); do
    rm -f "$log"
    status=0
    "$bounded" "${pin[@]}" .agent/scripts/look.sh "$target" "$screen" --name "$name" --width "$width" --theme light \
      --timeout 120 --step "wait $wait" --env WLR_RENDERER=gles2 --env WLR_RENDER_DRM_DEVICE="$node" \
      --env LIBGL_ALWAYS_SOFTWARE=0 --env WGPU_BACKEND=vulkan "$@" >/dev/null 2>&1 || status=$?
    [ "$status" -ne 75 ] || { echo "measure-demo: bounded.sh didn't run it: the lock is held, or memory is short" >&2; exit 75; }
    if grep -q '^end ' "$log" 2>/dev/null; then break; fi
    echo "try $try gave no result"
    [ "$try" -lt 4 ] || exit 1
  done
  cat "$log"
}

cores="${3:-}"
for ((run = 1; run <= ${1:-1}; run++)); do
  for tool in with without; do
    tree=()
    [ "$tool" = without ] || tree=(--tree)
    case "${2:-parts}" in
      parts)
        for what in live scroll changes; do
          wait=19
          [ "$what" != changes ] || wait=62
          measure "$what, $tool an accessibility tool" "$what-$tool" main 1280 "$wait" \
            --env BENCH="$what" --env BENCH_COPIES=200 "${tree[@]}"
        done
        ;;
      screen)
        for what in ${4:-dialog drawer items back live scroll tree connect}; do
          [ "$what$tool" != connectwithout ] || continue
          width=1280 wait=20
          case "$what" in live) wait=22 ;; dialog | drawer | items | back) wait=36 ;; esac
          [ "$what" != drawer ] || width=390
          rows=()
          [ "$what" != tree ] || rows=(--env PREVIEW_ROWS=5000)
          measure "the whole screen, $what, $tool an accessibility tool" "screen-$what-$tool" main "$width" "$wait" \
            --env BENCH="$what" --env BENCH_COPIES=200 "${rows[@]}" "${tree[@]}"
        done
        ;;
      *) echo "measure-demo: nothing to measure called '$2'" >&2; exit 2 ;;
    esac
  done
done
