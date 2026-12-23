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
typed="Hello from CI, 42"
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
  grep -v "bakeoff-egui-ios\[" "$out/system.log" | tail -n 40
  tail -n 40 "$out/system.log"
  for report in "$out"/*.ips; do
    [[ -e $report ]] || continue
    echo "--- $report"
    head -c 6000 "$report"
  done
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
grep -qxF ready "$log" || { cat "$log" || true; echo "fail: the app hadn't drawn after two minutes"; exit 1; }

osascript -e 'tell application "Simulator" to activate' -e 'delay 2' \
  -e "tell application \"System Events\" to keystroke \"$typed\""
# A slow runner's keys arrive late: on 2026-12-23 the last word hadn't after 10 s. So it waits for them, a minute at
# most.
want="field: \"$typed\""
for _ in $(seq 60); do
  grep -qxF "$want" "$log" && break
  sleep 1
done
xcrun simctl io "$udid" screenshot "$out/2-typed.png"
# The on-screen keyboard, which a hardware keyboard keeps hidden. Only to look at.
osascript -e 'tell application "System Events" to keystroke "k" using command down' || true
sleep 4
xcrun simctl io "$udid" screenshot "$out/3-keyboard.png"

xcrun simctl spawn "$udid" launchctl list | grep "$bundle" || echo "the app isn't running"
cat "$log"
if grep -qxF "$want" "$log"; then
  echo "pass: the app read back $want"
else
  echo "fail: the app never printed $want"
  exit 1
fi
