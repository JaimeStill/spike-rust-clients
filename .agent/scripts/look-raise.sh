#!/bin/sh
# A second launch brings the running window to the front, by xdg-activation: the look target `app-raise` runs this
# inside look's sandbox, from the checkout. It exits 1 on the first outcome that isn't as wanted, which fails the
# run; otherwise it waits on the first window, for the capture. `second` is the launch sway's exec starts, which
# says whether it was given a token, never the token.
#
# Sway is set to focus on activation (its default only marks the window urgent), so that what is tried is the
# token: a launch without one must not take the focus, and one with one must, in view and from another workspace.
set -u
export XDG_CONFIG_HOME=/tmp/m/config XDG_STATE_HOME=/tmp/m/state XDG_CACHE_HOME=/tmp/m/cache XDG_DATA_HOME=/tmp/m/data
app=target/debug/mikoshi-app
if [ "${1:-}" = second ]; then
  echo "token ${XDG_ACTIVATION_TOKEN:+given}" >/tmp/m/token.txt
  exec "$app"
fi

focused() { swaymsg -t get_tree | jq -r '[.. | objects | select(.pid? and .focused)][0].app_id // "none"'; }
urgent() { swaymsg -t get_tree | jq -r '[.. | objects | select(.pid? and .urgent) | .app_id] | join(",")'; }
expect() {
  if [ "$2" = "$3" ]; then
    echo "pass: $1: $3"
  else
    echo "FAIL: $1: wanted $2, got $3" >&2
    exit 1
  fi
}
by_exec() {
  rm -f /tmp/m/token.txt
  swaymsg exec "sh .agent/scripts/look-raise.sh second" >/dev/null
  sleep 3
  expect "the launch by exec was given a token" "token given" "$(cat /tmp/m/token.txt)"
}

mkdir -p /tmp/m
"$app" & first=$!
sleep 8
swaymsg "focus_on_window_activation focus" >/dev/null
wev >/dev/null & sleep 2
expect "wev takes the focus" wev "$(focused)"

env -u XDG_ACTIVATION_TOKEN "$app" || expect "a launch with no token hands over" 0 "$?"
sleep 2
expect "a launch with no token leaves the focus" wev "$(focused)"
expect "and asks for attention" Mikoshi "$(urgent)"

swaymsg '[app_id="wev"] focus' >/dev/null; sleep 1
by_exec
expect "a launch with a token raises the window in view" Mikoshi "$(focused)"

swaymsg workspace 5 >/dev/null
wev >/dev/null & sleep 2
expect "on another workspace, wev has the focus" wev "$(focused)"
by_exec
expect "a launch with a token raises the window from another workspace" Mikoshi "$(focused)"

wait "$first"
