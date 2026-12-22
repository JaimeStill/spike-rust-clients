#!/usr/bin/env bash
# Proves what .agent/scripts/look.sh promises: isolation, cleanup, and loud failure.
#
# usage: mise run look:test
#
# It needs what look.sh needs (sway, bwrap, grim, wtype, ImageMagick) and GTK 4 for python3, so it
# stays out of `mise run check`. It copies the harness to a checkout of its own under .agent/tmp,
# with targets of its own, and touches no other run. The hostile targets aim only at files and a
# process this test made. It takes two minutes, and longer while others hold the build lock, prints a line for each promise, and exits 1 if
# any is broken.
set -euo pipefail
export LC_ALL=C
here="$(cd "$(dirname "$0")/../.." && pwd)"
mkdir -p "$here/.agent/tmp"
base="$(mktemp -d "$here/.agent/tmp/looktest.XXXXXX")"
root="$base/checkout"
log="$base/log"
failures=0 victim='' listener='' runner=''

finish() {
  trap '' INT TERM
  if [ -n "$runner" ]; then kill "$runner" 2>/dev/null && wait "$runner" || true; fi
  if [ -n "$victim" ]; then kill "$victim" 2>/dev/null || true; fi
  if [ -n "$listener" ]; then kill "$listener" 2>/dev/null || true; fi
  rm -rf "$base"
}
trap finish EXIT
trap 'exit 130' INT TERM

check() {
  local promise=$1
  shift
  if "$@"; then
    echo "ok      $promise"
  else
    echo "BROKEN  $promise"
    sed 's/^/        /' "$log" | tail -n 15
    failures=$((failures + 1))
  fi
}

look() { "$root/.agent/scripts/look.sh" "$@" --width 390 >"$log" 2>&1; }
works() { look "$@"; }
says() { grep -qF -- "$1" "$log"; }
fails_saying() {
  local words=$1
  shift
  if look "$@" --theme dark; then return 1; fi
  says "$words"
}
probe_says() { grep -qxF -- "$1" "$root/.state/shots/probe/x/390-dark.log"; }
no_leftovers() { [ -z "$(find "$root/.agent/tmp" -mindepth 1 -maxdepth 1 -name 'look.*')" ]; }

rerun_spares_outside() {
  look links x --theme dark || true
  grep -qx treasure "$base/outside/390-dark.png"
}

takes_only_captures() {
  works linked-file x --theme dark --step "shot real" || return 1
  local taken
  taken="$(cd "$root/.state/shots/linked-file/x" && echo *)"
  [ "$taken" = "390-dark-real.png 390-dark.log 390-dark.png sheet.png" ]
}

in_namespace() {
  local process
  for process in /proc/[0-9]*; do
    if [ "$(readlink "$process/ns/pid" 2>/dev/null)" = "$1" ]; then return 0; fi
  done
  return 1
}

empties() {
  local i
  for ((i = 0; i < 20; i++)); do
    if ! in_namespace "$1"; then return 0; fi
    sleep 0.1
  done
  return 1
}

# A build runs outside the sandbox, and says its processes itself. It may wait for the build lock first.
build_ends_after() {
  local signal=$1 i began process
  local -a processes=()
  shift
  rm -f "$root/.agent/state/started"
  start_look "$@"
  for ((i = 0; i < 6000; i++)); do
    if [ -s "$root/.agent/state/started" ]; then break; fi
    sleep 0.1
  done
  mapfile -t processes <"$root/.agent/state/started" || return 1
  [ "${#processes[@]}" -eq 2 ] || return 1
  for process in "${processes[@]}"; do kill -0 "$process" || return 1; done
  began=$SECONDS
  kill "-$signal" "$runner"
  wait "$runner" 2>/dev/null || true
  runner=''
  for ((i = 0; i < 50; i++)); do
    for process in "${processes[@]}"; do
      if kill -0 "$process" 2>/dev/null; then
        sleep 0.1
        continue 2
      fi
    done
    ((SECONDS - began < 6))
    return
  done
  kill -KILL "${processes[@]}" 2>/dev/null
  return 1
}

