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

## Selection by touch, check 5 of decision 0002

`setprop debug.bakeoff.app transcript` shows the fixture's answer in our transcript component instead, on our
toolkit and `native-egui`, inside the same shell (`src/transcript.rs`). Touch is in the toolkit and the
components, so any later screen gets it:

- **The toolkit** (`native-interaction`'s pointer, and `native-view`'s `ui.rs` and `list.rs`): a finger held still for 0.5 s on what
  can be dragged is a second press there, which selects a word. `Ui::place_handle` places a handle, which a
  finger drags from the moment it touches, and the list doesn't scroll under it. `Drag::Began` says whether a
  finger began it.
- **The components** (`native/native-components/src/grips.rs`): two handles and a menu with Copy, declared and shown by
  whatever selects text. The transcript shows them while a finger made its selection, moves each end with its
  handle, and lets go of the selection once it's copied, as a phone does.
- **The clipboard** (`src/clipboard.rs`): egui-winit has none on Android, so the shell sends egui's copy to
  Android's `ClipboardManager` through JNI.

`ci/select.py` runs first on the emulator and fails the job when the copied text is wrong: a long press, Copy,
and the clipboard read back; then a long press, the end handle to the paragraph's end, the start handle to the
heading's start, and Copy. The clipboard is read by `ClipReader` in the test input method's package, since
Android lets only the focused app or the default input method read it. `native/native-components/tests/it/touch.rs`
drives the same gestures on both backends without a screen.

**Result: passes**, in CI run 50682634304 on an API 36 emulator, at e118d55:

- A long press selected "The", and Copy put exactly `The` on Android's clipboard.
- After a second long press, the end handle went to the paragraph's last letter, and the start handle to the
  heading's first. Copy put exactly the heading, a blank line, and the paragraph there, which is what the
  highlight shows (`select-start-moved.png`).
- The pictures are `select-*.png` in the run's `shots` artifact: `opened`, `word`, `word-copied`, `again`,
  `end-moved`, `start-moved`, `both-copied`.
- It took 251 lines of ours, without blanks and comments, over a limit of 600: 51 in the toolkit, 66 in
  `grips.rs`, 86 in the transcript, and 48 for the clipboard. Showing the transcript here takes 59 more, and the
  shell's changes 29.

What came up on the way:

- **egui-winit has no clipboard on Android.** `egui-winit-0.38.1/src/clipboard.rs` compiles arboard out
  there (lines 129 to 139) and keeps the text in memory (line 141). `src/clipboard.rs` is the way around it.
- **egui's own long press can't be used.** `InputState::is_long_touch`, at
  `egui-0.38.1/src/input_state/mod.rs:938`, is private to egui. The toolkit has its own, and wakes itself,
  since nothing arrives while a finger stays still.
- **Our toolkit's tree needs to know when it's asked for.** The shell's loop now tells it, through
  `native_egui::note_request`, as `native-egui`'s own loop does. Before that, uiautomator saw no nodes of ours.
- **`native-egui` draws from the window's corner, and ignores the safe area.** `src/transcript.rs` moves the
  transcript below the status bar itself. That belongs in `Program`.
- **A tap on Copy took the focus.** Once Copy was gone, the focus went on to a link, and the view jumped
  250 pixels to show it. Copy now never takes the focus, and `touch.rs` checks that the view stays.
- **A text's box in the tree reaches the window's bottom**, so `select.py` finds where the paragraph ends from
  the next heading.
- **A long press of 1.2 s sometimes made no selection**, in about one run in three at the end of 2026-12
  (runs 50727422586, 50731871560, 50936833109, 50946792747): the toolkit knows a press is long only by a frame drawn
  while the finger is down, and this emulator's frames take up to 1.4 s (logcat's Davey lines), most after a dump of
  the tree. `select.py` lets the app settle, holds for 2 s, and presses once more where no selection came, with a
  `RETRY` note. Timing a press by its events' own times, as Android's `GestureDetector` does, needs times egui's
  events don't carry.

**Not shown:** a real phone's thumb on handles 48 points wide, the system's own long-press time (ours is a fixed
0.5 s), menus of other makers over ours, dragging at a real frame rate, TalkBack, and the arm64 APK. The handles
and the menu also cover some of the text they select, as the pictures show.

## What it showed

From CI run 50555625952, on an API 36 emulator. *Plain* is the sample unchanged, and *shell* is the same
APK with our 475 lines switched on. It needs no fork, patch, or git source.

| | Plain | Shell |
|---|---|---|
| Builds, opens, draws through wgpu (Vulkan, in software) | Works | Works |
| Tap, drag to scroll | Works | Works |
| Safe area | Draws under the status bar, and the keyboard covers the field | Works, in landscape too |
| Typing with Gboard: letters, correction, a suggestion, backspace, é from the popup | Nothing arrives | Works |
| Composing 你好 and 日本, an emoji, deleting, moving the cursor, through our test input method | Nothing arrives | Works |
| Rotation, background and return | Keeps its process | Keeps its process and the typed text |
| Back, then reopening | Hangs on the splash screen | Opens afresh, so an unsent draft is lost |
| Accessibility nodes with names | 0 | 21 |

- **Still wrong with the shell:** status-bar icons are white on white. Long press only moves the cursor, and
  an answer can't be selected by touch, since egui turns that off. Landscape leaves little room.
- **Still to write** (*estimates*): clipboard, 80 to 150 lines; theme and icon color, 50 to 100; Back as
  navigation, 50 to 100; saved state, 50 to 100; touch selection with handles and a menu, 300 to 600.
- **Not shown:** a real Chinese or Japanese keyboard, Gboard's own Enter, TalkBack, a fling, frame rate, or any
  real phone. The arm64 APK was built and never run.
- **One odd result:** Gboard once offered and entered `tomorr3`. 3 is what a long press on E types, so a
  tap on the slow emulator probably counted as one. Nobody confirmed that.
- **Before any of this is reused:** typing reads the field from the accessibility tree, so whatever trims the
  tree can break typing. Typed text goes to the log. Containers claim the whole window as their bounds.
  The 475 lines count comments and blanks, and leave out the 84 of `lib.rs`.
- **Size:** the arm64 APK is 18.9 MB. `deny.toml` covers the crates and not the Maven packages, whose
  licenses nobody has checked.
