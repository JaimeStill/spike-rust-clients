#!/usr/bin/env bash
# Builds the library for both kinds of device, and the APKs around it. It needs ANDROID_HOME, the NDK
# in ANDROID_NDK_LATEST_HOME, and Gradle. See ../README.md
set -euo pipefail
cd "$(dirname "$0")/.."

tools=$ANDROID_NDK_LATEST_HOME/toolchains/llvm/prebuilt/linux-x86_64/bin
api=30
export CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER=$tools/aarch64-linux-android$api-clang
export CARGO_TARGET_X86_64_LINUX_ANDROID_LINKER=$tools/x86_64-linux-android$api-clang
for pair in aarch64-linux-android:arm64-v8a x86_64-linux-android:x86_64; do
  target=${pair%%:*}
  name=${target//-/_}
  export "CC_$name=$tools/$target$api-clang" "CXX_$name=$tools/$target$api-clang++" "AR_$name=$tools/llvm-ar"
  SECONDS=0
  cargo build --locked --release --target "$target"
  echo "library for $target: ${SECONDS}s"
  install -D "target/$target/release/libbakeoff_egui_android.so" \
    "android/app/src/main/jniLibs/${pair##*:}/libbakeoff_egui_android.so"
done
SECONDS=0
gradle --project-dir android --no-daemon --console=plain :app:assembleRelease :ime:assembleRelease
echo "packages: ${SECONDS}s"
stat -c '%s %n' target/*/release/*.so android/*/build/outputs/apk/release/*.apk
