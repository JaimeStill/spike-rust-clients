#!/usr/bin/env bash
# Drops, pastes, copies and picks files by hand in native-egui's example `files`, in a compositor and a session bus of
# its own, and says of each promise whether it holds. A person runs it, after a change to how files or the clipboard
# reach the app; it is no gate, since it needs this machine's compositors, GTK 4 and portal, and its times are real.
#
# usage: mise run look:files [sway|hypr] [drop|unended|fail|pick|thunar|chrome|client]...     sway, and the first four, unless given
#   drop   five entries dropped, then a paste, a copy, and a second drop
#   unended  lists whose last line has no end, as Chromium's
#   fail   lists cut short, too long, too slow and hostile, and a drag that leaves
#   pick   the desktop's portal: none, one file, several, cancelled, taken back, and killed
#   thunar a drop of several files from Xfce's file manager, installed or unpacked to a folder that LOOK_FILES_USR
#          names, which is laid over the sandbox's /usr
#   client the client's own screen on a made-up service: a drop and a pick, to be looked at in the captures client-*.png
#   chrome a drop of a download from Chrome, where it is installed, with a profile of the sandbox's own
#
# The sandbox shares nothing with the person's session: its own processes, network, bus, files and display. The captures
# of the dialog, and the log, are in .state/shots/files/COMPOSITOR/. It exits 1 if a promise is broken.
set -uo pipefail
S="$(cd "$(dirname "$0")" && pwd)"
top="$(cd "$S/../.." && pwd)"