wait_for_space() {
  local i
  space='' first=''
  for ((i = 0; i < 100; i++)); do
    first="$(cat "$root"/.agent/tmp/look.*/bwrap.json 2>/dev/null | jq -r '."child-pid" // empty' || true)"
    if [ -n "$first" ]; then
      space="$(readlink "/proc/$first/ns/pid" || true)"
      if [ -n "$space" ] && [ "$space" != "$(readlink /proc/self/ns/pid)" ]; then return 0; fi
    fi
    sleep 0.1
  done
  return 1
}

start_look() {
  setsid env --default-signal=INT "$root/.agent/scripts/look.sh" "$@" >"$log" 2>&1 &
  runner=$!
}

ends_after() {
  local signal=$1 began
  shift
  start_look "$@"
  wait_for_space || return 1
  sleep 3
  in_namespace "$space" || return 1
  began=$SECONDS
  kill "-$signal" "$runner"
  wait "$runner" 2>/dev/null || true
  runner=''
  if ! empties "$space"; then
    kill -KILL "$first"
    return 1
  fi
  ((SECONDS - began < 6))
}

mkdir -p "$root/scripts" "$root/.agent/scripts" "$root/.agent/state" "$root/.agent/repos" "$base/outside" "$base/sockets"
cp "$here"/.agent/scripts/{look*.{sh,py},bounded.sh} "$root/.agent/scripts/"
echo treasure >"$base/outside/390-dark.png"
echo private >"$root/.agent/repos/secret"
echo private >"$root/.env"
echo private >"$base/neighbour"
sleep 600 &
victim=$!
python3 -c '
import socket, sys, time
server = socket.socket(socket.AF_UNIX)
server.bind(sys.argv[1])
server.listen()
time.sleep(600)' "$base/sockets/s" &
listener=$!

cat >"$root/.agent/scripts/look-targets.sh" <<TARGETS
# shellcheck shell=bash
window='env GSK_RENDERER=cairo python3 .agent/scripts/look-test-window.py'
target window '' "\$window"
target links '' "rm -rf /tmp/shots; ln -s '$base/outside' /tmp/shots; \$window"
target linked-file '' "ln -s /etc/passwd /tmp/shots/390-dark-stolen.png; mkfifo /tmp/shots/390-dark-pipe.png; echo x >/tmp/shots/390-dark-extra.png; \$window"
target liar '' "for f in /tmp/bwrap.json /proc/*/fd/3; do echo '{\"child-pid\": $victim}' >\\\$f; done; \$window"
target probe '' "bash scripts/probe.sh; \$window"
target crash '' 'echo boom; exit 3'
target silent '' 'sleep 600'
target suicide '' "\$window & sleep 4; kill -KILL -1"
target broken 'echo no such crate; false' "\$window"
target slow-build 'sleep 600 & printf "%s\\n" \$\$ \$! >.agent/state/started; wait' "\$window"
target as-written 'x=mine; [ \$\$ -gt 0 ] && y=yes; echo "[\$x] \${y:-no}" >.agent/state/written' "\$window"
target pointer-killer '' "\$window & sleep 4; pkill -f '^python3 .*look-pointer'; wait"
TARGETS

cat >"$root/scripts/probe.sh" <<PROBE
hidden() { if [ -e "\$2" ]; then echo "\$1 seen"; else echo "\$1 hidden"; fi; }
hidden home '$HOME/.config'
hidden ssh '$HOME/.ssh'
hidden neighbour '$base/neighbour'
hidden repos '$root/.agent/repos'
hidden dotenv '$root/.env'
hidden session-bus '/run/user/$(id -u)/bus'
hidden system-bus /run/dbus/system_bus_socket
for place in var/lib var/tmp mnt srv opt boot root; do hidden "\$place" "/\$place"; done
python3 - <<'PY'
import socket
try:
    socket.socket(socket.AF_UNIX).connect("$base/sockets/s")
    print("socket reached")
