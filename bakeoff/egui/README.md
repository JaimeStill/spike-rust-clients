# The egui sample

The [bake-off's](../README.md) sample in egui and eframe 0.38.1, without `default_fonts`. It is
throwaway, and records what egui gave, what it lacked, and what that cost.

Captures are in `.agent/shots/egui/NAME/` after the command beside them. `look` below stands for
`mise run look -- egui`, and the step files are in [steps](steps/), so that
`look main --name keys --steps bakeoff/egui/steps/keys.txt` is a whole command.

## Measurements

Taken on 2026-12-19, on a laptop with 22 hardware threads, while the other sample was being
tested. Frame times are the range of three runs.

| What | Result | Command |
| --- | --- | --- |
| Release binary | 19,434,776 bytes, 1,063 KB of it fonts | `stat -c %s target/release/bakeoff-egui` |
| Clean release build | 74 s (530 s of processor time), downloads not counted | `time CARGO_TARGET_DIR=EMPTY cargo build --locked --release -j 8` |
| Packages on Linux | 256, this one included | `cargo tree --locked -e normal,build --target x86_64-unknown-linux-gnu --prefix none`, marks removed, `sort -u` |
| Memory at rest, software | 197 MB resident, 64 MB of it anonymous | `look main --env SAMPLE_MEASURE=scroll --step 'wait 18' --width 1280 --theme light --timeout 60` |
| Memory after the whole list, software | 197 MB | the same run |
| Memory at rest and after, GPU | 72 MB, 18 MB of it anonymous | the same, with the GPU options below |

Much of the software figure is the software renderer itself, llvmpipe, in the same process. Memory
is `Rss` from `/proc/self/smaps_rollup`.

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
| `ui/answer.rs` | 278 | **Missing.** egui_commonmark can't do the selection row |
| `ui/tree.rs` | 215 | **Partly missing.** Around egui_ltreeview: Home, End, focus outline, roles, repair of a lost selection |
| `ui/mod.rs` | 211 | The screen, its regions, the focus outline |
| `ui/list.rs` | 165 | **Partly missing.** Around egui_extras' table: selection, keys, roles |
| `ui/bench.rs` | 99 | Measuring |
| `ui/theme.rs` | 85 | Colors |
| `ui/composer.rs` | 77 | **Partly missing.** Enter sends, but not while composing |
| `ui/dialog.rs` | 67 | **Partly missing.** Around `Modal`: first focus and its return |
| `main.rs`, `lib.rs`, `ui/fonts.rs` | 80 | Starting, and the fonts |
| Total | 1,277 | |

| Doesn't name egui | Lines |
| --- | --- |
| `model/markdown.rs` | 169, needed only because the Markdown crate was replaced |
| `model/` otherwise | 298 |
| Total | 467 |

## Behavior

| Part | Result | Evidence |
| --- | --- | --- |
| Layout at 1280 and 390, nothing past the edge | Works | `look SCREEN` for all nine screens; `narrow` for changing region |
| Tree: lazy, loading row, every key, one Tab stop | Works, with our Home and End | `keys`, `tree-loading` |
| List: 10,000 rows, every key, selected row in view | Works, with our keys | `keys`, `list-end`, test `down_and_end_move_the_selected_document` |
| Answer: Markdown while it streams | Works, with our renderer | `streaming`, `live` |
| Answer: follows the end unless scrolled up | Works | `scrolled-up`, test `the_view_follows_the_end_unless_scrolled_up` |
| Answer: one drag over the table and code, then copy | Works, with our renderer | `copy`, `drag-edge`: the log holds the text, pasted into the field and sent |
| Answer: a selection survives streaming | Works, with our renderer | `select-streaming`, test `a_selection_made_while_the_answer_streams_survives` |
| Field: lines, Enter, Shift+Enter | Works | `field` |
| Field: neither key acts while composing | Works, with our check for Enter | `ime-zh`, `ime-ja`, `ime-shift-pinyin`, `ime-shift-mozc`, test `enter_while_composing_does_not_send` |
| Dialog: first focus, Tab stays, Escape, focus returns | Works, first and last ours | `dialog-keys`, `dialog-click` |
| Controls: Tab, visible focus, Enter, Space | Works | `dialog-keys`, `header-tab` |
| Theme by button and by `LOOK_THEME` | Works | `dialog-keys` |
| Link writes its target | Works by click, Enter, and Space | `link`, `link-keys`: `item:carrier` in the log |

What is less than it should be:

- Copied text loses the indent of nested lists, and a table's cells are joined by single spaces, so
  its columns can't be told apart. egui joins selected labels by their places on the screen.
- The focus outline of a text field takes the text's color, not the accent: egui draws it from
  `selection.stroke`.
- Wide code scrolls sideways, but its scroll bar shows only under the pointer.
- Every block of the answer is laid out every frame, because egui drops a selection whose ends it
  doesn't see. A conversation much longer than `live` would need its own answer to this.

The commands that aren't a screen's name alone, or a step file's, all at `--width 1280 --theme light`:

```sh
look main --name copy --height 1000 --step 'drag 694 71 1225 716' --step 'key ctrl+c' --step 'click 900 910' --step 'key ctrl+v' --step 'key Return'
look main --name drag-edge --step 'drag 694 71 1270 718' --step 'key ctrl+c' --step 'click 900 640' --step 'key ctrl+v Return'
look live --name select-streaming --env SAMPLE_HOLD=800 --step 'drag 694 150 1000 260' --step 'key ctrl+c' --step 'scroll 900 300 up 400' --step 'shot top' --step 'click 900 640' --step 'key ctrl+v Return'
look live --name scrolled-up --env SAMPLE_HOLD=1500 --step 'scroll 900 300 up 3' --step 'shot held' --step 'key F9'
look main --name link --step 'scroll 900 300 down 30' --step 'click 1080 604'
look main --name link-keys --step 'key Tab Tab Tab Tab Tab Tab Tab' --step 'key Return' --step 'key space'
look main --name header-tab --step 'key Tab' --step 'shot first' --step 'key Tab'
look main --name ime-zh --ime pinyin --steps bakeoff/egui/steps/ime-zh.txt
look main --name ime-ja --ime mozc --steps bakeoff/egui/steps/ime-ja.txt
look main --name ime-shift-mozc --ime mozc --step 'click 900 640' --step 'text toukyou' --step 'key shift+Return' --step 'text x' --step 'key Return' --step 'key Return'
```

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

Rows sit beside their tree or list, not inside it. The roles of the tree, list, headings, regions,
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
their crates' `dlopen` features, and the binary links only the C library. CI hasn't confirmed it.

## Tests

`cargo test --locked --test interface` runs four tests through egui_kittest, without a display.
The harness fails on characters no font has, so these allow them: CI machines differ in fonts.
