# The Iced sample

The [bake-off's](../README.md) sample in Iced's unreleased head, `1778a67` (0.15.0-dev), from a probe
that first showed keyboard focus can be added without a fork. It is throwaway, and records what Iced
gave, what it lacked, and what that cost.

Captures are in `.agent/shots/iced/NAME/` after the command beside them. `look` below stands for
`mise run look -- iced`, and the step files are in [steps](steps/), so that
`look main --name tab --width 1280 --theme light --steps bakeoff/iced/steps/tab.txt` is a whole
command. A name alone in the tables means that form.

## Measurements

Taken on 2026-12-19, on the laptop that measured the other samples. Each figure is the range of three
runs, or one number where they agreed, unless it says otherwise.

| What | Result | Command |
| --- | --- | --- |
| Release binary | 16,615,856 bytes, no fonts in it | `stat -c %s target/release/bakeoff-iced` |
| Clean release build | 66 s (437 s of processor time), one run, downloads not counted | `time CARGO_TARGET_DIR=EMPTY cargo build --release --locked -j 8` |
| Packages on Linux | 249, this one included | `cargo tree --locked -e normal,build --target x86_64-unknown-linux-gnu --prefix none`, marks removed, `sort -u` |
| Memory at rest, software | 193 MB resident, 70 MB of it anonymous | `look main --env BENCH=scroll --step 'wait 26' --width 1280 --theme light --timeout 60` |
| Memory after the whole list, software | 193 to 194 MB | the same run |
| Memory at rest and after, GPU | 61 MB, 14 MB of it anonymous | the same, with the GPU options below |

Memory is `Rss` from `/proc/self/smaps_rollup`.

### Processor time per frame

The user and system time of all threads, from `/proc/self/stat`, over the busy span, divided by the
frames drawn in it. The program reads it itself, in the ordinary build without the profiler. The
answer is `live`, streamed after the number of copies that were there before.

| | llvmpipe | Intel Arc Graphics (MTL), Vulkan |
| --- | --- | --- |
| List, end to end | 16.3 ms | 0.93 to 0.94 ms |
| `live` | 16.7 to 16.8 ms | 1.18 to 1.22 ms |
| 5 copies, one message | 16.2 to 16.3 ms | 1.00 to 1.07 ms |
| 5 copies, a message each | 16.3 ms | 1.02 to 1.04 ms |
| 50 copies, one message | 16.3 to 16.4 ms | 1.07 to 1.15 ms |
| 50 copies, a message each | 16.3 ms | 1.07 to 1.15 ms |
| 200 copies, one message | 16.4 to 16.5 ms | 1.19 to 1.24 ms |
| 200 copies, a message each | 16.4 to 16.7 ms | 1.22 to 1.24 ms |

The commands are `look main --env BENCH=scroll --step 'wait 26'` and `look live --env BENCH=live
--step 'wait 13'`, with `--env BENCH_COPIES=200` and `--env BENCH_SPLIT=1` for the long ones, and
`--env WLR_RENDERER=gles2 --env WLR_RENDER_DRM_DEVICE=/dev/dri/renderD129 --env
LIBGL_ALWAYS_SOFTWARE=0 --env WGPU_BACKEND=vulkan` for the GPU. The log holds the numbers.

### Frame work

From Iced's own profiler, in a build with the `measure` feature (target `iced-measure`, same options).
It prints the adapter's name: `llvmpipe (LLVM 23.1.5, 256 bits)` and `Intel(R) Arc(tm) Graphics (MTL)`.

| Frames | Median | 95th percentile | Presented |
| --- | --- | --- | --- |
| List, llvmpipe | 3.13 to 3.23 ms | 3.87 to 4.00 ms | 62 a second |
| `live`, llvmpipe | 3.12 to 3.31 ms | 3.97 to 4.95 ms | 62 a second |
| List, Intel | 0.85 to 0.87 ms | 1.02 to 1.06 ms | 61 a second |
| `live`, Intel | 0.77 to 0.78 ms | 1.15 to 1.18 ms | 61 a second |
| 5 copies, Intel, either way | 0.75 to 0.77 ms | 0.96 to 1.07 ms | 61 a second |
| 50 copies, Intel, either way | 0.81 to 0.82 ms | 1.01 to 1.11 ms | 61 a second |
| 200 copies, Intel, either way | 0.89 to 0.92 ms | 1.08 to 1.16 ms | 61 a second |
| 200 copies, llvmpipe, either way | 3.11 to 3.20 ms | 3.77 to 3.96 ms | 62 a second |

- The time covers building the view, layout, events, drawing, and all of Iced's presenting: preparing,
  encoding, submitting, and any wait for the screen's next buffer.
- It leaves out what `update` does, which is parsing Markdown, and llvmpipe's drawing on its own
  threads. Processor time has both.
- The headless display refreshes about 60 times a second, which caps the last column.

A long conversation costs time once, when its width or theme changes and every block is laid out
again in one frame. `cargo test --release -- --ignored --nocapture`, one run:

| Copies | New width | New theme |
| --- | --- | --- |
| 5 | 0.2 ms | 30 ms, part of it fonts loading |
| 50 | 2.2 ms | 51 ms |
| 200 | 9.1 ms | 129 ms, which a person would notice |

Memory grows too: with 200 copies, 177 MB on the GPU.

## Lines of code

Without blanks, comments, and tests. "Missing" means Iced has no such part; "partly missing", that
ours wraps or replaces one.

| Names Iced | Lines | Why it exists |
| --- | --- | --- |
| `ui/transcript.rs` | 712 | **Missing.** One selection across blocks, scrolling past the edge, copying, and skipping settled blocks |
| `ui/app.rs` | 506 | The screen: its state, messages, and views |
| `ui/prose.rs` | 412 | **Partly missing.** A text whose selection outlives its changes, and whose links take focus |
| `ui/rows.rs` | 362 | **Missing.** The tree and the list |
| `ui/scope.rs` | 285 | **Missing.** Tab, the dialog that keeps focus and returns it |
| `ui/focus.rs` | 263 | **Missing.** Moving focus and scrolling to it, the outline |
| `ui/theme.rs` | 156 | Colors and styles |
| `ui/markdown.rs` | 154 | How Markdown is drawn, around Iced's parser |
| `ui/control.rs` | 150 | **Missing.** Focus, Enter, and Space around any widget |
| `ui/bench.rs` | 146 | Measuring |
| `ui/regions.rs` | 140 | **Partly missing.** Regions that keep their state while hidden. Iced's `responsive` would drop it |
| `ui/field.rs` | 119 | **Partly missing.** The still caret, and Enter while composing |
| `main.rs` | 39 | Starting |
| Total | 3,444 | |

| Doesn't name Iced | Lines |
| --- | --- |
| `model/` | 212, the tree's and list's state and the fixture |
| `lib.rs`, `ui/mod.rs` | 14 |

This is two and a half times what the other samples needed. About 2,400 of these lines fill gaps:
nine `Widget` and nine `Operation` implementations. Much of each widget only passes calls on to the one
inside it.

## Behavior

| Part | Result | Evidence |
| --- | --- | --- |
| Layout at 1280 and 390, nothing past the edge | Works | `look SCREEN` for all nine screens; `look main --name widths --width 719,720,800,900,1030 --theme light` |
| Tree: lazy, loading row, every key, one Tab stop | Works, with our widget | `tree`, `tree-loading`, test `the_selection_passes_from_the_loading_row_to_the_first_child` |
| List: 10,000 rows, every key, selected row in view | Works, with our widget | `list`, `list-end` |
| Answer: Markdown while it streams | Works, with Iced's parser, layout, and table, and our text | `streaming`, `live` |
| Answer: follows the end unless scrolled up | Works | `live`; `look live --name stream-scrolled --env HOLD=3000` with its step file |
| Answer: one drag over the table and code, then copy | Works, with our text and selection | `copy`: the log holds the text, pasted into the field and sent. Test `the_whole_answer_is_copied_as_plain_text` |
| Answer: drags to a block's very start, upward from a table cell, from blank space, and past the top edge | Works | `edges-a` to `edges-d`, each pasted and sent; test `any_drag_copies_the_texts_it_highlights_in_either_direction`, 300 random drags both ways |
| Answer: a selection survives streaming, and doesn't grow | Works | `look live --name stream-select --env HOLD=4500` with its step file; test `a_selection_made_while_streaming_stays_as_it_was` |
| Field: lines, Enter, Shift+Enter | Works, on Iced's editor | `send`, test `enter_sends_and_keeps_focus_and_shift_enter_breaks_the_line` |
| Field: neither key acts while composing | Works in Chinese, Japanese, and Korean, after a fix | `ime-pinyin`, `ime-mozc`, `ime-hangul`, with `--ime` `pinyin`, `mozc`, `hangul`; test `enter_does_nothing_while_composing_or_in_the_press_that_accepts` |
| Field: the caret holds still | Works, with our wrapper | Every capture with a focused field |
| Dialog: first focus, Tab stays, Escape, focus returns | Works, with our root widget | `dialog`, whose log has each outcome; tests `the_dialog_keeps_focus_and_gives_it_back`, `each_button_in_the_dialog_does_its_own_work_on_enter_and_space` |
| Controls: Tab, visible focus, Enter, Space; one press acts once | Works, with our wrapper | `tab`, `dialog`, `send`; test `a_held_key_acts_once` |
| Theme by button and by `LOOK_THEME` | Works | `theme`, and every screen in both |
| Link writes its target | Works by click and Enter | `tab` and `theme`: `item:carrier` in the log; test `the_link_takes_tab_and_enter` |

Colors are checked in a test, `what_shows_a_state_stands_out_and_text_stays_readable`: focus,
selection, and the selected row's bar have at least 3:1 against what is behind them.

`HOLD` stops the stream with that many bytes to come, and letting go of a key or button starts it again.
`look` can't double-click fast enough, so a test alone covers words and whole blocks.

### What failed at first

- **At 720 only one region showed**, because the breakpoint measured the page without its padding.
- **Every document's name was cut to `document…`** from 720 to 900. The size column now gives way.
- **Shift+Enter that accepted Hangul also broke the line.** The input method passes the same press on
  after its text. An Enter within 40 ms of accepted text is now dropped, which rests on timing.
- **A selected link was unreadable.** Links now have a color that works on both backgrounds.

### What is less than it should be

- A long list's scroll bar shrinks to a 2-pixel handle that can hardly be seen or caught. Iced fixes
  the least length in its source, and our list keeps it.
- Code has no syntax highlighting. Iced offers it as a feature, which wasn't tried.
- The width of a tree's rows cuts long names, and nothing shows the rest. Iced has a tooltip, unused.
- The focus outline also shows after a click.
- Links take focus, but have no identity: after a link opens a dialog, focus would return to its place
  in the Tab order.
- A Markdown image would show as Iced draws it, outside our selection.
- Reference links defined after their use would not update a block that is already settled.
- A drag over a long conversation makes the widgets of every block between its ends.

## What Iced lacked

- **Focus.** Only its text fields take it. `control.rs`, `focus.rs`, and `scope.rs` add it for
  everything else, with the trap and the return for dialogs.
- **A tree, and a list that builds only visible rows.** Both are one widget here, `rows.rs`.
- **Selection that lasts.** Iced's head selects text across widgets, but by the shape of the drag, and a
  text that changes drops it. A drag over the tree selects the answer. List numbers aren't text. `prose.rs`
  and `transcript.rs` replace it.
- **A view that skips what is settled.** Iced makes, compares, and lays out the whole page at every
  change. `transcript.rs` keeps the state of settled blocks, and makes widgets only for those that show.
- **A caret that can stop blinking**, and a way to know that a field is composing: `field.rs`.

What it gave is also worth naming. The incremental Markdown parser and its replaceable view saved us
one. The table, the editor with undo, scrolling that stays at the end, and the composing text's display
worked as they are. The simulator runs real events through the real widgets, so almost every fault
above could be tested without a display.

## Accessibility

`look main --tree` finds no tree. Nothing in Iced's source names AccessKit or any other.

**In Iced**, the work has a known size, because System76's fork did it. In its source, as libcosmic
pins it: an `accessibility` crate of 385 lines, an adapter in the window layer, a new method on `Widget`
that returns nodes, a new event for what a screen reader asks for, and that method in 12 widgets.
It needs stable widget ids, which Iced's head doesn't give to most widgets. Its one-line text field
has no such method there, so it stays unnamed even in that fork. We can't copy it: it is MPL-2.0, and on an older
Iced.

**Our own wrappers could do much of it without a fork.** None of this is built:

- All that takes focus or selects is ours already, and knows its role, name, bounds, and state. An
  `Operation` can collect them after each frame, as focus and selection do now, through
  `Operation::custom`. A request from a screen reader becomes a message or another operation.
- AccessKit's adapters work without Iced. On Linux it needs no window. On Windows and macOS it takes the
  native handle, which `window::run` gives out. Windows wants it before the window first shows, and macOS
  needs one `unsafe` call, which our lints deny outside a crate made for it.
- Iced's text fields are the hard part. They keep their caret and selection to themselves, so a screen
  reader would get their value and not what is being edited. That takes a change in Iced, or a field of
  our own.

A fair guess is 400 to 700 lines for names, roles, focus, and actions, and more than that again for text
editing. Rows out of view and blocks without widgets would be missing, as in the other samples.

## Android and iOS

From the source, not from a build. Iced doesn't claim either: its readme names Windows, macOS, Linux, and
the web. Its `winit` is a fork of 0.30.13 that keeps the Android and iOS backends, and wgpu runs on both,
but nothing in Iced starts an Android activity, follows the app into the background, where the
drawing surface is lost, or accounts for the on-screen keyboard. Touch reaches buttons and scrolling.

## Upgrades

Read from the sources of 0.12.1, 0.13.1, 0.14.0, and this head for the probe.

- `Widget` changed a little in 0.13, then in 0.14, and heavily at this head: `layout` returns nothing,
  `children` is gone, and `overlay` returns a list. `Operation` changed at every step.
- So each release, about one a year, means rewriting the method headers of nine widgets and nine
  operations here, in eight files. The compiler points at each one.
- What the compiler won't catch is more serious. `transcript.rs` relies on Iced keeping sizes and
  positions in the state tree, and on drawing a widget that was never compared with that tree. That is true at
  this head, was not in 0.14, and is promised nowhere. The tests would show it.
- `prose.rs` reaches through to `cosmic-text` for hit testing and highlights, so it also follows that
  fork.
- Nothing here works on a release: selectable Markdown isn't in 0.14. Until 0.15, the app would pin a
  commit.

## License check

[deny.toml](deny.toml) differs from the main one in `allow-git` alone: Iced, its `winit` and
`cryoglyph` forks, and its lead maintainer's `cosmic-text` fork. `cargo deny --locked --all-features
check` passes.

## Tests

`cargo test --locked` runs 14 tests without a display, 13 of them in [tests/screen.rs](tests/screen.rs) through
Iced's simulator and one on the colors. The simulator can't let go of a view to change the app, so the tests
replay every message into a new app for each step, and leak it.

## Opinion

Iced can carry the full app, at the highest price in our own code and the lowest at run time.

- **For.** It took the least processor time per frame of the three on both adapters, and stays flat as
  a conversation grows. GPUI's sample also highlights code. The architecture, with one state and
  messages, fits a client whose state is a stream of events, and tests well. What we write lies behind a
  public interface, with no fork, and is shared by everything after it: dialogs, menus, pickers,
  and the sessions list reuse the focus, scope, and rows built here.
- **Against.** We would own a small widget toolkit. `context/parity.md` still needs menus, popovers with
  focus, tabs, selects with keys, drag and drop, and a waterfall. Each gets its look from Iced and its
  keyboard from us. PDF, audio, and video have nothing in Iced. The app would track an unreleased
  commit of a framework whose maintainer says it is experimental, and the accessibility tree would be ours alone.

I would choose it if speed and control matter most and accessibility can wait, and not if the smallest
codebase does.
