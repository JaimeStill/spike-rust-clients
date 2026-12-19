#!/usr/bin/env bash
# Opens a target in a private headless sway, acts on it, and captures it.
#
# usage: mise run look -- TARGET SCREEN [options]
#   --width W[,W]     widths to capture (1280,390)
#   --theme T[,T]     themes to capture (light,dark)
#   --height H        height of every capture (720)
#   --name NAME       directory for the captures (SCREEN)
#   --step 'STEP'     do one step before the capture; repeatable
#   --steps FILE      do the steps in FILE, one a line, # for comments; - reads standard input
#   --ime ENGINE      run fcitx5 with an engine on: pinyin, mozc, hangul, chewing, or keyboard-us
#   --tree            write the accessibility tree beside each capture
#   --env NAME=VALUE  pass more state to the program; repeatable
#   --timeout S       longest wait for a still picture, in seconds (20)
#
# Steps. X and Y are pixels or percentages, and each input step waits for a still picture:
#   key CHORD...            key ctrl+a BackSpace shift+Tab (xkb key names)
#   text WORDS              type the rest of the line
#   move X Y                click X Y [left|middle|right]
#   drag X Y X2 Y2          scroll X Y up|down|left|right [NOTCHES]
#   wait SECONDS            shot NAME                tree NAME
#
# Captures replace the last run's in .agent/shots/TARGET/NAME/: WIDTH-THEME.png after the steps,
# WIDTH-THEME-SHOT.png for each shot step, sheet.png with all of them, and the program's log.
#
# Each capture gets a new session in its own bubblewrap sandbox. The sandbox sees the disk
# read-only, an empty /run, and a directory under .agent/tmp as /tmp, so it can't reach the
# person's display, buses, or settings. It has its own process ids, so the kernel ends every
# process in it when the session ends, however it ends. It shares the network, for the stack.
#
# `session` and the functions above it run inside the sandbox, and those below it outside.
#
# scripts/look-targets.sh holds the targets, and what a program must do to be one.
set -euo pipefail
root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"

die() {
  echo "look: $*" >&2
  exit 1
}

usage() {
  sed -n '3,/^$/{/^[^#]/d;s/^# \{0,1\}//p}' "$root/scripts/look.sh" | sed '/^Each capture/,$d' >&2
  exit 2
}

fail() {
  echo "look: $LOOK_SCREEN $variant: $*" >&2
  if grim "/tmp/shots/$variant-failed.png" 2>/dev/null; then
    echo "look: the last picture is $variant-failed.png" >&2
  fi
  echo "--- ${log##*/}, last 40 lines ---" >&2
  tail -n 40 "$log" >&2
  exit 1
}

await() {
  local what=$1 deadline=$((SECONDS + timeout))
  shift
  until "$@" >/dev/null 2>&1; do
    ((SECONDS < deadline)) || fail "$what did not start within ${timeout}s"
    sleep 0.05
  done
}

has_input() {
  swaymsg -t get_inputs | jq -e 'map(.type) | contains(["keyboard", "pointer"])'
}

window_fault() {
  if [ -n "$filled" ]; then return; fi
  local tree id
  tree="$(swaymsg -t get_tree | jq -c '[.. | objects | select(.type == "con" and .pid != null)]')"
  case "$(jq length <<<"$tree")" in
    0) echo "no window appeared" ;;
    1)
      id="$(jq -r '.[0].foreign_toplevel_identifier' <<<"$tree")"
      if ! grim -T "$id" -t ppm /tmp/window.ppm 2>/dev/null; then
        echo "the window has no picture"
      elif [ "$(sed -n 2p /tmp/window.ppm)" != "$width $height" ]; then
        echo "the program drew $(sed -n '2{s/ /x/;p;q}' /tmp/window.ppm), not ${width}x$height"
      fi
      ;;
    *) echo "more than one window is tiled" ;;
  esac
}

settle() {
  local deadline=$((SECONDS + timeout)) last='' now same=0 fault
  while ((SECONDS < deadline)); do
    kill -0 "$app" 2>/dev/null || fail "the program exited"
    grim -t ppm /tmp/picture.ppm
    now="$(sha256sum </tmp/picture.ppm)"
    if [ "$now" != "$last" ]; then
      last="$now" same=0 fault="the picture kept changing"
    fi
    same=$((same + 1))
    if ((same >= 4)); then
      fault="$(window_fault)"
      if [ -z "$fault" ] && [ "$(magick /tmp/picture.ppm -format %k info:)" = 1 ]; then
        fault="the picture is one flat color"
      fi
      if [ -z "$fault" ]; then
        filled=yes
        return
      fi
    fi
    sleep 0.1
  done
  fail "$fault, after ${timeout}s"
}

is_name() { [[ $1 =~ ^[A-Za-z0-9_][A-Za-z0-9._-]*$ ]]; }

