# Our toolkit on the iOS simulator

0002's check 6: the fixture's answer in our transcript component and a field above it, on our toolkit and
`native-egui`, behind an iOS entry point. CI builds it and drives it on a simulator:
`.github/workflows/ios.yml`. It is throwaway, as the samples are.

- eframe does the window, the drawing, and the keyboard, through winit's UIKit backend and wgpu on Metal.
  There is no shell of ours, unlike Android.
- `src/main.rs` is the entry point and `src/screen.rs` the screen. What is typed is printed to the standard
  error as `field: "…"`, and `ready` once, at the third drawing.
- `ios/Info.plist` makes the bundle. There is no Xcode project: `ci/build.sh` builds with Cargo and bundles
  by hand, signed ad hoc, for the simulator alone.
- `ci/simulator.sh` boots a simulator, opens the app, waits for `ready`, types from the Mac's keyboard through System Events,
  a piece at a time, and fails unless the app printed each.
- `native-egui` leaves eframe's clipboard, system fonts, Wayland, and X11 out on iOS: arboard, beneath the
  clipboard, builds Wayland's code there, since egui-winit leaves it out on Android alone.

## What it showed

From CI run 50684528937, on an iPhone 17 simulator with iOS 26.5, on `macos-latest`. The pictures are the
run's `shots` artifact: `gh run download 50684528937 -n shots`.

| | |
|---|---|
| Builds, opens, draws through wgpu on the simulator's Metal | Works, once wgpu is asked for what the adapter has |
| Typing from a hardware keyboard: letters, capitals, a comma, digits, spaces | Works: the app printed `field: "Hello from CI, 42"` |
| The on-screen keyboard, for the field with the focus | Comes up, and covers the screen's lower half, which isn't moved |
| The safe area at the top | Kept, through `Context::content_rect` |
| 東京倉庫 in the fixture | Boxes: no font has it, as the system's fonts are left out on iOS |

- **Ours:** 164 lines of Rust, 136 without comments and blanks, with 36 of `Cargo.toml` and 34 of `Info.plist`,
  234 in all. `native-egui`'s manifest gains 5. The CI scripts are 88 more, and the workflow 44.
- **What got in the way:** egui-wgpu 0.38.1 asks every backend but GL for WebGPU's default limits
  (`src/setup.rs`, line 264). The simulator's Metal has 15 variables between stages, not 16, so eframe ended the app
  with `Limit 'max_inter_stage_shader_variables' value 16 is better than allowed 15`, and printed it nowhere but its
  log. arboard builds Wayland's code on iOS, as egui-winit leaves it out on Android alone (its `Cargo.toml`, line 146).
- **Typing goes through `UIKeyInput` alone** (winit 0.30.13, `src/platform_impl/ios/view.rs`, lines 338 to 353):
  each letter comes as a key, and winit ignores where the caret is (`window.rs`, line 366). So nothing marks text
  being composed, and Japanese, Chinese, dictation, and the keyboard's corrections and suggestions can't work as on
  other apps. Typed here are letters from the Mac's keyboard, not taps on the on-screen one.
- **Not shown:** a real iPhone, the device's build (`aarch64-apple-ios`), signing, taps on keys, Backspace, rotation,
  going to the background and back, VoiceOver, and frame times.
