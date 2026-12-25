#!/usr/bin/env bash
# Boots a simulator, opens the app, types into its field from the Mac's keyboard,
# and fails unless the app prints what was typed. Captures go to the folder given.
# macOS has no timeout(1): the workflow's step limits bound what could hang.
# See ../README.md
set -euo pipefail
mkdir -p "${1:?a folder for the captures}"
out=$(cd "$1" && pwd)
cd "$(dirname "$0")/.."
app=target/Bakeoff.app
bundle=dev.bakeoff.egui-ios
# What is typed, a piece at a time.
pieces=("H" "ello" " from" " CI," " 42")
# The most seconds that the typing may take, all pieces together. The step has ten minutes for everything.
typing=120
missing=""
log=$out/app.log

xcrun simctl list runtimes available | tee "$out/runtimes.txt"
udid=$(xcrun simctl list devices available --json | python3 -c '
import json, sys
devices = json.load(sys.stdin)["devices"]
phones = [(runtime, d) for runtime, ds in devices.items() if "iOS" in runtime
          for d in ds if d["name"].startswith("iPhone")]
runtime, device = sorted(phones, key=lambda p: p[0])[-1]
print(device["udid"])
print(runtime, device["name"], file=sys.stderr)')

# Keys typed on the Mac go to the simulated phone as from a hardware keyboard.
defaults write com.apple.iphonesimulator ConnectHardwareKeyboard -bool true
xcrun simctl boot "$udid" || echo "already booted"
keep() {
  xcrun simctl spawn "$udid" log show --last 10m --style compact \
    --predicate 'process == "bakeoff-egui-ios" OR eventMessage CONTAINS "bakeoff"' >"$out/system.log" 2>&1 || true
  find ~/Library/Logs/DiagnosticReports -newer "$app" -print 2>/dev/null || true
  cp ~/Library/Logs/DiagnosticReports/*bakeoff* "$out/" 2>/dev/null || true
  echo "--- the system's log of the app, last lines"
  { grep -v "bakeoff-egui-ios\[" "$out/system.log" || true; } | tail -n 40
  tail -n 40 "$out/system.log"
  for report in "$out"/*.ips; do
    [[ -e $report ]] || continue
    echo "--- $report"
    head -c 6000 "$report"
  done
  [[ -n $missing ]] || return 0
  local said="system.log has nothing of the app, so it can't tell of iOS's keyboard" sign
  if grep -qF "bakeoff-egui-ios[" "$out/system.log"; then
    said="in system.log"
    for sign in failedConnection "Keyboard queue task timeout detected"; do
      said+=", \"$sign\" $(grep -cF "$sign" "$out/system.log" || true) times"
    done
  fi
  echo "fail: $missing; $said"
}
trap keep EXIT
xcrun simctl bootstatus "$udid" -b
open -a Simulator --args -CurrentDeviceUDID "$udid"
sleep 10

xcrun simctl install "$udid" "$app"
export SIMCTL_CHILD_RUST_LOG=info SIMCTL_CHILD_RUST_BACKTRACE=1
xcrun simctl launch --terminate-running-process --stdout="$log" --stderr="$log" "$udid" "$bundle"
# Keys typed before the app has drawn go nowhere: on 2026-12-23 its window was still black after 15 s.
for _ in $(seq 120); do
  grep -qxF ready "$log" && break
  sleep 1
done
xcrun simctl io "$udid" screenshot "$out/1-opened.png"
grep -qxF ready "$log" || { cat "$log" || true; missing="the app hadn't drawn after two minutes"; exit 1; }

osascript -e 'tell application "Simulator" to activate' -e 'delay 2'
# A trial, against the loss of typed text (CI run 51740052672, 2026-12-25). There 38 key events reached the app within
# 50 ms; 0.2 s later iOS's keyboard arbiter logged failedConnection, the text session ended, and the next began seven
# seconds after. What was typed last never came. Why the connection failed isn't known: two runs that passed had the same
# burst. So one character goes first, then a wait longer than that one run's gap, which it may set off, and then the
# rest, each piece once the app has printed all before it. None is typed twice: a key that our own code loses has to
# fail this.
gap=15
typed=""
number=0
deadline=$((SECONDS + typing))
for piece in "${pieces[@]}"; do
  typed+=$piece
  number=$((number + 1))
  want="field: \"$typed\""
  osascript -e "tell application \"System Events\" to keystroke \"$piece\""
  until grep -qxF "$want" "$log"; do
    if ((SECONDS >= deadline)); then
      missing="piece $number of ${#pieces[@]}, \"$piece\", didn't arrive within $typing s of typing: the app never printed $want"
      break 2
    fi
    sleep 1
  done
  ((number > 1)) || sleep "$gap"
done
xcrun simctl io "$udid" screenshot "$out/2-typed.png"
# The on-screen keyboard, which a hardware keyboard keeps hidden. Only to look at.
osascript -e 'tell application "System Events" to keystroke "k" using command down' || true
sleep 4
xcrun simctl io "$udid" screenshot "$out/3-keyboard.png"

xcrun simctl spawn "$udid" launchctl list | grep "$bundle" || echo "the app isn't running"
cat "$log"
# What is missing is said at the end, by keep, which reads the system's log.
[[ -z $missing ]] || exit 1
echo "pass: the app read back $want"
