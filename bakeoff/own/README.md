# The sample of our own SDK

Three parts of the [bake-off's](../README.md) screen, the answer, the message field, and the dialog, on
layers of our own over community crates. It leaves out the tree and the list. It tests the question in
[client-sdk.md](../../context/client-sdk.md), and its code is throwaway.

Captures are in `.state/shots/own/NAME/` or `.state/shots/own-built/NAME/`. `look` below stands for
`mise run look -- own`, and `own-built` is the same program without the build (see `measure.py`). The step files are in [steps](steps/).

## The layers

Each is a crate in [crates](crates/). The `app` is the composition root, the one place that names them all.

| Layer | Crates inside it | What it presents | Let through, and why |
| --- | --- | --- | --- |
| `shell` | winit, accesskit_winit, ui-events-winit, arboard | `run`, `Window`, `Event`, `Compose`, `Accepting` | Keys and pointers from `ui-events`, `cursor-icon`, AccessKit's tree update and requests, `raw-window-handle`. The tree speaks the same ones, so types of ours would be turned back at once |
| `draw` | wgpu, Vello through `imaging_vello` | `Canvas`, `render`, `DrawError` | `imaging`'s recorded scene. The tree records into it |
| `text` | parley, fontique | `Fonts`, `Paragraph`, `Editor`, `Line`, `Style`, `Ink` | `kurbo`'s rectangles, `peniko`'s color, `imaging`'s painter |
| `markdown` | pulldown-cmark, syntect | `Document`, `Block`, `Text`, `Place`, `Look`, `Token` | Nothing |
| `tree` | masonry_core | `Ui`, `Request` | **masonry_core's `Widget` trait, its contexts, ids, and events**, through the module `own_tree::widget` |
| `components` | none | `Button`, `Field`, `Label`, `Stack`, `Dialog`, `Transcript`, `Theme`, `Kit` | `own_tree::widget`'s types, for each component is a widget |

No trait of ours exists, since nothing has two implementations at once. No code was copied. `text`'s
painting and `tree`'s layers were written after reading masonry_core's and masonry's.

### Where the boundaries really fall

- **The tree isn't contained.** Every component implements masonry_core's `Widget`. Replacing that crate
  rewrites every component: about 2,600 of our lines. A trait of ours would repeat its 30 methods and nine
  contexts. So the choice of masonry_core is the one to be sure of. The others can be taken back.
- **Parley is contained**, against what client-sdk.md expected. Its types are in masonry_core's public
  interface, but nothing has to use them: the tree starts without fonts, and components share our `Fonts`.
  masonry_core still links parley.
- **`imaging` is a vocabulary, not a layer.** Drawing, text, the tree, and the components all name its
  painter or its scene. A backend can change, as below. `imaging` itself can't without all four.
- **Versions are chained.** masonry_core 0.5.0 takes `imaging` 0.0.2 alone, and that decides which backend
  versions fit. parley is at 0.14, and the newest that shares a version with the tree is 0.12.
- **One leak upward.** AccessKit's tools attach at any time, and the tree then asks every widget to
  describe itself without saying that it is the first time. The transcript sends only changes, so the app has to
  tell it, through `Transcript::describe_anew`.

## The two swaps

| Swap | Commit | Files it touched, beside `Cargo.lock` | The layer's tests | Kept |
| --- | --- | --- | --- | --- |
| Drawing: `imaging_vello`, on the GPU, for `imaging_vello_cpu` | `1c7c092` | `Cargo.toml`, `crates/draw/Cargo.toml`, `crates/draw/src/backend.rs` | Passed, but italics leaned the wrong way | The GPU one |
| Markdown: pulldown-cmark for comrak 1.4 | `057b775` | `Cargo.toml`, `crates/markdown/Cargo.toml`, `crates/markdown/src/parser.rs` | Passed unchanged | pulldown-cmark |

- **Drawing.** No test caught the italics, a look at a capture did. `imaging` doesn't say which way a glyph's
  transform counts, and its two backends differ. `a_skew_to_the_right_leans_a_letter_to_the_right` now
  fails on the processor backend. That backend takes more than twice the processor time on Intel and a
  third of it on software rendering, and less memory on both (below).
- **Markdown.** `cargo deny` refuses comrak: it needs `finl_unicode`, whose Unicode-DFS-2016 license isn't
  on our list. Over 20,000 random inputs our comrak adapter also panicked on 6, for cutting a
  letter in two in code that spans lines. That fault is ours. pulldown-cmark panicked on none, and both
  read 50 answers in about 2 ms.

## What the independent check found

It confirmed conditions 1 to 6 and the failure of 7, and measured egui's sample in turn with this one.
Nothing below is fixed, since this code stops here.

- **A second Enter on "Jump to latest" sends the draft.** The button goes when the view reaches the end,
  and `nearest` in the tree's `focus.rs` gives the keyboard to the next control, Send.
- **A click in the conversation stops the view following** while an answer streams: `press` in the
  transcript clears `follows`, and the answer has grown by the release.
- **Clicking Send leaves focus on Send.** List items have no list around them in the accessibility tree.
  Raw Markdown flashes while it streams. Escape while composing Hangul also closes the dialog.
- **The first launch is slow and large.** Compiling Vello's shaders delays the first picture to 0.88 s on
  Intel and 4.5 s in software, where egui takes about 0.3 s. `look` empties the shader cache, so the
  memory below is a first launch's. With the cache, it's 82 MB on Intel against egui's 64.
- **More types come through than the table lists:** `peniko`'s color in the components; AccessKit, kurbo,
  imaging, cursor-icon, and ui-events in the tree; `image` and raw-window-handle in drawing.

| Processor time a frame, Intel, median of three | This sample | egui | egui, skipping |
|---|---|---|---|
| 5 earlier answers, one message / a message each | 1.08 / 1.10 ms | 1.31 / 1.29 ms | 1.15 / 1.04 ms |
| 50 | 1.10 / 1.12 ms | 2.99 / 2.72 ms | 1.51 / 1.17 ms |
| 200 | 1.15 / 1.15 ms | 8.59 / 7.28 ms | 2.79 / 1.53 ms |

## Measurements

Commit and machine load are in the script's output. Intel is Intel Arc Graphics (MTL) through Vulkan, and
software is llvmpipe through GL. Other agents used the machine at the time.

| What | Result | Command |
| --- | --- | --- |
| Release binary | 19,666,088 bytes | `stat -c %s target/release/bakeoff-own` |
| Clean release build | 71 s (509 s of processor time), downloads not counted | `time CARGO_TARGET_DIR=EMPTY cargo build --locked --release -j 8` |
| Unique packages | 299, our 7 among them | `cargo tree --locked -e normal,build --target x86_64-unknown-linux-gnu --prefix none \| sed 's/ (\*)//' \| sort -u \| wc -l` |
| Memory at rest on `main`, software rendering | 580 MB | `mise run look -- own-built main --env SAMPLE_MEASURE=1` |

`python3 bakeoff/own/measure.py --runs 3`, median, and the range of three runs. It streams `live`.
Processor time is the whole process's, from `/proc/PID/stat`, over the frames it drew, without startup.
"Work" is from the start of a frame until its drawing commands are submitted.

| Adapter | Earlier copies | Shape | Processor time per frame, ms | Frames per second | Work, median, ms | Work, 95th percentile, ms | Memory at rest, MB |
| --- | --- | --- | --- | --- | --- | --- | --- |
| intel | 0 | one message | 1.23 (1.20 to 1.30) | 60.5 (60.5 to 60.7) | 0.95 (0.95 to 1.01) | 1.40 (1.24 to 1.53) | 240 (232 to 255) |
| intel | 5 | one message | 1.13 (1.10 to 1.20) | 60.7 (60.7 to 60.8) | 0.96 (0.95 to 1.02) | 1.40 (1.33 to 1.41) | 238 (232 to 248) |
| intel | 5 | messages of their own | 1.12 (1.05 to 1.13) | 60.7 (60.7 to 60.8) | 0.97 (0.94 to 0.98) | 1.28 (1.28 to 1.32) | 249 (230 to 249) |
| intel | 50 | one message | 1.05 (1.03 to 1.08) | 60.7 | 0.96 (0.95 to 0.97) | 1.20 (1.20 to 1.33) | 257 (255 to 259) |
| intel | 50 | messages of their own | 1.07 (1.02 to 1.10) | 60.9 (60.7 to 61.0) | 0.95 (0.89 to 0.97) | 1.40 (1.36 to 1.44) | 248 (228 to 255) |
| intel | 200 | one message | 1.22 (1.20 to 1.29) | 60.9 (60.9 to 61.0) | 1.06 (1.03 to 1.10) | 1.64 (1.56 to 1.79) | 282 (273 to 287) |
| intel | 200 | messages of their own | 1.20 (1.12 to 1.22) | 60.9 (60.8 to 60.9) | 1.05 (1.01 to 1.06) | 1.66 (1.58 to 1.83) | 280 (279 to 282) |
| software | 0 | one message | 63.01 (62.34 to 63.30) | 61.5 (61.4 to 61.5) | 6.52 (6.31 to 6.58) | 8.14 (7.80 to 8.42) | 588 (575 to 589) |

Processor time per frame beside egui's, in ms. egui's are from its own README. Its "skipping" is a
prototype that is off by default.

| Earlier copies | Shape | Ours | egui | egui, skipping |
| --- | --- | --- | --- | --- |
| 0 | one message | 1.23 | 1.14 | none |
| 5 | one message | 1.13 | 1.33 | 1.19 |
| 5 | messages of their own | 1.12 | 1.26 | 1.04 |
| 50 | one message | 1.05 | 3.00 | 1.53 |
| 50 | messages of their own | 1.07 | 2.74 | 1.14 |
| 200 | one message | 1.22 | 8.72 | 3.05 |
| 200 | messages of their own | 1.20 | 7.29 | 1.50 |

On software rendering a frame takes 63 ms here and 30 in egui. Memory is higher too: egui rests at 72 MB on
Intel and 198 MB on software rendering.

The processor backend, from the same script at `1c7c092`: 2.57 to 2.93 ms on Intel over all seven rows,
with 78 to 112 MB at rest, and 19.9 ms with 198 MB on software rendering.

## Lines of code

Without tests, blanks, and comments. A file names the framework if it names a crate beneath, or one of our
layers that lets its types through.

| Written once | Lines | | For each component | Lines |
| --- | --- | --- | --- | --- |
| `shell` | 337 | | Transcript: blocks, selection, scrolling, links, accessibility | 1,418 |
| `draw` | 238 | | Field | 436 |
| `text` | 520 | | Stack | 243 |
| `tree` | 419 | | Button | 188 |
| `markdown` | 662 | | Label | 104 |
| `theme`, `kit` | 119 | | Dialog | 90 |

The components' `lib.rs` has 16 more, and the app has 667, of which 63 measure. In all 5,457 lines:
**4,569 name the framework and 888 don't.** egui's sample has 1,500 and 482, with the tree and the list
that this one leaves out. Everything here was written because the crates beneath have no
widgets. masonry's own weren't used, as the test asks.

## Behavior

`cargo test --workspace` runs 69 tests, none of which opens a window. `copying.rs` and `interface.rs`
drive the whole screen with keys and clicks and read what it draws.

| Part | State | Evidence |
| --- | --- | --- |
| Answer streams, and the view follows its end | Works | `the_view_follows_the_end_until_the_person_scrolls_up`, `scrolling_to_the_end_follows_it_again`, capture `streaming` |
| One drag across blocks copies plain text | Works | `random_drags_copy_what_they_highlight` (1,500 drags at three widths, whitespace aside), `everything_is_copied_in_order_with_its_shape`, capture `copy` |
| A selection made while the answer streams | Works | `a_selection_made_while_the_answer_streams_neither_grows_nor_goes`, capture `select-streaming` |
| Widths between 720 and 1280 | Works | `nothing_reaches_past_the_window_at_any_width`, capture `widths` |
| Field: Enter, Shift+Enter, lines | Works | `send_keeps_the_keyboard_and_enter_sends_once`, capture `field` |
| Field: undo | **Missing** | Parley's editor has none |
| Chinese, Japanese, Korean | Works with fcitx5's pinyin, Mozc, and Hangul | `composed_text_is_sent_only_once_accepted`, captures `ime-zh`, `ime-ja`, `ime-ko`, `ime-zh-shift`, `ime-ja-shift` |
| Dialog: focus, Tab, Escape, return, draft | Works | `tab_stays_in_the_dialog_both_ways`, `a_cancelled_draft_is_kept_and_a_created_one_is_not`, capture `dialog-keys` |
| Enter and Space on every button, once for each press | Works | `enter_and_space_press_every_button_of_the_dialog`, `one_press_acts_once_however_long_it_is_held` |
| Links by key | Works | `a_link_is_followed_by_key_and_by_click`, capture `keys` |
| Focus when a button goes, or the window changes size | Partly: from "Jump to latest" it goes to Send | `the_keyboard_moves_on_when_a_button_goes`, `resizing_keeps_a_focused_link_in_view` |
| A draft, when Enter is for something else | Partly: a second Enter on "Jump to latest" sends it | `a_draft_stays_when_enter_is_for_something_else` |
| Leaving while composing keeps the text as it looks | Works | `text_under_composition_is_kept_wherever_the_person_goes`, captures `ime-zh-click`, `ime-ja-click`, `ime-ko-click` |
| A drag below an answer that grows | Works, and the text stays under the pointer | `a_drag_below_a_growing_answer_keeps_its_start` |
| Focus and selection at 3:1 | Works | `components/tests/theme.rs`, both themes |
| Selecting a word in Chinese or Japanese | **Partly** | Parley ships no dictionary for them, and says so in debug builds |
| Selecting the answer by key | **Partly** | Ctrl+A alone |
| Tabs in text | Partly | A fixed gap, as Parley has no tab stops |

`look --tree` (captures `tree`, `tree-dialog`) names the window, headings, list items, the table with its rows
and cells, the link, the field, and every button, and shows a modal dialog with Name focused. A code block is a
labelled text. A link stands beside its paragraph rather than in it. Under the dialog, the answer's parts
still say they are enabled.

## Differences from the web client

- Code wraps rather than scrolls sideways, so that one drag can cross it.
- Copied text keeps list numbers, and puts tabs between cells.
- The message field grows with its text, and the dialog's too.
- An empty conversation shows nothing, as the fixture has no words for it.

## What was missing, and what a full client would still need

- masonry_core has no dialog layer, no focus trap, and no return of focus. `tree` holds those.
- The shell can't be woken from another thread, which streaming from a network needs.
- Windows aren't suspended and resumed, which phones need.
- No tree, list that builds only its visible rows, menu, tooltip, image, or animation.

## Windows without a graphics driver

On a Windows machine where wgpu finds no GPU, it takes WARP, Microsoft's software adapter. The copy in
Windows 10.0.26100, which is Windows 11 24H2 and Server 2025, ends the whole process with 0xc0000005 while
it compiles one of Vello's compute shaders. No program can catch that. Measured on GitHub's
`windows-latest`, whose only adapter is WARP 10.0.26100.33648 through DX12:

| What | Result |
| --- | --- |
| The drawing tests, at once, on 2 threads, and on 1 | Crashed 59 of 60 times |
| One test alone | Crashed 3 of 3 |
| The program itself | Crashed as it opened |
| The tests with Microsoft's newer WARP 1.0.23 beside them | Passed 10 of 10, in 56 s each |
| The program with WARP 1.0.23 | Ran, at 18.5 frames a second |

The stack is inside `d3d10warp.dll` alone, from `Task_CompileShader` to `FeCleanup::Pass2`, on a thread of
its own. Another project [found the same fault](https://github.com/cuelight-org/cuelight/issues/23), and
that Windows 10's older WARP draws. It isn't [wgpu's crash with several
devices](https://github.com/gfx-rs/wgpu/issues/11159), since one device is enough.

`draw` now refuses that adapter, so the program ends with a message that names it. **The drawing tests
therefore skip themselves on `windows-latest`, and nothing draws there in CI.** A real client needs more:
Vello on the processor when the only adapter is software, or Microsoft's newer WARP shipped beside
it. Neither is tried on Windows. Drop the refusal once Windows carries the fix.

## Android and iOS, from source

winit, wgpu, and AccessKit support both. Beneath our shell, though, winit 0.30 sends no composed text on Android: it
shows the keyboard, and that is all. arboard has no clipboard for either. We'd write both, in `shell`
alone. Neither has been built.

## Licenses

`deny.toml` is the main one, unchanged, and every crate comes from crates.io.