if [ "${1:-}" != --in ]; then
  compositor=sway
  case "${1:-}" in sway | hypr) compositor=$1 && shift ;; esac
  [ $# -gt 0 ] || set -- drop unended fail pick
  for part in "$@"; do
    [[ $part =~ ^(drop|unended|fail|pick|thunar|chrome|client)$ ]] || { sed -n '/^# usage:/,/^#$/p' "$0" >&2; exit 2; }
  done
  (cd "$top/native" && "$S/bounded.sh" --limit 900 cargo build --locked -p native-egui --example files) || exit 1
  if [[ " $* " == *" client "* ]]; then
    (cd "$top/mikoshi" && "$S/bounded.sh" --limit 1500 cargo build --locked -p mikoshi-preview) || exit 1
  fi
  mkdir -p "$top/.agent/tmp"
  W="$(mktemp -d "$top/.agent/tmp/look-files.XXXX")"
  trap 'chmod -R u+rwX "$W"; rm -rf "$W"' EXIT
  mkdir -m 700 "$W"/{run,home,config,cache,data,state,shots}
  cp "$top/target/debug/examples/files" "$W/files-example"
  [[ " $* " != *" client "* ]] || cp "$top/target/debug/mikoshi-preview" "$W/client"
  cat >"$W/bus.conf" <<CONF
<busconfig><type>session</type><listen>unix:path=/tmp/run/bus</listen>
<policy context="default"><allow send_destination="*" eavesdrop="true"/><allow eavesdrop="true"/><allow own="*"/></policy></busconfig>
CONF
  usr=(--ro-bind /usr /usr)
  [ -z "${LOOK_FILES_USR:-}" ] || usr=(--overlay-src /usr --overlay-src "$LOOK_FILES_USR" --ro-overlay /usr)
  box=("${usr[@]}" --symlink usr/bin /bin --symlink usr/lib /lib --symlink usr/lib /lib64 --dev /dev --proc /proc)
  for it in ld.so.cache ld.so.conf passwd group nsswitch.conf fonts glvnd vulkan egl machine-id gtk-3.0 gtk-4.0 xdg; do
    box+=(--ro-bind-try "/etc/$it" "/etc/$it")
  done
  box+=(--ro-bind-try /opt/google /opt/google)
  for it in class dev devices bus; do box+=(--ro-bind-try "/sys/$it" "/sys/$it"); done
  for it in /dev/dri/renderD*; do box+=(--dev-bind-try "$it" "$it"); done
  timeout --kill-after=5 300 bwrap --unshare-all --die-with-parent --clearenv "${box[@]}" --bind "$W" /tmp \
    --ro-bind "$S" "$S" --setenv PATH /usr/bin --setenv HOME /tmp/home --setenv USER look --setenv LANG C.UTF-8 \
    --setenv XDG_RUNTIME_DIR /tmp/run --setenv XDG_CONFIG_HOME /tmp/config --setenv XDG_CACHE_HOME /tmp/cache \
    --setenv XDG_DATA_HOME /tmp/data --setenv XDG_STATE_HOME /tmp/state --setenv SWAYSOCK /tmp/run/sway.sock \
    --setenv DBUS_SESSION_BUS_ADDRESS unix:path=/tmp/run/bus --setenv WGPU_BACKEND gl \
    --setenv LIBGL_ALWAYS_SOFTWARE 1 --setenv GSK_RENDERER cairo --setenv GTK_A11Y none \
    --setenv XDG_CURRENT_DESKTOP look --chdir /tmp bash "$S/look-files.sh" --in "$compositor" "$@" | tee "$W/log.txt"
  ended=${PIPESTATUS[0]}
  shots="$top/.state/shots/files/$compositor"
  mkdir -p "$shots"
  find "$shots" -type f -delete
  cp "$W/log.txt" "$shots/"
  find "$W/shots" -maxdepth 1 -type f -name '*.png' -exec cp {} "$shots/" \;
  echo "captures and log: $shots"
  exit "$ended"
fi

shift
compositor=$1
shift
failures=0 T='' SRC=''

await() {
  local _
  for _ in {1..200}; do
    "$@" >/dev/null 2>&1 && return
    sleep 0.05
  done
  echo "look-files: it didn't come: $*"
  grep -hv 'dconf-WARNING\|^$' /tmp/*.log | tail -n 20
  exit 1
}

# Whether the program says a line with these words within some seconds; what it said is then shown.
expect() {
  local promise=$1 words=$2 limit=$((SECONDS + ${3:-10}))
  until grep -qF -- "$words" /tmp/target.out; do
    if ((SECONDS >= limit)); then
      echo "BROKEN  $promise: nothing said '$words'. It said:"
      sed 's/^/        /' /tmp/target.out | cut -c1-300 | tail -n 15
      failures=$((failures + 1))
      return
    fi
    sleep 0.05
  done
  echo "ok      $promise"
  echo "        $(grep -F -- "$words" /tmp/target.out | tail -n 1 | cut -c1-400)"
}

check() {
  local promise=$1
  shift
  if "$@"; then
    echo "ok      $promise"
  else
    echo "BROKEN  $promise"
    failures=$((failures + 1))
  fi
}

p() {
  echo "$*" >&5
  sleep 0.12
}
click() {
  p move "$1" "$2"
  p press left
  p release left
}
forget() { : >/tmp/target.out; }

target() {
  /tmp/files-example >>/tmp/target.out 2>&1 &
  T=$!
  windows 1
  sleep 1
}
count() {
  if [ "$compositor" = hypr ]; then
    hyprctl clients -j | jq length
  else
    swaymsg -t get_tree | jq '[.. | objects | select(.pid? != null and (.type == "con" or .type == "floating_con"))] | length'
  fi
}
# Waits until there are this many windows.
windows() {
  local _
  for _ in {1..200}; do
    [ "$(count 2>/dev/null)" = "$1" ] && return
    sleep 0.05
  done
  echo "look-files: there are $(count) windows, and not $1"
  grep -hv 'dconf-WARNING\|^$' /tmp/*.log | tail -n 20
  exit 1
}
source_of() {
  /usr/bin/python3 "$S/look-files-source.py" "$@" >>/tmp/source.out 2>&1 &
  SRC=$!
  windows 2
  sleep 1
}
end_source() {
  kill -KILL "$SRC" 2>/dev/null
  wait "$SRC" 2>/dev/null
  windows 1
  sleep 0.5
}
drag() { drag_from 960 360; }
drag_from() {
  local at
  p move "$1" "$2"
  p press left
  for at in 940 900 500 320 310; do p move "$at" 300; done
  sleep 0.3
}
drop() {
  drag
  p release left
}

part_drop() {
  echo "== a drop, a paste, a copy, and a drop, on one data device"
  mkdir -p "/tmp/files/a folder"
  local names=("plain.txt" "with spaces & 100%.txt" "日本語 ファイル.pdf" "été.md") name
  for name in "${names[@]}"; do echo 1 >"/tmp/files/$name"; done
  forget
  source_of files "${names[@]/#//tmp/files/}" "/tmp/files/a folder" "sftp://example.org/x.txt"
  click 320 80
  grim /tmp/shots/windows.png
  drop
  expect "files over the window are told, with their place" "over Some(Point"
  expect "four files arrive, by their exact names" \
    'paths: ["/tmp/files/plain.txt", "/tmp/files/with spaces & 100%.txt", "/tmp/files/日本語 ファイル.pdf", "/tmp/files/été.md"]'
  expect "what isn't here is refused by itself" 'Refused { name: "sftp://example.org/x.txt", why: NotLocal }'
  expect "a folder is refused by itself" 'Refused { name: "/tmp/files/a folder", why: Folder }'
  expect "the place of the drop comes too" 'at: Some(Point { x: 310'
  printf 'from outside' | wl-copy
  sleep 0.5
  click 320 80
  wtype -M ctrl v -m ctrl
  expect "a paste from another program comes in" 'the field says "from outside"'
  wtype " and more"
  expect "typing goes on after it" 'the field says "from outside and more"'
  wtype -M ctrl a -m ctrl
  wtype -M ctrl c -m ctrl
  sleep 0.5
  local copied
  copied="$(timeout 3 wl-paste -n || true)"
  check "another program pastes what was copied: '$copied'" [ "$copied" = "from outside and more" ]
  forget
  drop
  expect "a second drop comes, after both" 'paths: ["/tmp/files/plain.txt"'
  sed 's/^/        /' /tmp/source.out | tail -n 6
  end_source
}

# one PROMISE WORDS SECONDS SOURCE...: one drop from a source.
one() {
  local promise=$1 words=$2 limit=$3
  shift 3
  forget
  source_of "$@"
  drop
  expect "$promise" "$words" "$limit"
  check "the program goes on" kill -0 "$T"
  end_source
}

# What Chromium writes, whose last line has no end: the version that is out, and the one after it.
part_unended() {
  echo "== lists as Chromium writes them"
  mkdir -p /tmp/files
  echo 1 >/tmp/files/plain.txt
  echo 1 >"/tmp/files/a b.txt"
  local end
  for end in '\n' '\r\n'; do
    printf "file:///tmp/files/a%%20b.txt${end}file:///tmp/files/plain.txt" >/tmp/unended
    one "two files with '$end' between them and no end arrive" \
      'paths: ["/tmp/files/a b.txt", "/tmp/files/plain.txt"], refused: []' 10 raw /tmp/unended
  done
}

part_chrome() {
  echo "== a download dragged from Chrome"
  mkdir -p /tmp/site /tmp/config/chrome /tmp/home/Downloads
  echo 1 >"/tmp/site/a b.txt"
  echo '<body><a id="it" href="a%20b.txt" download>it</a><script>it.click()</script>' >/tmp/site/index.html
  /usr/bin/python3 -I -m http.server --bind 127.0.0.1 --directory /tmp/site 8000 >/tmp/site.log 2>&1 &
  forget
  /opt/google/chrome/chrome --user-data-dir=/tmp/config/chrome --ozone-platform=wayland --no-sandbox --disable-gpu \
    --no-first-run --no-default-browser-check --password-store=basic --disable-background-networking \
    http://127.0.0.1:8000/ >/tmp/chrome.log 2>&1 &
  SRC=$!
  windows 2
  sleep 6
  wtype -s 300 -M ctrl -k j -s 200 -m ctrl
  sleep 3
  grim /tmp/shots/chrome-downloads.png
  drag_from 807 236
  grim /tmp/shots/chrome-over.png
  p release left
  expect "the file it downloaded arrives" 'files: Ok(FileList { paths: ["/tmp/home/Downloads/a b.txt"], refused: [] })'
  end_source
}

part_fail() {
  echo "== drops that fail"
  mkdir -p /tmp/files
  echo 1 >/tmp/files/plain.txt
  forget
  source_of files /tmp/files/plain.txt
  drag
  p move 900 300
  expect "files that leave are told" ": Left,"
  p release left
  end_source
  printf 'file:///tmp/files/plain.txt\r\nfile:///tmp/fil' >/tmp/part
  one "of a list whose source died, the cut name is refused by itself" \
    'paths: ["/tmp/files/plain.txt"], refused: [Refused { name: "/tmp/fil", why: Gone }]' 10 partial /tmp/part SIGKILL
  one "a source that hangs is given up" "Err(TooSlow)" 9 partial /tmp/part SIGSTOP
  yes 'file:///tmp/files/plain.txt' | head -c 3000000 >/tmp/big
  one "a list of 3 MB is refused whole" "Err(TooLong)" 10 raw /tmp/big
  yes 'file:///tmp/files/plain.txt' | head -n 1001 >/tmp/many
  one "1001 files are refused whole" "Err(TooMany)" 10 raw /tmp/many
  printf 'file:///tmp/files/plain.txt\r\nfile:///tmp/a%%00b\r\nfile:///dev/null\r\n' >/tmp/odd
  one "a name with NUL, and a device, are refused by themselves" \
    'paths: ["/tmp/files/plain.txt"], refused: [Refused { name: "file:///tmp/a%00b", why: NoAddress }, Refused { name: "/dev/null", why: NoFile }]' \
    10 raw /tmp/odd
  one "and the next drop comes" 'paths: ["/tmp/files/plain.txt"], refused: []' 10 files /tmp/files/plain.txt
}

part_thunar() {
  echo "== a drop from a real file manager"
  mkdir -p /tmp/files/folder
  local name
  for name in "a b.txt" "日本.txt" "100%.txt"; do echo 1 >"/tmp/files/folder/$name"; done
  forget
  Thunar /tmp/files/folder >/tmp/thunar.log 2>&1 &
  SRC=$!
  windows 2
  sleep 2
  # A frame drawn around the three, from the empty part beneath them.
  local at
  p move 1260 300
  p press left
  for at in 1200 1000 900 830; do p move "$at" $((at / 6 - 60)); done
  p release left
  sleep 0.5
  grim /tmp/shots/thunar.png
  drag_from 880 110
  grim /tmp/shots/thunar-over.png
  p release left
  expect "its three files arrive, by their exact names" \
    'paths: ["/tmp/files/folder/100%.txt", "/tmp/files/folder/a b.txt", "/tmp/files/folder/日本.txt"], refused: []'
  end_source
}

# The client's upload dialog, which files come to by the hand. What it says of them is drawn, and nowhere on its output.
part_client() {
  echo "== the client's own screen"
  kill "$T"
  wait "$T" 2>/dev/null
  windows 0
  mkdir -p "/tmp/files/a folder" /tmp/home/docs /tmp/config/xdg-desktop-portal
  local name
  for name in "a b.txt" "日本.txt" "100%.txt"; do echo 1 >"/tmp/files/$name" && echo 1 >"/tmp/home/docs/$name"; done
  printf '[preferred]\ndefault=gtk\n' >/tmp/config/xdg-desktop-portal/portals.conf
  /usr/lib/xdg-desktop-portal-gtk >/tmp/portal-gtk.log 2>&1 &
  sleep 1
  /usr/lib/xdg-desktop-portal >/tmp/portal.log 2>&1 &
  await gdbus wait --session --timeout 5 org.freedesktop.portal.Desktop
  LOOK_SCREEN=main PREVIEW_AT=home /tmp/client >>/tmp/target.out 2>&1 &
  T=$!
  windows 1
  sleep 3
  source_of files "/tmp/files/a b.txt" "/tmp/files/日本.txt" "/tmp/files/100%.txt" "/tmp/files/a folder"
  drag
  grim /tmp/shots/client-over.png
  p release left
  sleep 2
  grim /tmp/shots/client-dropped.png
  end_source
  sleep 1
  grim /tmp/shots/client-dropped-wide.png
  # From the tree's row, the next stop is the button that asks for files.
  wtype -k Tab -s 300 -k Return
  windows 2
  sleep 2
  grim /tmp/shots/client-dialog.png
  local left=38 right=1241
  to_docs
  click $((left + 400)) 132
  wtype -s 300 -M shift -s 1500 -m shift &
  sleep 1
  click $((left + 400)) 184
  sleep 1
  open_picked
  windows 1
  sleep 2
  grim /tmp/shots/client-picked.png
  check "the client goes on" kill -0 "$T"
}

part_pick() {
  echo "== picking, by the desktop's portal"
  mkdir -p /tmp/home/docs /tmp/config/xdg-desktop-portal
  # Where GTK's dialog stands, by the compositor's own sense of how wide it may be.
  local name left=38 right=1241
  if [ "$compositor" = hypr ]; then left=320 right=960; fi
  for name in "a b.txt" "日本.txt" "100%.txt"; do echo 1 >"/tmp/home/docs/$name"; done
  forget
  click 60 25
  expect "where there is no portal, it says so" "Picked(Err(NoPicker("
  kill "$T"
  wait "$T" 2>/dev/null
  printf '[preferred]\ndefault=gtk\n' >/tmp/config/xdg-desktop-portal/portals.conf
  /usr/lib/xdg-desktop-portal-gtk >/tmp/portal-gtk.log 2>&1 &
  local drawer=$! portal
  sleep 1
  /usr/lib/xdg-desktop-portal >/tmp/portal.log 2>&1 &
  portal=$!
  await gdbus wait --session --timeout 5 org.freedesktop.portal.Desktop
  sleep 1
  dbus-monitor --session "path_namespace='/org/freedesktop/portal/desktop'" "member='NameOwnerChanged'" >/tmp/monitor.log 2>&1 &
  sleep 0.5
  target
  dialog
  grim /tmp/shots/dialog.png
  check "the dialog stands over the window, and not beside it" test "$(floating)" = 1
  local before after
  before="$(frames)"
  sleep 1
  after="$(frames)"
  check "frames go on while it is open: $before, then $after" [ "$after" -gt "$((before + 10))" ]
  to_docs
  click $((left + 400)) 132
  # A click with Shift held takes in all up to there.
  wtype -s 300 -M shift -s 1500 -m shift &
  sleep 1
  click $((left + 400)) 184
  sleep 1
  grim /tmp/shots/several.png
  forge
  open_picked
  expect "several files come at once, by their exact names" \
    'paths: ["/tmp/home/docs/100%.txt", "/tmp/home/docs/a b.txt", "/tmp/home/docs/日本.txt"]'
  windows 1

  dialog
  click $((left + 47)) 23
  expect "the person cancels" "Picked(Err(Cancelled))"
  windows 1

  forget
  click 170 25
  expect "the program takes its ask back" "Picked(Err(Cancelled))"
  windows 1
  echo "ok      and the dialog closes"

  dialog
  kill "$T"
  wait "$T" 2>/dev/null
  windows 0
  echo "ok      the dialog of a program that is gone closes"
  target

  dialog
  kill "$drawer"
  expect "a dialog whose drawer dies ends the ask" "Picked(Err("
  windows 1
  /usr/lib/xdg-desktop-portal-gtk >>/tmp/portal-gtk.log 2>&1 &
  drawer=$!
  sleep 1

  dialog
  kill "$portal"
  expect "a portal that goes ends the ask" 'Picked(Err(Failed("the desktop'"'"'s portal is gone")))'
  # What drew its dialog still does, with nobody to tell it.
  kill "$drawer"
  windows 1
}
# Another program on the bus answers for the person, and says that the portal is gone. The bus's own monitor tells it the
# request's name and the program's, which a real one can't ask for, so this is more than it could know.
forge() {
  local request own at='org.freedesktop.portal.Request.Response'
  request="$(grep -oE '/org/freedesktop/portal/desktop/request/[0-9_]+/pick_[0-9a-f]+' /tmp/monitor.log | tail -n 1)"
  own="$(cut -d/ -f7 <<<"$request")"
  own=":${own/_/.}"
  check "another program knows the request's name and ours, for this: $own" [ -n "$request" ]
  gdbus emit --session --dest "$own" --object-path "$request" --signal "$at" 'uint32 0' \
    "{'uris': <['file:///tmp/forged']>}" || failures=$((failures + 1))
  gdbus emit --session --dest "$own" --object-path /org/freedesktop/DBus --signal org.freedesktop.DBus.NameOwnerChanged \
    org.freedesktop.portal.Desktop "$(portal_name)" "''" || failures=$((failures + 1))
  sleep 1
  check "what it forges reaches the program's connection" [ "$(grep -c "destination=$own .*member=\(Response\|NameOwnerChanged\)" /tmp/monitor.log)" = 2 ]
  check "and ends nothing" [ "$(grep -c 'Picked(' /tmp/target.out)" = 0 ]
}
portal_name() {
  gdbus call --session --dest org.freedesktop.DBus --object-path / --method org.freedesktop.DBus.GetNameOwner \
    org.freedesktop.portal.Desktop | grep -oE ':[0-9.]+'
}
# How many frames the program says it has shown.
frames() { grep -oE '^frame [0-9]+' /tmp/target.out | tail -n 1 | cut -d' ' -f2; }
to_docs() {
  click $((left + 82)) 107
  sleep 0.7
  click $((left + 400)) 85
  wtype -k Return
  sleep 0.7
}
open_picked() {
  click $((right - 48)) 23
}
dialog() {
  forget
  click 60 25
  windows 2
  sleep 1
}
floating() {
  if [ "$compositor" = hypr ]; then
    hyprctl clients -j | jq 'map(select(.floating)) | length'
  else
    swaymsg -t get_tree | jq '[.. | objects | select(.type? == "floating_con")] | length'
  fi
}

dbus-daemon --config-file=/tmp/bus.conf --nofork >/tmp/bus.log 2>&1 &
await test -S /tmp/run/bus
printf 'output HEADLESS-1 resolution 1280x720\ndefault_border none\nfocus_follows_mouse no\nxwayland disable\n' >/tmp/sway.conf
export WLR_BACKENDS=headless WLR_LIBINPUT_NO_DEVICES=1
if [ "$compositor" = hypr ]; then
  mkdir -p /tmp/config/hypr
  cat >/tmp/config/hypr/hyprland.lua <<'LUA'
hl.monitor({ output = "", mode = "preferred", position = "auto", scale = 1 })
hl.config({
  general = { gaps_in = 0, gaps_out = 0, border_size = 0 },
  animations = { enabled = false },
  input = { follow_mouse = 0 },
  dwindle = { force_split = 2 },
})
LUA
  WLR_RENDERER=gles2 env -u LIBGL_ALWAYS_SOFTWARE sway --config /tmp/sway.conf >/tmp/sway.log 2>&1 &
  await swaymsg -t get_outputs
  /usr/bin/python3 "$S/look-files-proxy.py" &
  await test -S /tmp/run/wayland-9
  WAYLAND_DISPLAY=wayland-9 HYPRLAND_NO_CRASHREPORTER=1 HYPRLAND_NO_SD_NOTIFY=1 HYPRLAND_NO_SD_VARS=1 \
    env -u LIBGL_ALWAYS_SOFTWARE Hyprland --config /tmp/config/hypr/hyprland.lua >/tmp/hypr.log 2>&1 &
  await test -S /tmp/run/wayland-2
  export WAYLAND_DISPLAY=wayland-2
  sleep 1
  HYPRLAND_INSTANCE_SIGNATURE="$(find /tmp/run/hypr -mindepth 1 -maxdepth 1 -printf '%f\n' | head -n 1)"
  export HYPRLAND_INSTANCE_SIGNATURE
else
  WLR_RENDERER=pixman env -u LIBGL_ALWAYS_SOFTWARE sway --config /tmp/sway.conf >/tmp/sway.log 2>&1 &
  await swaymsg -t get_outputs
  export WAYLAND_DISPLAY=wayland-1
fi
wtype -s 2000000 &
mkfifo /tmp/pointer
exec 5<>/tmp/pointer
/usr/bin/python3 "$S/look-pointer.py" 1280 720 <&5 &
sleep 0.5
target
for part in "$@"; do
  case "$part" in
    drop) part_drop ;;
    unended) part_unended ;;
    chrome) part_chrome ;;
    fail) part_fail ;;
    pick) part_pick ;;
    client) part_client ;;
    thunar) part_thunar ;;
  esac
done
[ "$failures" = 0 ] && echo "all kept, on $compositor" || echo "$failures broken, on $compositor"
exit "$((failures > 0))"
