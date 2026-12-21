# The GPUI sample

The [bake-off](../README.md)'s screen in gpui 0.3.0 and gpui-component 1.0.0, through gpui-kit 1.0.0.
Every row of the spec now works, with limits to selection given [below](#selection). An independent
check found three faults in the first version, all the sample's, two of them easy to make in this
framework:

- Space did nothing on the dialog's Cancel and Create.
- Enter confirmed the dialog wherever focus was: in an empty field, on Cancel, and on the corner
  Close.
- From 720px up to about 1,000px, the answer was crushed to as little as 60px.

What the sample had to supply itself is under [What the framework lacked](#what-the-framework-lacked).

`bakeoff/gpui/captures.sh` takes every capture named here, into `.state/shots/gpui/NAME/`. Each
directory's `sheet.png` shows its captures together. `bakeoff/gpui/measure.sh NODE` takes the frame
measurements, on the GPU whose render node it is given and on software rendering.

## Measurements

Taken on one laptop, on 2026-12-19, with the toolchain `mise.toml` pins.

| Measure | Value | Command |
|---|---|---|
| Release binary, stripped, with the SQL grammar that highlights code | 54,366,312 bytes | `stat -c %s target/release/bakeoff-gpui` |
| Clean release build | 3m08s, 17m46s of processor time | `time cargo build --release --locked -j 8`, with `target/` removed |
| Packages, Linux | 523, this one included | `cargo tree --locked -e normal,build --prefix none --target x86_64-unknown-linux-gnu`, markers removed, `sort -u` |
| Resident memory, `main` at rest | 265 MiB: 101 private, 157 of mapped files | `VmRSS`, `RssAnon`, and `RssFile` in `/proc/PID/status`, from the host, while `look` held the program |
| The same, list scrolled to the end | 265 MiB, 0.2 more | `look -- gpui main --step 'scroll 470 400 down 250'`, 40 times |

The wheel skips rows. In the measuring build, which steps through every row, memory also stayed
level: 269 MiB before and after. Both are on software rendering, where Mesa's LLVM is among the
mapped files.

### Frames

From `bakeoff/gpui/measure.sh /dev/dri/renderD129`, at 1280px, three runs each, given as a range.
Scrolling moves 320px a frame through all 10,000 rows, and builds 23 or 24 rows a frame.

| | Adapter | Frame work, median | 95th | Presented a second | Processor time a frame |
|---|---|---|---|---|---|
| Scroll | llvmpipe | 5.24 to 5.25 ms | 6.4 to 6.6 ms | 62 | 26 ms |
| Scroll | Intel Arc (Meteor Lake) | 2.28 to 2.33 ms | 2.6 to 2.8 ms | 61 | 2.3 to 2.4 ms |
| `live` | llvmpipe | 5.16 to 5.31 ms | 6.3 to 6.6 ms | 50 | about 28 ms |
| `live` | Intel Arc (Meteor Lake) | 2.13 to 2.26 ms | 2.9 to 3.4 ms | 50 | about 2.8 ms |

- Frame work runs from the start of GPUI's `Window::draw` to the return of its platform submission.
  That includes any wait for a free buffer, so it is an upper bound. It comes from GPUI's own profiler.
- Processor time covers every thread, llvmpipe's drawing threads included, so on software it is
  several times the frame work. For `live` it is one run, the stream held for five seconds to set the
  start apart, over about 435 frames. The independent check measured 26 and 3.2 ms.
- An earlier single run gave 4.77 ms for scrolling on Intel. Neither these runs nor the check's three
  repeated it, and I don't know its cause.
- The longest `live` frame is the first, which loads fonts and shaders: about 245 ms on software and
  31 ms on Intel.
- The private display refreshes 60 times a second, which caps the scroll. `live` presents one frame
  for each piece of text, and the sample's 16ms timer fires about every 20ms.
- GPUI ignores `WGPU_BACKEND`. It lists every Vulkan and GL adapter and takes the first that can draw
  to the window. `look`'s compositor draws in software, so GPUI falls back to llvmpipe there even with
  a GPU present. `measure.sh` puts the compositor on the GPU too.
- The laptop's NVIDIA GPU has no numbers: sway did not start on it.

### A long conversation

`live`'s five answers stream after others that are already there: either the start of the same message,
or a message each. Median frame work, one run:

| Answers before | Same message, llvmpipe | Same message, Intel | A message each, llvmpipe | A message each, Intel |
|---|---|---|---|---|
| 5 | 6.2 ms | 3.6 ms | 5.4 ms | 2.3 ms |
| 50 | 15.1 ms | 11.8 ms | 5.2 ms | 2.7 ms |
| 200 | 59.5 ms | 57.5 ms | 5.3 ms | 2.5 ms |

Processor time per presented frame, from outside the program, is the figure to set beside egui's. It is
on the Intel GPU, three runs each, from `bakeoff/gpui/measure.sh /dev/dri/renderD129 lengths`, with the
stream held for five seconds to leave startup out:

| Answers before | Same message | Memory | A message each | Memory |
|---|---|---|---|---|
| 5 | 3.1 to 3.3 ms | 173 MiB | 2.3 to 2.4 ms | 169 MiB |
| 50 | 11.4 to 11.9 ms | 224 to 225 MiB | 2.3 to 2.4 ms | 176 MiB |
| 200 | 104.5 to 117.4 ms | 385 to 387 MiB | 2.5 to 2.6 ms | 202 MiB |

This isn't measured quite as egui's is. The processor time leaves startup out but the frame count keeps
it, so these figures may be up to a tenth low. For 200 copies in one message it's the reverse: the stream
outlasts the frame count, so read that figure as an upper bound. GPUI also draws one piece of text a
frame and falls behind a fast stream, where egui keeps to the clock.

The cost follows the length of the message that streams, not of the conversation. An answer of 50
copies, some 58,000 characters, takes most of a 60Hz frame, and one of 200 drops to 16 frames a second.
`LOOK_EARLIER` sets the number and `LOOK_SPLIT` makes them separate.

## Behavior

| Part | Result | Evidence |
|---|---|---|
| Tree | Works, with the sample's own keys | `tree-keys`, `tree-loading`, test `the_tree_loads_children_when_a_row_first_opens` |
| List | Works, with the sample's own keys | `list-keys`, `list-end`, test `the_list_moves_by_key_and_builds_only_the_rows_in_view` |
| Answer: Markdown while it streams | Works | `streaming`, `live` |
| Answer: follows the end unless scrolled up | Works | `stream-scrolled` |
| Answer: one drag across table and code, copied | Works from the heading, as the spec asks. Not from inside a table | `copy-paste`, pasted into the text field; `select-from-cell` |
| Answer: selection survives the stream | Works, but one that ends where text is arriving grows | `stream-select`, `select-growing-cell`, test `a_selection_survives_the_stream` |
| Answer: link | Works by pointer. No key reaches it | `link`, whose log holds `item:carrier`; `tab-order` |
| Text field | Works | `send`, test `enter_sends_and_shift_enter_breaks_the_line` |
| Text field: input methods | Partly. With Hangul, the Enter that accepts the text also sends it | `ime-pinyin`, `ime-mozc`, `ime-hangul` |
| Dialog | Works. A click on the top 34px of the window loses focus | `dialog-mouse`, `dialog-keys`, `dialog-strip`, test `the_dialog_keeps_focus_and_gives_it_back` |
| Dialog: Enter and Space on each control | Works | `outcome-*`, whose logs say how the dialog closed, test `space_and_enter_press_the_dialog_button_in_focus` |
| Controls | Works. After the button back to the end is pressed by key, no focus shows until Tab, which goes to the first button | `tab-order`, `theme-button`, `dialog-keys`, `regions`, `jump-by-key` |
| Theme | Works | `theme-button`, and every screen in both |
| Width | Works | `widths` at 720px and 900px, `regions`, and every screen at 390px |

The tests run without a display: `cargo test --locked`.

### Selection

- A drag that starts inside a table cell stays in that cell, so part of a table can't be selected from
  within. It can't be switched off: `TableCell` in gpui-base's `text/node.rs` records the cell on every
  layout, through a crate-private method, and `confine_to_cell` in `global_state.rs` applies it with no
  setting. Changing it means patching gpui-base or drawing the table ourselves.
- A selection's end is a place on the screen. One that ended past `War` while that cell streamed
  covered `Warehouse`, `7 years`, and `Invo` once more had arrived.
- Cells are joined by single spaces when copied, so `7 years` and its neighbors can't be told apart
  after pasting (`select-table`). List numbers and bullets are left out.

### Contrast

The default theme falls short of 3:1, the least WCAG asks of a control's state: the focus border is
2.5:1 in light, and a selected row without focus is 1.07:1. Its colors can be changed, so the sample
changes them, again after each switch of theme, since switching resets them:

| | Light | Dark |
|---|---|---|
| Focus border, `theme.ring` | 4.7:1 | 7.9:1 |
| Selected row's fill, `theme.list_active` | 1.3:1 | 1.5:1 |
| A bar at the selected row's start, the sample's own | 3.8:1 | 12.4:1 |

A fill alone can't reach 3:1 in light and leave its text readable, so the bar carries it.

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
| Dialog | Named and modal, its field focused. The screen behind it is still listed. The disabled Create shows as enabled, though not focusable |
| Empty and refused | The title alone. The sentence is set as a description, which `--tree` doesn't print |

The tree and list can't be named through gpui-component, so each sits in a named group. Expanded state
is lost below GPUI: accesskit_atspi_common doesn't pass it on, so any framework on AccessKit
would lose it on Linux. The disabled state is lost there too, but only in the version GPUI 0.3.0 uses,
0.19.1: gpui-base sets it, and 0.21.2 passes it on.

## Code

Lines without tests, blanks, or comments: `grep -vcE '^\s*(//|$)' FILE`.

| Names the framework | | Doesn't | |
|---|---|---|---|
| `contexts.rs` | 290 | `fixture.rs` | 140 |
| `app.rs` | 312 | | |
| `documents.rs` | 269 | | |
| `answer.rs` | 239 | | |
| `measure.rs` | 128 | | |
| `notice.rs` | 47 | | |
| `main.rs` | 48 | | |
| `lib.rs` | 9 | | |
| **Total** | **1,342** | | **140** |

The right column understates what could leave the framework: the stream's timing, the tree's loading,
and the measuring sums sit in files that name it.

### What the framework lacked

- **Tree:** no Home, End, or Enter; Left and Right don't move to the parent or first child; Up and Down
  wrap; it isn't in the Tab order; nothing shows focus; there is no lazy loading, and replacing
  the items clears the selection. Most of `contexts.rs` is this.
- **List:** no Home, End, or Page keys; Up and Down wrap; it isn't in the Tab order; nothing shows focus.
- **Both:** the selected row can leave the view when the window changes size.
- **Dialog:** a button refuses focus on a mouse press, so a dialog opened by mouse had no focus to
  return to. The button now holds its own focus handle.
- **Dialog keys:** the framework binds Enter to confirm the whole dialog, over the button in focus. The
  sample unbinds it, and confirms from the field and Create. A plain `Button` in `DialogClose` or
  `DialogAction` answers the pointer but not Space, with no warning. `DialogClose::trigger` is the form
  that works; `DialogAction` has none, so Create dispatches the action itself.
- **Text field:** Tab types an indent, which traps the keyboard. Rebound to leave the field.
- **Links in an answer:** no key reaches them, and the sample leaves that open. gpui-component's
  `TextView` holds one focus for the whole text, and its link handler is for the pointer. Closing it
  means patching gpui-base or drawing links ourselves, as for the table.
- **Markdown:** the dark theme's table heading was close to unreadable. Its color is overridden.
- **Fonts:** GPUI loads a variable font at one weight, so this laptop's default interface font had no
  bold. The sample uses Liberation Sans where it is installed.

Used as they came: streaming Markdown, syntax highlighting, selection, following the end, the button back to the end,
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
