# The toolkit layer's trial: steps 1 and 2

Evidence for the conditions in [the toolkit layer](toolkit-layer.md), on egui.

## Step 0: what the independent check found

Each has a test that failed first, on the path the real app takes.

| Fault | Fixed by | Test |
|---|---|---|
| A held key presses a button again and again | A plugin that keeps which keys are down, since winit's repeats reach egui unmarked | `a_held_key_presses_a_button_once` |
| Focus is nowhere after Escape, or after a click on a button, and typing is lost | Escape leaves the focus where it is, and a click on a button doesn't take it | `typing_goes_on_after_escape_and_after_a_button_is_clicked`, `escape_on_a_button_leaves_the_focus_there` |
| A drag that starts on a link shows the keyboard's ring | The ring shows only after Tab | `a_drag_that_starts_on_a_link_shows_no_ring` |
| The 1,500 drags read the highlight only in a window 14,000 high | It is read at the size of the drag, letter by letter, against the tall window | the three `five_hundred_drags_…` |

- **In `look`, with a key really held** for 3 seconds on "Larger": before, the text grew to its largest; after, by one step.
- **The reading fails now for what passed before:** the highlight hidden in windows under 1,000 high (5 of 8 tests
  fail), 14 px short (7 of 8), and painted over (7 of 8). A letter counts as highlighted where the topmost box under it
  is the highlight, at the line's top, middle, and bottom.

## Step 1: the toolkit, with egui behind one trait

`native-toolkit` names no egui. `native-egui` fills its `Backend` trait, and `native-router` holds what keys mean,
moved out of `mikoshi-state` so that both can use it without the one needing the other.

- **The transcript and the button moved onto it.** Compared pixel by pixel in `look` with the proof's binary, the
  conversation is the same. Four things differ: the field's border and caret, as it has the focus from the start,
  its label by a pixel, the buttons' corners, and "No messages yet", which stands some 20 px higher.
- **What moved:** focus, Tab order, the marker of the keyboard, held keys, clicks, the accessibility tree, the list
  with its anchor, scrolling, and bar, and the time for work off screen.
- **What didn't:** a click on a link, since the same press may begin a selection. The transcript tells the toolkit
  where each link is, and takes the click itself. Selecting text has one user, so it stayed (C12).

**Dead ends**

- *The colors of light and dark differed by a hair from before.* egui blends letters by its own theme, so the
  backend has to be told which one it is: `darken`.
- *The focus came back unmarked after an arrow key,* since the program moves it, by a command. Whether it's marked
  now follows from what the person used last.

## Step 2: the context tree

`tree.rs` holds how a row looks. The rows, their keys, and their names come from `mikoshi-state` through one adapter
in the demo, which is the only place that knows both. `mikoshi-state` got `State::stops()`, one for each tree, and
`Tree::version()`.

| Row | Test in `crates/demo/src/parity.rs` |
|---|---|
| T1 | `t1_the_root_is_open_and_children_come_a_page_at_a_time` |
| T2 | `t2_a_click_opens_closes_chooses_and_reads_on` |
| T3 | `t3_each_key_goes_where_it_should_and_tab_stops_once` |
| T4 | `t4_it_opens_down_to_the_chosen_context_however_many_pages_that_takes` |
| T5 | `t5_a_query_says_so_and_does_not_open` |

They run on fixture data. Nothing here read from Mikoshi.

**Other than the web client's:** loading is a row of its own, and not a word beside the name. Whether a row is open
is in the node, but AccessKit's Linux adapter (`accesskit_atspi_common`) has no word for it, so Orca can't hear it.

## Step 3: one contract

`native_toolkit::contract::keep` opens any program through a `Driver`, which a backend fills. The button, the
transcript, and the tree beside the transcript keep it: some contexts, 200, 5,000 (only with optimizations, so CI
skips it: `cargo nextest run --release -p native-demo`, 2.7 s), none, loading, and failed. Each rule was seen to fail:

| Rule | Broken by | What failed |
|---|---|---|
| Tab stops once at each, and comes round | Tab back skips one | 3 of 5 |
| What Tab reaches is marked | Tab doesn't mark | 5 of 5 |
| The focus is never nowhere | The nearest control isn't taken | 2 of 5. The other three start with a focus of their own |
| A click on nothing leaves it | Such a click drops it | 2 of 5 |
| One press, one command | Each runs twice | 5 of 5 |
| A held key presses once | Repeats aren't told apart | 5 of 5 |
| What can't be used does nothing | Its refusal is ignored | The button, the only one with such a control |
| Everything is told, with a name | No names; rows off screen left out; one control left out | All, but by AccessKit's and the harness's own checks first |
| Text can be read, light and dark | Fainter notes in dark | 4 of 5 |
| Nothing is cut off from 320 up | Rows as wide as the tree; buttons pushed out | 1 and 4 of 5 |
| A width doesn't move the focus | It does below 350 | 3 of 5 |
| A frame's time | 60 ms more in the tree | 3 of 5 |

**Two rules passed when they were broken,** and were made stricter: a held key, and a click on nothing.

It measures only the toolkit's own work in a frame: without optimizations it allows 40 ms, and otherwise 4.

## Frame times

Processor time of the whole process for a frame, in ms: median / 95% / worst. "Before" is the proof's binary and
"after" the toolkit's, taken in turn under the build lock, at 1280 wide, on Vulkan. Cores 0-11 are the performance
cores. "Changes" is width, text size, and theme. Unpinned, the runs were on performance cores but for the odd
sample, except "changes, no tool, before", which spent two thirds on efficiency cores. None was on low-power ones.

