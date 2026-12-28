#!/usr/bin/env bash
# Installs packages of the Android SDK: sdk.sh LOG PACKAGE...
# A download is held to a time, and tried three times. On 2026-12-28 the emulator's image came broken: sdkmanager warned of
# "Error on ZipFile unknown archive" and ended with 1. What it left of a try goes before the next, which so fetches all of it
# anew and doesn't go on from a file that may be the broken one.
set -eu
log=$1
shift
for try in 1 2 3; do
  # Without pipefail: `yes` ends by a broken pipe.
  if yes 2> /dev/null | timeout --kill-after=10 300 "$ANDROID_HOME/cmdline-tools/latest/bin/sdkmanager" --install "$@" >> "$log"; then
    exit 0
  fi
  echo "sdk: try $try failed" >&2
  rm -rf "$ANDROID_HOME/.downloadIntermediates" "$ANDROID_HOME/.temp"
done
exit 1
