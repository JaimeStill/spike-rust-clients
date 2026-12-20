#!/usr/bin/env bash
# Builds the app for the simulator on an Apple Silicon Mac, and bundles it as
# target/Bakeoff.app. See ../README.md
set -euo pipefail
cd "$(dirname "$0")/.."

target=aarch64-apple-ios-sim
export IPHONEOS_DEPLOYMENT_TARGET=14.0
SECONDS=0
cargo build --locked --release --target "$target"
echo "build: ${SECONDS}s"
app=target/Bakeoff.app
rm -rf "$app"
mkdir -p "$app"
cp "target/$target/release/bakeoff-egui-ios" "$app/"
cp ios/Info.plist "$app/"
codesign --force --sign - "$app"
du -sh "$app" "$app/bakeoff-egui-ios"