shot() {
  settle
  magick /tmp/picture.ppm "/tmp/shots/$variant$1.png"
}

tree() {
  settle
  local file="/tmp/shots/$variant$1.tree.txt"
  python3 "$root/scripts/look-tree.py" >"$file" || fail "the accessibility bus could not be read"
  if grep -q '^no accessibility tree' "$file"; then
    echo "look: $LOOK_SCREEN $variant: $(cat "$file")"
  fi
}

pixel() {
  local value=$1 size=$2
  if [[ $value =~ ^([0-9]+)%$ ]]; then value=$((size * BASH_REMATCH[1] / 100)); fi
  [[ $value =~ ^[0-9]+$ ]] && ((value < size)) || return 1
  echo "$value"
}

point() {
  if ! x="$(pixel "${1:-}" "$width")" || ! y="$(pixel "${2:-}" "$height")"; then
    fail "step '$step': '${1:-} ${2:-}' is not a point in ${width}x$height"
  fi
}

pointer() { echo "$*" >/tmp/pointer; }

press_keys() {
  local chord part
  local -a presses=() releases
  for chord in "$@"; do
    releases=()
    while [[ $chord == *+* ]]; do
      part="${chord%%+*}"
      chord="${chord#*+}"
      presses+=(-M "$part")
      releases+=(-m "$part")
    done
    presses+=(-k "$chord" "${releases[@]}" -s 20)
  done
  wtype "${presses[@]}"
}

drag() {
  local x y x1 y1 i
  point "${1:-}" "${2:-}"
  x1=$x y1=$y
  point "${3:-}" "${4:-}"
  pointer move "$x1" "$y1"
  pointer press left
  settle
  for i in 1 2 3 4 5 6 7 8 9 10; do
    pointer move "$((x1 + (x - x1) * i / 10))" "$((y1 + (y - y1) * i / 10))"
    sleep 0.02
  done
  settle
  pointer release left
}

run_step() {
  local verb rest which x y
  step="$1"
  read -r verb rest <<<"$step"
  local -a args
  read -ra args <<<"$rest"
  case "$verb" in
    key) press_keys "${args[@]}" || fail "step '$step': wtype refused it" ;;
    text) wtype -d 10 -- "$rest" || fail "step '$step': wtype refused it" ;;
    move)
      point "${args[@]}"
      pointer move "$x" "$y"
      ;;
    click)
      point "${args[@]}"
      which="${args[2]:-left}"
      [[ $which =~ ^(left|middle|right)$ ]] || fail "step '$step': no such button"
      pointer move "$x" "$y"
      pointer press "$which"
      pointer release "$which"
      ;;
    drag) drag "${args[@]}" ;;
    scroll)
      point "${args[@]}"
      [[ ${args[2]:-} =~ ^(up|down|left|right)$ && ${args[3]:-3} =~ ^[0-9]+$ ]] ||
        fail "step '$step': it needs a direction and a number of notches"
      pointer move "$x" "$y"
      pointer scroll "${args[2]}" "${args[3]:-3}"
      ;;
    wait) sleep "$rest" || fail "step '$step': not a number of seconds" ;;
    shot | tree)
      is_name "$rest" || fail "step '$step': it needs a plain name"
      "$verb" "-$rest"
      ;;
    *) fail "step '$step': no such step" ;;
  esac
  case "$verb" in wait | shot | tree) ;; *) settle ;; esac
}

start_ime() {
  mkdir -p /tmp/config/fcitx5
  cat >/tmp/config/fcitx5/profile <<PROFILE
[Groups/0]
Name=Default
Default Layout=us
DefaultIM=$ime
[Groups/0/Items/0]
Name=keyboard-us
[Groups/0/Items/1]
Name=$ime
[GroupOrder]
0=Default
PROFILE
  printf '[Behavior]\nActiveByDefault=True\n' >/tmp/config/fcitx5/config
  log=/tmp/fcitx5.log
  fcitx5 --disable=cloudpinyin,notificationitem,xim,xcb >"$log" 2>&1 &
  await "fcitx5" fcitx5-remote --check
}

