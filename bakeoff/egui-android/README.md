# The egui sample on Android

The [egui sample](../egui/README.md), unchanged, behind an Android entry point. CI builds it and drives it
on an emulator: `.github/workflows/android.yml`. It is throwaway, as the samples are.

- `src/lib.rs` is the entry point. `setprop debug.bakeoff.shell 1` turns on `shell.rs`, with
  `insets.rs` and `keyboard.rs`. They add what eframe and winit leave out, through public
  interfaces alone: the safe area, the keyboard's text, bounds that make the accessibility tree
  visible, and an end to the process when its activity is gone.
- `android/app` packages the library with Gradle around `GameActivity`, without Java of our own.
- `android/ime` is an input method that broadcasts drive, to check composing step by step.
- `ci/build.sh` builds, `ci/emulator.sh` starts the emulator, and `ci/drive.py` is the test.

Without the shell, `ci/drive.py` can read neither the tree nor the field, so it taps fixed places
and leaves the answer to the pictures. A step that fails is noted in `notes.txt` and doesn't fail
the job. The emulator draws about two full-size frames a second, so it can't show a fling coasting:
egui needs three positions within 0.1 s to give one a speed.
