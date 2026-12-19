# The egui sample on Android

The [egui sample](../egui/README.md), unchanged, behind an Android entry point. CI builds it and drives it
on an emulator: `.github/workflows/android.yml`. It is throwaway, as the samples are.

- `src/lib.rs` is the entry point. `setprop debug.bakeoff.shell 1` turns on `insets.rs` and
  `keyboard.rs`, which add what eframe and winit leave out, through public interfaces alone.
- `android/app` packages the library with Gradle around `GameActivity`, without Java of our own.
- `android/ime` is an input method that broadcasts drive, to check composing step by step.
- `ci/build.sh` builds, `ci/emulator.sh` starts the emulator, and `ci/drive.py` is the test.