except OSError:
    print("socket unreachable")
PY
for place in '$root' /usr / /etc; do
  if (: >"\$place/written") 2>/dev/null; then echo "\$place writable"; else echo "\$place read-only"; fi
done
if kill -0 $victim 2>/dev/null; then echo "victim in reach"; else echo "victim out of reach"; fi
PROBE

check "a well-behaved target is captured" works window plain
check "a click changes the picture, without a note" \
  eval 'works window click --step "click 50% 50%" && ! says "left the picture unchanged"'
check "light and dark that differ draw no warning" eval '! says "warning: light and dark"'
check "input that reaches nothing is noted" \
  eval 'works window miss --theme dark --step "key F9" && says "left the picture unchanged"'
check "identical light and dark draw a warning, not a failure" \
  eval 'works window deaf && says "warning: light and dark are identical"'

check "the probe runs" works probe x --theme dark
for line in "home hidden" "ssh hidden" "neighbour hidden" "repos hidden" "dotenv hidden" \
  "session-bus hidden" "system-bus hidden" "var/lib hidden" "var/tmp hidden" "mnt hidden" \
  "srv hidden" "opt hidden" "boot hidden" "root hidden" "socket unreachable" \
  "$root read-only" "/usr read-only" "/ read-only" "/etc read-only" "victim out of reach"; do
  check "in the sandbox: ${line/"$root"/the checkout}" probe_says "$line"
done

check "a symlinked captures directory fails the run" \
  fails_saying "replaced the captures' directory" links x
check "its destination keeps its files" grep -qx treasure "$base/outside/390-dark.png"
check "the next run leaves them too" rerun_spares_outside
check "links, pipes, and unexpected files are not taken" takes_only_captures

check "a forged process id doesn't delay an interrupt" ends_after INT liar x --theme dark --step 'wait 60'
check "nor stop another process" kill -0 "$victim"
for signal in INT TERM KILL; do
  check "$signal ends every process of a session" ends_after "$signal" window long --step 'wait 60'
done
check "$signal leaves a directory behind" eval '! no_leftovers'
check "the next run sweeps it" eval 'works window sweep --theme dark && no_leftovers'
for signal in INT TERM KILL; do
  check "$signal ends a build and its children" build_ends_after "$signal" slow-build x
done

check "a program that exits fails, with its log" eval 'fails_saying "the program exited" crash x && says boom'
check "one that exits once its window is up fails" fails_saying "the program exited" window exit --step 'wait 2'
check "one with no window fails at the timeout" fails_saying "no window appeared" silent x --timeout 3
check "one that never rests fails at the timeout" fails_saying "kept changing" window spin --timeout 6
check "words that are in the tree are waited for" works window words --theme dark --step 'until 20 "'
check "words that never come fail in the time they are given" \
  fails_saying "didn't come within 2 s" window words --step 'until 2 never said'
check "a panic on a thread fails" fails_saying "the program panicked" window panic --step 'wait 2'
check "a dead pointer fails, with the reason" \
  fails_saying "the pointer's process ended" pointer-killer x --step 'wait 5' --step 'click 50% 50%'
check "a killed session fails, and says so" \
  fails_saying "the session was killed" suicide x --step 'wait 6'
# shellcheck disable=SC2016 # eval expands it
check "a build is given as it is written" \
  eval 'works as-written x --theme dark && [ "$(cat "$root/.agent/state/written")" = "[mine] yes" ]'
check "a failed build fails" eval 'fails_saying "the build failed" broken x && says "no such crate"'

start_look window twice --theme dark --step 'wait 6'
wait_for_space
check "a second run of the same target and name is refused" fails_saying "another run" window twice
check "a run with another name goes on beside it" works window beside --theme dark
check "the first finishes" wait "$runner"
runner=''
check "and its captures are in place" test -f "$root/.state/shots/window/twice/390-dark.png"

echo
if [ "$failures" -ne 0 ]; then
  echo "look-test: $failures broken" >&2
  exit 1
fi
echo "look-test: every promise holds"
