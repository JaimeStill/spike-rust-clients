#!/usr/bin/env bash
# Installs packages of the Android SDK: sdk.sh LOG PACKAGE...
# A download is held to a time, and tried three times: on 2026-12-28 the emulator's image came broken ("Error on ZipFile
# unknown archive"). sdkmanager keeps what it downloaded, and would unpack the same broken file again, so that goes between
# the tries. It holds each file to the checksum in Google's list itself.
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
