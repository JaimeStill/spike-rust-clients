#!/usr/bin/env bash
# Starts a sound server of its own in the sandbox that tests/it/pipewire.rs makes, then runs what it is given. It refuses
# to go on where a sound device, or a server of a person's, is in reach.
set -euo pipefail
if [[ -e /dev/snd || -n "$(ls -A "$XDG_RUNTIME_DIR")" ]]; then
  echo "a sound device or a server of somebody's is here" >&2
  exit 1
fi
dbus-daemon --session --address="$DBUS_SESSION_BUS_ADDRESS" --nofork --nopidfile &
# Each looks for the one before it once, as it starts.
await() {
  for _ in {1..500}; do
    [[ -S "$1" ]] && return
    sleep 0.02
  done
}
await "${DBUS_SESSION_BUS_ADDRESS#unix:path=}"
pipewire &
await "$XDG_RUNTIME_DIR/pipewire-0"
wireplumber &
# The server and each program that asks for it make this folder where it isn't there, and a server that is second ends.
mkdir -m 700 "$XDG_RUNTIME_DIR/pulse"
"$(dirname "$0")/server.sh"
# The session's manager may be slower than the way out is, and until it is there no stream is answered: so one is played
# through first, of a twentieth of a second.
for _ in {1..100}; do
  if [[ "$(pactl get-default-sink 2>/dev/null)" == nowhere ]] &&
    head -c 9600 /dev/zero | timeout 1 pacat --raw --rate=48000 --channels=2 --format=s16le; then
    exec "$@"
  fi
  sleep 0.1
done
echo "the sound server never came up" >&2
exit 1