| What | Tool | Pinned to | Before | After |
|---|---|---|---|---|
| Scrolling, one message | no | 0-11 | 0.58 / 1.04 / 1.27 | 0.56 / 0.98 / 1.36 |
| Scrolling, one message | yes | 0-11 | 0.86 / 1.49 / 2.15 | 0.75 / 1.29 / 1.81 |
| Scrolling, 200 messages | no | 0-11 | 0.56 / 1.04 / 1.38 | 0.54 / 0.94 / 1.29 |
| Scrolling, 200 messages | yes | 0-11 | 1.19 / 1.99 / 3.09 | 0.91 / 1.43 / 2.04 |
| Changes, one message | no | 0-11 | 0.97 / 1.31 / 2.88 | 0.97 / 1.32 / 2.83 |
| Changes, one message | yes | 0-11 | 1.55 / 2.02 / 3.13 | 1.39 / 1.83 / 3.53 |
| Changes, 200 messages | no | 0-11 | 0.98 / 1.34 / 2.83 | 0.99 / 1.34 / 2.81 |
| Changes, 200 messages | yes | 0-11 | 1.70 / 2.22 / 3.35 | 1.47 / 1.94 / 3.34 |
| An answer arriving | no | 0-11 | 0.40 / 0.80 / 1.14 | 0.42 / 0.81 / 2.07 |
| An answer arriving | yes | 0-11 | 0.74 / 1.27 / 1.80 | 0.60 / 1.06 / 1.48 |
| Scrolling, one message | no | none | 0.72 / 1.09 / 1.41 | 0.56 / 0.89 / 1.51 |
| Scrolling, one message | yes | none | 0.93 / 1.63 / 2.21 | 0.87 / 1.48 / 2.00 |
| Changes, one message | no | none | 0.99 / 1.41 / 3.67 | 0.98 / 1.38 / 4.10 (1 over) |
| Changes, one message | yes | none | 1.53 / 2.16 / 4.20 (1 over) | 1.40 / 2.02 / 4.07 (1 over) |

- **No worse, and with a tool better.** Pinned, no frame took more than 4 ms on either side.
- **Unpinned, one frame in 2,513 went just over 4 ms:** with a tool before and after, and without one only after.
- Two unpinned runs of "after" gave no result and were run again by the script. Their logs were overwritten, so the
  cause isn't known.

The tree's own, after only, pinned: the focus goes down a row each frame, then the root closes and opens. The
second set is the thread that draws.

| Rows | Tool | Whole process | Drawing thread |
|---|---|---|---|
| 5,000 | no | 0.53 / 1.29 / 2.09 | not taken |
| 50, a page | yes | 0.54 / 1.00 / 2.89 | 0.42 / 0.81 / 1.70 |
| 500 | yes | 0.58 / 1.38 / 18.07 (21 over) | 0.46 / 1.13 / 2.64 |
| 5,000 | yes | 0.65 / 18.03 / 38.06 (144 over) | 0.51 / 1.66 / 12.93 |

**With a tool, opening or closing thousands of rows at once misses 4 ms.** For 5,000, the process is busy for about
half a second, mostly off the drawing thread, which took up to 13 ms. That is likely AccessKit's Linux adapter telling
the bus of each row, but it wasn't profiled.
The window went on at 60 frames a second. A page at a time, 50 rows in the made-up service, stays under 4 ms.
A branch opened again after many pages would meet it.

**A dead end:** the first run of this bench showed 1.4 ms at worst, because Right on the open root went into it, and
so Left never closed it. Printing the number of rows gave it away.

## The conditions

| Condition | Found | Met |
|---|---|---|
| At most two workarounds that components know about | None for egui | Yes |
| The tree has no code of its own for focus, Tab, accessibility, or scrolling | None in `tree.rs`, 170 lines. It paints the keyboard's mark | Yes |
| No component names egui | None in `components/src` or `toolkit/src`. The components' tests still send egui's events, but for the contract | Yes |
| The same contract tests pass on both backends | On egui. Step 3 of the trial decides | Open |
| Frame times on egui no worse | Above | Yes, but for thousands of rows at once with a tool |
| Under 2,000 lines without backends | 2,276, or 1,742 without comments and blank lines. The router is 328 more, and the contract 635 | **No** |

## Where our own backend may not fit

1. **Text fields.** `edit` hands over a whole field: caret, selection, input methods, undo, its scrolling, and its
   part of the accessibility tree. egui does all of it, and ours has none.
2. **Letters before a key.** When letters and Enter or Tab come in one batch, the egui side holds the key until the
   field has the letters. Nothing in the trait says so.
3. **Laying out again.** Components ask for the same text each frame and count on a cache.
4. **Color.** It is part of a layout, and can be replaced when it's painted. Ours must do both.
5. **The wheel** comes smoothed by egui.

## Left undone

- `Role::Area` has the shape of `m2-live`. There, `router.rs` is still in `mikoshi-state/src/kit`, so the merge has to
  take this crate, which also has Page Up and Page Down. `focus.rs` is split there, and `tree.rs` changed on both.
- The contract's clock leaves out painting and telling the tool. The bench has both.
- No test with a real screen reader, by finger, or with an input method.
