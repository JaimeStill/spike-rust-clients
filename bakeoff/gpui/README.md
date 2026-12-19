# The GPUI sample

The [bake-off](../README.md)'s screen in gpui 0.3.0 and gpui-component 1.0.0, through gpui-kit 1.0.0.
Every row of the spec works. The tree, list, and dialog button needed help to get there, listed under
[What the framework lacked](#what-the-framework-lacked).

`bakeoff/gpui/captures.sh` takes every capture named here, into `.agent/shots/gpui/NAME/`. Each
directory's `sheet.png` shows its captures together.

## Measurements

Taken on one laptop, on 2026-12-19, with the toolchain `mise.toml` pins.

| Measure | Value | Command |
|---|---|---|
| Release binary, stripped | 54,360,808 bytes | `stat -c %s target/release/bakeoff-gpui` |
| Clean release build | 3m08s, 17m46s of processor time | `time cargo build --release --locked -j 8`, with `target/` removed |
| Packages, Linux | 523, this one included | `cargo tree --locked -e normal,build --prefix none --target x86_64-unknown-linux-gnu`, markers removed, `sort -u` |
| Resident memory, `main` at rest | 265 MiB: 101 private, 157 of mapped files | `VmRSS`, `RssAnon`, and `RssFile` in `/proc/PID/status`, from the host, while `look` held the program |
| The same, list scrolled to the end | 265 MiB, 0.2 more | `look -- gpui main --step 'scroll 470 400 down 250'`, 40 times |

The wheel skips rows. In the measuring build, which steps through every row, memory also stayed
level: 269 MiB before and after. Both are on software rendering, where Mesa's LLVM is among the
mapped files.

### Frames

`mise run look -- gpui-measure main --env LOOK_MEASURE=scroll --step 'wait 25'`, and `live` with
`LOOK_MEASURE=stream`, at 1280px. The numbers are in the capture's `.log`. Scrolling moves 320px a
frame through all 10,000 rows, and builds 23 rows a frame.

| | Adapter | Frame work, median | 95th | Longest | Presented a second |
|---|---|---|---|---|---|
| Scroll | llvmpipe | 5.33 ms | 6.43 ms | 8.92 ms | 62 |
| Scroll | Intel Arc (Meteor Lake) | 4.77 ms | 5.43 ms | 6.95 ms | 60 |
| `live` | llvmpipe | 5.28 ms | 6.62 ms | 248 ms | 50 |
| `live` | Intel Arc (Meteor Lake) | 2.32 ms | 3.37 ms | 32.6 ms | 50 |

- Frame work runs from the start of GPUI's `Window::draw` to the return of its platform submission.
  That includes any wait for a free buffer, so it is an upper bound. It comes from GPUI's own profiler.
- One run each. The longest `live` frame is the first, which loads fonts and shaders.
- The private display refreshes 60 times a second, which caps the scroll. `live` presents one frame
  for each piece of text, and the sample's 16ms timer fires about every 20ms.
- GPUI ignores `WGPU_BACKEND`. It lists every Vulkan and GL adapter and takes the first that can draw
  to the window. `look`'s compositor draws in software, so GPUI falls back to llvmpipe there even with
  a GPU present. The GPU rows need the compositor on the GPU too: `--env WLR_RENDERER=gles2
  --env WLR_RENDER_DRM_DEVICE=/dev/dri/renderD129 --env LIBGL_ALWAYS_SOFTWARE=0`.
- The laptop's NVIDIA GPU has no numbers: sway did not start on it.

## Behavior

| Part | Result | Evidence |
|---|---|---|
| Tree | Works, with the sample's own keys | `tree-keys`, `tree-loading`, test `the_tree_loads_children_when_a_row_first_opens` |
| List | Works, with the sample's own keys | `list-keys`, `list-end`, test `the_list_moves_by_key_and_builds_only_the_rows_in_view` |
| Answer: Markdown while it streams | Works | `streaming`, `live` |
| Answer: follows the end unless scrolled up | Works | `stream-scrolled` |
| Answer: one drag across table and code, copied | Works. List numbers and bullets are left out of the copy | `copy-paste`, pasted into the text field |
| Answer: selection survives the stream | Works | `stream-select`, test `a_selection_survives_the_stream` |
| Answer: link | Works by pointer. No key reaches it | `link`, whose log holds `item:carrier`; `tab-order` |
| Text field | Works | `send`, test `enter_sends_and_shift_enter_breaks_the_line` |
| Text field: input methods | Works | `ime-pinyin`, `ime-mozc`, `ime-hangul` |
| Dialog | Works, once the button takes focus on a click | `dialog-mouse`, `dialog-keys`, test `the_dialog_keeps_focus_and_gives_it_back` |
| Controls | Works | `tab-order`, `theme-button`, `dialog-keys`, `regions` |
| Theme | Works | `theme-button`, and every screen in both |
| Narrow window | Works | `regions`, and every screen at 390px |

The tests run without a display: `cargo test --locked`.

### Input methods

| Engine | Composing | Result |
|---|---|---|
| Pinyin | `ni hao` underlined, candidates below the caret | Space gives 你好. Shift+Enter gives `nihao`, with no line break. The next Enter sends |
| Mozc | にはお underlined, suggestions by the caret | Enter and Shift+Enter each accept the text, without sending or breaking. The next Enter sends |
| Hangul | 한 entered, 글 underlined | Enter accepts 한글 and sends it at once |

The Hangul result breaks the spec's letter. I think the engine accepts the text and passes Enter on, as
Korean input commonly does, but I didn't trace it.

## Accessibility tree

`look -- gpui SCREEN --tree` writes it beside each capture, as `WIDTH-THEME.tree.txt`.

| Part | Shows |
|---|---|
| Tree | A tree of named items, one selected. The tree itself has no name, and neither level nor expanded state appears |
| List | A list of named items, only those built, one selected. The list itself has no name |
| Answer | A log holding one document with the whole answer as text. Headings, table, and link are not separate |
| Text field, buttons, tabs | Named, with their states |
| Dialog | Named and modal, its field focused. The screen behind it is still listed |
| Empty and refused | The title alone. The sentence is set as a description, which `--tree` doesn't print |

The tree and list can't be named through gpui-component, so each sits in a named group. Expanded state
is lost below GPUI: accesskit_atspi_common doesn't pass it on, so any framework on AccessKit
would lose it on Linux.

## Code

Lines without tests, blanks, or comments: `grep -vcE '^\s*(//|$)' FILE`.

| Names the framework | | Doesn't | |
|---|---|---|---|
| `contexts.rs` | 277 | `fixture.rs` | 140 |
| `app.rs` | 268 | | |
| `documents.rs` | 253 | | |
| `answer.rs` | 227 | | |
| `measure.rs` | 128 | | |
| `notice.rs` | 47 | | |
| `main.rs` | 40 | | |
| `lib.rs` | 9 | | |
| **Total** | **1,249** | | **140** |

### What the framework lacked

- **Tree:** no Home, End, or Enter; Left and Right don't move to the parent or first child; Up and Down
  wrap; it isn't in the Tab order; nothing shows focus; there is no lazy loading, and replacing
  the items clears the selection. Most of `contexts.rs` is this.
- **List:** no Home, End, or Page keys; Up and Down wrap; it isn't in the Tab order; nothing shows focus.
- **Both:** the selected row can leave the view when the window changes size.
- **Dialog:** a button refuses focus on a mouse press, so a dialog opened by mouse had no focus to
  return to. The button now holds its own focus handle.
- **Text field:** Tab types an indent, which traps the keyboard. Rebound to leave the field.
- **Markdown:** the dark theme's table heading was close to unreadable. Its color is overridden.
- **Fonts:** GPUI loads a variable font at one weight, so this laptop's default interface font had no
  bold. The sample uses Liberation Sans where it is installed.

Used as they came: streaming Markdown, selection, following the end, the button back to the end,
the text field, the dialog's focus trap, tabs, themes, empty states, and the test harness.

## Android and iOS

From the source, with nothing built:

- **iOS:** `gpui_platform_ios` 0.3.0 exists, about 3,600 lines over UIKit, with touch, text input, and
  safe areas. gpui-kit leaves out `application()` there, so `main.rs` would have to supply the platform.
- **Android:** none. `gpui_platform` has no branch for it, and gpui-kit leaves the platform out.

## What GPUI's last three releases broke

From comparing the public names in each release's `src/`, which is crude: it also counts names that
moved to another crate.

| Release | Names gone | Signatures gone |
|---|---|---|
| 0.2.1 | 1 | 2 |
| 0.2.2 | 0 | 1 |
| 0.3.0, 14 months later | 228 | 360 |

In 0.3.0 `App::open_window` became asynchronous, `Window::focus` and `FocusHandle::focus` take a
context, `Task::detach_and_log_err` moved to a trait, and the platforms became separate crates. The
repository already lists 34 more breaking changes for the next release.

gpui-component promises semantic versioning for its own interface from 1.0.0, five days old at this
writing, but says a GPUI upgrade that breaks what it re-exports may come in a minor release.

## Licenses

`cargo deny --locked --all-features check` passes. `deny.toml` differs from the main one only in the
path its first comment names.

## Building on Linux

From the build scripts and the linked libraries, on Debian's names, not tried there:
`libxkbcommon-x11-dev`, which brings the xkbcommon and xcb headers, `libfontconfig-dev`, and
`pkg-config`.