session() {
  width=$1 height=$2 timeout=$3 ime=$4 want_tree=$5 command=$6
  variant="$width-$LOOK_THEME" filled=
  local line

  log=/tmp/bus.log
  dbus-daemon --config-file=/tmp/bus.conf --nofork >"$log" 2>&1 &
  await "the session bus" test -S /tmp/run/bus

  log=/tmp/sway.log
  sway --config /tmp/sway.conf >"$log" 2>&1 &
  await "sway" swaymsg -t get_outputs
  export WAYLAND_DISPLAY=wayland-1

  log=/tmp/input.log
  wtype -s 2000000 2>"$log" &
  mkfifo /tmp/pointer
  python3 "$root/scripts/look-pointer.py" "$width" "$height" <>/tmp/pointer 2>>"$log" &
  await "the keyboard and pointer" has_input
  if [ -n "$ime" ]; then start_ime; fi
  if [ "$want_tree" = yes ]; then
    log=/tmp/bus.log
    await "the accessibility bus" gdbus call --session --dest org.a11y.Bus \
      --object-path /org/a11y/bus --method org.freedesktop.DBus.Properties.Set \
      org.a11y.Status IsEnabled '<true>'
  fi

  log="/tmp/shots/$variant.log"
  bash -c "$command" >"$log" 2>&1 &
  app=$!
  settle
  while IFS= read -r line <&4 || [ -n "$line" ]; do
    if [[ $line =~ ^[[:space:]]*(#|$) ]]; then continue; fi
    run_step "$line"
  done 4</tmp/steps
  shot ''
  if [ "$want_tree" = yes ]; then tree ''; fi
}

work='' child=''

stop() {
  trap '' INT TERM HUP
  local first=''
  if [ -n "$child" ]; then
    first="$(jq -r '."child-pid" // empty' "$work/session/bwrap.json" 2>/dev/null || true)"
    if [ -n "$first" ]; then kill -KILL "$first"; else kill -TERM -- "-$child"; fi 2>/dev/null || true
    wait "$child" 2>/dev/null || true
  fi
  if [ -n "$work" ]; then rm -rf "$work"; fi
}

supervise() {
  setsid "$@" &
  child=$!
  local status=0
  wait "$child" || status=$?
  child=''
  return "$status"
}

prepare() {
  local dir="$work/session"
  rm -rf "$dir"
  mkdir -m 700 "$dir" "$dir"/{run,config,state,cache,data,home,services,shots}
  cp "$work/steps" "$dir/steps"
  cat >"$dir/bus.conf" <<'BUS'
<busconfig>
  <type>session</type>
  <listen>unix:path=/tmp/run/bus</listen>
  <servicedir>/tmp/services</servicedir>
  <policy context="default">
    <allow send_destination="*" eavesdrop="true"/>
    <allow eavesdrop="true"/>
    <allow own="*"/>
  </policy>
</busconfig>
BUS
  if [ "$tree" = yes ]; then
    cp /usr/share/dbus-1/services/org.a11y.Bus.service "$dir/services/"
  fi
  cat >"$dir/sway.conf" <<SWAY
output HEADLESS-1 resolution ${1}x$height
default_border none
default_floating_border none
focus_follows_mouse no
xwayland disable
SWAY
}

sandbox() {
  local -a env=(
    PATH=/usr/local/bin:/usr/bin:/bin HOME=/tmp/home USER=look LANG=C.UTF-8 TMPDIR=/tmp
    XDG_RUNTIME_DIR=/tmp/run XDG_CONFIG_HOME=/tmp/config XDG_STATE_HOME=/tmp/state
    XDG_CACHE_HOME=/tmp/cache XDG_DATA_HOME=/tmp/data XDG_SESSION_TYPE=wayland
    DBUS_SESSION_BUS_ADDRESS=unix:path=/tmp/run/bus SWAYSOCK=/tmp/run/sway.sock
    ATSPI_DBUS_IMPLEMENTATION=dbus-daemon
    WLR_BACKENDS=headless WLR_RENDERER=pixman WLR_LIBINPUT_NO_DEVICES=1
    WGPU_BACKEND=gl LIBGL_ALWAYS_SOFTWARE=1 "LOOK_SCREEN=$screen" "LOOK_THEME=$2" "${extra[@]}"
  )
  local -a options=()
  local item
  for item in "${env[@]}"; do options+=(--setenv "${item%%=*}" "${item#*=}"); done
  for item in /dev/dri /dev/nvidia*; do options+=(--dev-bind-try "$item" "$item"); done
  supervise bwrap --unshare-pid --unshare-ipc --die-with-parent --clearenv \
    --ro-bind / / --dev /dev --proc /proc --tmpfs /run --bind "$work/session" /tmp \
    "${options[@]}" --chdir "$root" --json-status-fd 3 \
    bash "$root/scripts/look.sh" --session "$1" "$height" "$timeout" "$ime" "$tree" "$command" \
    3>"$work/session/bwrap.json" </dev/null
}

target() {
  known+=" $1"
  if [ "$1" = "$name" ]; then build="$2" command="$3"; fi
}

read_options() {
  while [ $# -gt 0 ]; do
    case "$1" in
      --tree)
        tree=yes
        shift
        continue
        ;;
      --width | --theme | --height | --name | --step | --steps | --ime | --env | --timeout)
        [ $# -ge 2 ] || die "$1 needs a value"
        ;;
      *) usage ;;
    esac
    case "$1" in
      --width) IFS=, read -ra widths <<<"$2" ;;
      --theme) IFS=, read -ra themes <<<"$2" ;;
      --height) height="$2" ;;
      --name) label="$2" ;;
      --step) printf '%s\n' "$2" >>"$work/steps" ;;
      --steps) cat -- "$2" >>"$work/steps" ;;
      --ime) ime="$2" ;;
      --env) extra+=("$2") ;;
      --timeout) timeout="$2" ;;
    esac
    shift 2
  done
}

