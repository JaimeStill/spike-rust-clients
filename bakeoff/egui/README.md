# The egui sample

The [bake-off's](../README.md) sample in egui and eframe 0.38.1, without `default_fonts`. It is
throwaway, and records what egui gave, what it lacked, and what that cost.

Captures are in `.agent/shots/egui/NAME/` after the command beside them. `look` below stands for
`mise run look -- egui`, and the step files are in [steps](steps/), so that
`look main --name keys --steps bakeoff/egui/steps/keys.txt` is a whole command.

## Measurements

Taken on 2026-12-19, on a laptop with 22 hardware threads, while the other sample was being
tested. Frame times are the range of three runs. Times and memory were taken before the fixes under
"What failed at first", and not again; the binary's size is after them.

| What | Result | Command |
| --- | --- | --- |
| Release binary | 19,443,352 bytes, 1,063 KB of it fonts | `stat -c %s target/release/bakeoff-egui` |
| Clean release build | 74 s (530 s of processor time), downloads not counted | `time CARGO_TARGET_DIR=EMPTY cargo build --locked --release -j 8` |
| Packages on Linux | 256, this one included | `cargo tree --locked -e normal,build --target x86_64-unknown-linux-gnu --prefix none`, marks removed, `sort -u` |
| Memory at rest, software | 197 MB resident, 64 MB of it anonymous | `look main --env SAMPLE_MEASURE=scroll --step 'wait 18' --width 1280 --theme light --timeout 60` |
| Memory after the whole list, software | 197 MB | the same run |
| Memory at rest and after, GPU | 72 MB, 18 MB of it anonymous | the same, with the GPU options below |

Much of the software figure is the software renderer itself, llvmpipe, in the same process. Memory
is `Rss` from `/proc/self/smaps_rollup`.

### Processor time per frame

An independent check measured these from outside: the process's whole processor time, from
`/proc/PID/stat`, divided by the frames it drew. **Compare these with GPUI, not eframe's own times
below**, which leave out the renderer.

| | llvmpipe | Intel Arc Graphics (MTL), Vulkan |
| --- | --- | --- |
| List, end to end | 31 ms | 1.3 ms |
| `live` | 31 ms | 1.2 to 1.5 ms |

The time grows with the answer, because every block is laid out in every frame. The same check found
these ranges on Intel:

| Copies of the answer | Processor time per frame |
| --- | --- |
| 5 | 1.1 to 1.9 ms |
| 50 | 2.5 to 4.3 ms |
| 200 | 8.5 to 16 ms, a whole frame at 60 a second |

### eframe's own frame times

| Frames | Median | 95th percentile | Presented |
| --- | --- | --- | --- |
| List, end to end in 10 s, llvmpipe (GL) | 0.91 ms | 1.35 to 1.38 ms | 62 a second |
| `live`, llvmpipe (GL) | 0.80 to 0.81 ms | 1.15 to 1.22 ms | 63 a second |
| List, Intel Arc Graphics (MTL), Vulkan | 0.87 to 0.88 ms | 1.22 to 1.27 ms | 61 a second |
| `live`, Intel Arc Graphics (MTL), Vulkan | 0.72 to 0.79 ms | 1.06 to 1.20 ms | 62 a second |

- The options for the GPU are `--env WLR_RENDERER=gles2 --env WGPU_BACKEND=vulkan --env
  LIBGL_ALWAYS_SOFTWARE=0`. For `live`, use the `live` screen and `SAMPLE_MEASURE=live`.
- The time is eframe's `cpu_usage`: building the interface, tessellating it, and encoding the
  drawing commands. It leaves out the submit call, the wait for the display, and the work of the
  renderer after it. So llvmpipe's drawing isn't in it, and the two adapters look alike.
- The headless display refreshes about 60 times a second, which caps the last column. It shows that
  no frame was missed, not how fast egui could go.
- The longest frame was 11 ms, in `live`.

## Lines of code

Without blanks and comments. Tests (`tests/`) and the comparison (`examples/`) are left out.

| Names egui | Lines | Why it exists |
| --- | --- | --- |
| `ui/answer.rs` | 302 | **Missing.** egui_commonmark can't do the selection row. Includes the workaround for copying |
| `ui/mod.rs` | 250 | The screen, its regions and their widths, the Tab order, the focus outline |
| `ui/tree.rs` | 232 | **Partly missing.** Around egui_ltreeview: Home, End, focus outline, roles, repair of a lost selection |
| `ui/list.rs` | 165 | **Partly missing.** Around egui_extras' table: selection, keys, roles |
| `ui/bench.rs` | 99 | Measuring |
| `ui/theme.rs` | 86 | Colors |
| `ui/dialog.rs` | 91 | **Partly missing.** Around `Modal`: first focus and its return, Enter |
| `ui/composer.rs` | 57 | The message field |
| `ui/enter.rs` | 30 | **Missing.** Enter as a command, but not while composing |
| `main.rs`, `lib.rs`, `ui/fonts.rs` | 80 | Starting, and the fonts |
| Total | 1,392 | |

| Doesn't name egui | Lines |
| --- | --- |
| `model/markdown.rs` | 169, needed only because the Markdown crate was replaced |
| `model/` otherwise | 298 |
| Total | 467 |

## Behavior

| Part | Result | Evidence |
| --- | --- | --- |
| Layout at 1280 and 390, nothing past the edge | Works, after a fix | `look SCREEN` for all nine screens, `narrow`, `widths`, test `the_regions_share_the_width_above_the_breakpoint` |
| Tree: lazy, loading row, every key, one Tab stop | Works, with our Home and End, after a fix | `keys`, `tree-loading`, test `a_selected_loading_row_passes_its_selection_on` |
| List: 10,000 rows, every key, selected row in view | Works, with our keys | `keys`, `list-end`, test `down_and_end_move_the_selected_document` |
| Answer: Markdown while it streams | Works, with our renderer | `streaming`, `live` |
| Answer: follows the end unless scrolled up | Works | `scrolled-up`, test `the_view_follows_the_end_unless_scrolled_up` |
| Answer: one drag over the table and code, then copy | Works, with our renderer, after a workaround | `copy`, `drag-edge`, `drag-start`: the log holds the text, pasted into the field and sent. Tests `a_selection_that_ends_where_a_label_starts_leaves_it_out` and `a_drag_past_the_answer_selects_nothing_outside_it` |
| Answer: a selection survives streaming | Works, with our renderer | `select-streaming`, test `a_selection_made_while_the_answer_streams_survives` |
| Field: lines, Enter, Shift+Enter | Works | `field` |
| Field: neither key acts while composing | Works, with our check for Enter | `ime-zh`, `ime-ja`, `ime-shift-pinyin`, `ime-shift-mozc`, test `enter_while_composing_does_not_send` |
| Dialog: first focus, Tab stays, Escape, focus returns | Works, first and last ours; Enter after a fix | `dialog-keys`, `dialog-click`, test `enter_in_the_dialog_creates_only_with_a_name` |
| Controls: Tab, visible focus, Enter, Space | Works, after a fix | `dialog-keys`, `header-tab`, tests `send_keeps_the_focus_it_had` and `tab_reaches_the_link_before_the_message` |
| Theme by button and by `LOOK_THEME` | Works | `dialog-keys` |
| Link writes its target | Works by click, Enter, and Space | `link`, `link-keys`: `item:carrier` in the log |

### What failed at first

This table said "Works" in every row before an independent check found these faults. Each is fixed.
A test that failed before the fix covers each, except the scroll bar and the tooltip, which were checked
in the captures `fix-scrollbar` and `fix-hover`.

- **Widths from 720 to about 1030.** The side panels had fixed widths, which crushed the answer and
  cut off Send. They now grow from 148 and 320 to 280 and 400. egui has no proportional panels.
- **Send lost focus after the first message.** egui numbers widgets in the order they are drawn, so
  the new "Sent:" line gave the button another identity. Nothing warns of this.
- **Enter in the dialog's field** dropped focus and did nothing, which is what egui's text field does by
  itself. It now creates, as the button does. With a blank name, both leave the field focused.
- **A selected loading row** took the selection with it when the children arrived, until the next
  input. The first child now takes it over.
- **The code block's scroll bar** covered its last line. It now has room of its own, always.
- **The long name's tooltip** ran past a window of 390: egui's tooltips are 500 wide, however narrow the
  window.
- **The answer's link** came after the message field in the Tab order. egui's Tab follows the order
  of drawing, and a bottom panel must be drawn before what sits above it. So the answer is drawn first,
  in a space measured in the frame before.
- **Enter on "New context" created a kept draft at once**, without showing the dialog. The fix for Enter,
  above, caused it: the dialog is drawn in the frame of the key press that opens it, and asked whether its
  field had the focus just after giving it. It now asks before. Tests
  `the_key_that_opens_the_dialog_does_not_create_its_draft` and `one_press_acts_on_one_control`, which
  presses Enter and Space on each kind of control.
- **Holding Enter** did the same over several frames, as egui's buttons answer a held key's repeats. The
  sample now drops repeats of plain Enter and Space. Test `a_held_key_acts_once`.
- **Copying took in a label that wasn't highlighted** when the selection ended at that label's very
  start. This is egui's own fault, below.

What is less than it should be:

- Copied text loses the indent of nested lists, and a table's cells are joined by single spaces, so
  its columns can't be told apart. egui joins selected labels by their places on the screen.
- The focus outline of a text field takes the text's color, not the accent: egui draws it from
  `selection.stroke`.
- Wide code scrolls sideways, but its scroll bar shows only under the pointer.
- Every block of the answer is laid out every frame, because egui drops a selection whose ends it
  doesn't see. See "A long answer" below.
- Right on a context without children moves to the next row, where a tree should do nothing. That is
  egui_ltreeview's doing, and is left as it is.
- At 720, every name on the tree's second and third levels is cut to the same few letters, so they can't
  be told apart. From 1000 they show in full. The hint beside Send takes two lines.
- A drag that starts in the blank space below the answer selects nothing.

The commands that aren't a screen's name alone, or a step file's, all at `--width 1280 --theme light`:

```sh
look main --name copy --height 1000 --step 'drag 694 71 1225 716' --step 'key ctrl+c' --step 'click 900 910' --step 'key ctrl+v' --step 'key Return'
look main --name drag-edge --step 'drag 694 71 1270 718' --step 'key ctrl+c' --step 'click 900 640' --step 'key ctrl+v Return'
look live --name select-streaming --env SAMPLE_HOLD=800 --step 'drag 694 150 1000 260' --step 'key ctrl+c' --step 'scroll 900 300 up 400' --step 'shot top' --step 'click 900 640' --step 'key ctrl+v Return'
look live --name scrolled-up --env SAMPLE_HOLD=1500 --step 'scroll 900 300 up 3' --step 'shot held' --step 'key F9'
look main --name link --step 'scroll 900 300 down 30' --step 'click 1080 604'
look main --name drag-start --step 'drag 760 72 692 196' --step 'key ctrl+c' --step 'click 900 640' --step 'key ctrl+v Return'
look main --name link-keys --step 'key Tab Tab Tab Tab Tab' --step 'key Return' --step 'key space'
look main --name header-tab --step 'key Tab' --step 'shot first' --step 'key Tab'
look main --name ime-zh --ime pinyin --steps bakeoff/egui/steps/ime-zh.txt
look main --name ime-ja --ime mozc --steps bakeoff/egui/steps/ime-ja.txt
look main --name ime-shift-mozc --ime mozc --step 'click 900 640' --step 'text toukyou' --step 'key shift+Return' --step 'text x' --step 'key Return' --step 'key Return'
```

`widths` is `look main --name widths --width 720,800,900,1030 --theme light`.

`SAMPLE_HOLD` stops the stream at a character, and letting go of a key or button starts it again.
So the selection is made while the answer is incomplete, and the rest arrives after it.

## What the crates lacked

`mise run look -- egui-as-shipped main --name copy --height 1000 --tree` shows egui_commonmark and
egui_ltreeview untouched. The same drag, pasted, has no code block and no list numbers.

- **egui_commonmark 0.27.** A code block is a text field, so a selection passes over it. List numbers
  and bullets are painted, not text. Bold is only a color. It uses egui's own label, which stops
  taking part in a selection once scrolled out of view, and egui then drops the selection. With that
  same check put into our renderer, the streaming test fails.
- **egui_ltreeview 0.11.** No Home or End, no accessibility roles, no focus outline. Its arrows stop
  working when the selected row disappears.
- **egui_extras' table.** Builds only the visible rows, and has no selection, keys, or roles.
- **egui's `Modal`.** Keeps focus inside, but neither sets it at first nor returns it.
- **egui_virtual_list 0.14.** Not needed: the rows have one height.

### Copying at a label's edge

In egui 0.38.1, a label where the selection ends without taking a character is copied whole:
`selected_text` takes an empty range for everything. It is reported as
[#9184](https://github.com/emilk/egui/issues/9184), and egui's head (74e4dac, 2026-12-17) still has it. One fix was
closed without merging ([#9276](https://github.com/emilk/egui/pull/9276)), and another is open ([#9303](https://github.com/emilk/egui/pull/9303)).

The sample avoids it without a fork: in the frame of a copy, it hands egui the labels that showed no
highlight without their text. Two things follow. Copying after a mere click on a label now copies nothing,
where egui copies the label. And the text egui reports when a selection settles still has the fault.

An independent check made 1,500 random drags and compared each copy with what was highlighted: none
differed, against 262 without the workaround. A shorter form with a fixed seed is the test
`a_copy_holds_what_is_highlighted`.

### A long answer

Could the answer skip the blocks that are off screen, and keep the selection? Yes. A prototype of
about 40 lines, not part of the sample, remembers each block's height and leaves space in its place. It
still draws the blocks at the selection's ends, and their neighbors, and draws everything in the frame
of a copy. The streaming selection test passed with it. Processor time per frame on Intel, one
run each, with both variants in one binary:

| Copies | At rest | With skipping | Arriving | With skipping |
| --- | --- | --- | --- | --- |
| 5 | 1.07 ms | 0.90 ms | 1.22 ms | 1.11 ms |
| 50 | 2.49 ms | 0.99 ms | 2.87 ms | 1.55 ms |
| 200 | 7.87 ms | 1.34 ms | 8.64 ms | 2.79 ms |

It was left out because it isn't free:

- Skipped blocks leave the accessibility tree, and Tab can't reach their links. One of the tests
  failed for this reason. A real one would have to keep the links and headings.
- A change of width, font, or scale lays everything out again in one frame.
- The sample parses the whole Markdown again at each arrival, which is probably most of what is left
  while arriving. That would need to parse only the last block.

egui's own labels drop a selection that is scrolled away, reported as
[#9191](https://github.com/emilk/egui/issues/9191), with an open fix ([#9284](https://github.com/emilk/egui/pull/9284)).

## Accessibility tree

From `look SCREEN --tree`:

| Part | Shown |
| --- | --- |
| Buttons, link, text fields | Role and name |
| Tree | `tree` and `tree item`, with selection. Whether a row is open is set, but doesn't reach Linux's tree |
| List | `list box` and `list item`, with selection; only the rows on screen |
| Answer | Headings as `heading`; the table and lists as plain labels |
| Dialog | `dialog "New context"`, inside a second one without a name |
| Error | `notification`, with the message |

The window itself has no name. Rows sit beside their tree or list, not inside it. The roles of the tree, list, headings, regions,
and error are ours. No screen reader was tried.

## Fonts

Inter and JetBrains Mono are bundled, both under OFL-1.1 with the license beside them. Characters
they lack, Chinese and Japanese among them, come from the system through eframe's `system_fonts`.

- Without bundled fonts (`look live --name fonts-system --env SAMPLE_SYSTEM_FONTS=1`), text is legible
  in the system's own faces, but headings and bold text lose their weight: the sample asks for weight
  by a variable font's axis, which those faces lack.
- The system's Japanese font is used for Chinese too. `fonts-ja` and `fonts-zh-CN` (`--env
  SAMPLE_LOCALE=ja` or `zh-CN`, with `steps/locale.txt`) draw the same shapes. Asked directly, egui's provider
  returned Noto Sans CJK JP for no locale, `ja`, `zh-CN`, `zh-Hans`, `zh-TW`, and `ko`, and a serif
  face for monospace. This is one machine's fonts; the cause wasn't traced.
- macOS and Windows use the same code, but nobody has looked at it there.

## Android and iOS

From the source, not from a build:

- eframe's readme names Android among its systems, and not iOS. Features exist for both kinds of
  Android activity, and there is a `hello_android` example, whose steps need a patched `cargo-apk`.
- egui's CI only type-checks `aarch64-linux-android` and `aarch64-apple-ios`.
- The changelog shows iOS fixes as recent as 0.38, such as the surface's size, but no example.

## License check and packages

`deny.toml` is an unchanged copy of the main one, and `cargo deny --locked --all-features check`
passes. Linux should need no system packages to build: Wayland and fontconfig load at run time, by
their crates' `dlopen` features, and the binary links only libc, libm, and libgcc_s (`ldd`). CI hasn't confirmed it.

## Tests

`cargo test --locked` runs 15 tests, in `tests/interface.rs` and `tests/copying.rs`, through egui_kittest, without a display.
The harness fails on characters no font has, so these allow them: CI machines differ in fonts.
