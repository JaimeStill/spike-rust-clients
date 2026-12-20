# Our toolkit on the iOS simulator

0002's check 6: the fixture's answer in our transcript component and a field above it, on our toolkit and
`native-egui`, behind an iOS entry point. CI builds it and drives it on a simulator:
`.github/workflows/ios.yml`. It is throwaway, as the samples are.

- eframe does the window, the drawing, and the keyboard, through winit's UIKit backend and wgpu on Metal.
  There is no shell of ours, unlike Android.
- `src/main.rs` is the entry point and `src/screen.rs` the screen. What is typed is printed to the standard
  error as `field: "…"`.
- `ios/Info.plist` makes the bundle. There is no Xcode project: `ci/build.sh` builds with Cargo and bundles
  by hand, signed ad hoc, for the simulator alone.
- `ci/simulator.sh` boots a simulator, opens the app, types from the Mac's keyboard through System Events,
  and fails unless the app printed what was typed.
- `native-egui` leaves eframe's clipboard, system fonts, Wayland, and X11 out on iOS: arboard, beneath the
  clipboard, builds Wayland's code there, since egui-winit leaves it out on Android alone.