check_options() {
  local item
  for item in "${widths[@]}" "$height" "$timeout"; do
    [[ $item =~ ^[1-9][0-9]*$ ]] || die "'$item' is not a whole number above zero"
  done
  for item in "${themes[@]}"; do
    [[ $item =~ ^(light|dark)$ ]] || die "'$item' is not a theme: light or dark"
  done
  for item in "$name" "$screen" "$label"; do
    is_name "$item" || die "'$item' is not a plain name"
  done
  for item in "${extra[@]}"; do
    [[ $item =~ ^[A-Za-z_][A-Za-z0-9_]*= ]] || die "'$item' is not NAME=VALUE"
  done
  if [ -n "$ime" ] && [ "$ime" != keyboard-us ] &&
    ! [ -f "/usr/share/fcitx5/inputmethod/$ime.conf" ]; then
    die "fcitx5 has no engine '$ime' installed"
  fi
  local -a tools=(bwrap sway swaymsg grim wtype dbus-daemon jq magick python3)
  if [ -n "$ime" ]; then tools+=(fcitx5); fi
  if [ "$tree" = yes ]; then tools+=(gdbus); fi
  for item in "${tools[@]}"; do
    command -v "$item" >/dev/null || die "$item is not installed"
  done
}

contact_sheet() {
  local -a cells=() suffixes
  local width theme suffix file
  cd "$work/shots"
  for width in "${widths[@]}"; do
    mapfile -t suffixes < <(
      find . -name "$width-*.png" -printf '%T@ %f\n' | sort -n |
        sed -E 's/^[^ ]+ [0-9]+-(light|dark)//' | awk '!seen[$0]++'
    )
    for suffix in "${suffixes[@]}"; do
      for theme in "${themes[@]}"; do
        file="$width-$theme$suffix"
        if [ -f "$file" ]; then cells+=(-label "${file%.png}" "$file"); else cells+=(null:); fi
      done
    done
  done
  if [ ${#cells[@]} -gt 0 ]; then
    PATH=/usr/bin:/bin magick montage -background '#999999' -pointsize 22 "${cells[@]}" \
      -geometry '+12+12' -tile "${#themes[@]}x" sheet.png
  fi
}

publish() {
  (contact_sheet)
  mkdir -p "${out%/*}"
  (
    flock 9
    rm -rf "$out"
    mv "$work/shots" "$out"
  ) 9>"$root/.agent/state/look.lock"
  printf '%s\n' "${out#"$root"/}"/*
}

main() {
  local -a widths=(1280 390) themes=(light dark)
  local build='' known='' width theme status=0
  extra=() height=720 timeout=20 ime='' tree=no command=''
  name="${1:-}" screen="${2:-}" label="${2:-}"
  [ $# -ge 2 ] || usage
  shift 2

  mkdir -p "$root/.agent/tmp" "$root/.agent/state"
  export TMPDIR="$root/.agent/tmp"
  trap stop EXIT
  trap 'exit 130' INT
  trap 'exit 143' TERM HUP
  work="$(mktemp -d "$TMPDIR/look.XXXXXX")"
  mkdir "$work/shots"
  : >"$work/steps"
  read_options "$@"
  if grep -q '^[[:space:]]*tree\b' "$work/steps"; then tree=yes; fi
  check_options

  # shellcheck source=scripts/look-targets.sh
  source "$root/scripts/look-targets.sh"
  # shellcheck source=/dev/null # it exists only on some machines
  if [ -f "$root/.agent/look-targets.sh" ]; then source "$root/.agent/look-targets.sh"; fi
  [ -n "$command" ] || die "no target '$name'; there are:${known:- none}"

  cd "$root"
  out="$root/.agent/shots/$name/$label"
  rm -rf "$out"
  if [ -n "$build" ]; then supervise bash -c "$build" >&2 || die "the build failed"; fi
  for width in "${widths[@]}"; do
    for theme in "${themes[@]}"; do
      prepare "$width"
      sandbox "$width" "$theme" || status=$?
      mv "$work"/session/shots/* "$work/shots/" 2>/dev/null || true
      [ "$status" -eq 0 ] || break 2
    done
  done
  publish
  return "$status"
}

if [ "${1:-}" = --session ]; then
  shift
  session "$@"
else
  main "$@"
fi
