#!/usr/bin/env bash
# Starts a headless emulator and runs the checks on it: emulator.sh API APKS OUT
# See ../README.md
set -eu
api=$1 apks=$2 out=$3
image="system-images;android-$api;google_apis;x86_64"
tools=$ANDROID_HOME/cmdline-tools/latest/bin
mkdir -p "$out"
ANDROID_AVD_HOME=$(mktemp -d)
export ANDROID_AVD_HOME

yes 2> /dev/null | "$tools/sdkmanager" --install emulator platform-tools "$image" > "$out/sdkmanager.txt"
echo no | "$tools/avdmanager" create avd --force --name check --package "$image" --device pixel_6
"$ANDROID_HOME/emulator/emulator" -avd check -no-window -no-audio -no-boot-anim -no-snapshot \
  -gpu swiftshader_indirect -memory 4096 -cores 4 > "$out/emulator.txt" 2>&1 &
emulator=$!
trap 'kill "$emulator"' EXIT

PATH=$ANDROID_HOME/platform-tools:$PATH
timeout 120 adb wait-for-device
# shellcheck disable=SC2016 # the device's shell expands it
timeout 300 adb shell 'until [ "$(getprop sys.boot_completed)" = 1 ]; do sleep 1; done'
adb install "$apks"/app/build/outputs/apk/release/app-x86_64-release.apk
adb install "$apks"/ime/build/outputs/apk/release/ime-release.apk
# Selection by touch fails the job when it copies the wrong text. The older steps only take notes.
selected=0
timeout 600 python3 "$(dirname "$0")/select.py" "$out" || selected=$?
python3 "$(dirname "$0")/drive.py" "$out"
# A screen that couldn't be captured leaves an empty file, and the upload only warns when there is none.
[ -n "$(find "$out" -name '*.png' -size +0 -print -quit)" ] || { echo "fail: no capture was made" >&2; exit 1; }
exit "$selected"
