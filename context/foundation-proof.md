# The foundation's proof: checks 1 to 4

Evidence for the checks of [0002](decisions/0002-foundation.md). Checks 5 and 6 aren't started.

| | Result |
|---|---|
| 1. What is highlighted is what is copied | Passes, in 1,500 of 1,500 drags |
| 2. At most 4 ms, with no accessibility tool listening | Passes: the worst of 13,786 frames took 3.64 ms |
| 2. At most 4 ms, with a tool listening | **Fails**, narrowly: the worst took 5.62 ms |
| 2. Every block in the tree, and every link reached by Tab | Passes, in both shapes |
| 3. A whole screen: Tab's order, and a press and a click send the same command, once | Passes, on both backends ([how](toolkit-trial.md#check-3-a-whole-screen)) |
| 4. egui's newest development commit, with at most a tenth of the lines that name egui changed | Passes: 0 of 63, 19 commits after 0.38.0 ([more](toolkit-trial.md#check-4-eguis-newest-development-commit)) |

**The trigger of 0002 for workarounds isn't met:** it reopens the choice at more than five faults in egui that we work
around, and there are four ([below](#workarounds-for-egui)). Before the toolkit layer the builder counted eight, and the
independent check five.

## The independent check

By a second agent, at `f84f473`, on the same laptop. It corrects the builder's account below.

| | Builder | Checked again |
|---|---|---|
| 1. By use | pass | Pass: every paste compared matched its capture |
| 1. The 1,500 drags | pass | **Weak evidence:** the highlight is read only after the window is resized to 14,000 high, so hiding it at every size the drags use still passed |
| 2. No tool | worst 3.64 ms | Pass, with a thin margin: 0 of 20,671 over, worst 3.77 |
| 2. Tool listening | 56 of 13,775 over, worst 5.62 | **Fails, narrowly:** 16 of 34,471 over, worst 5.10. It is the code, and the frames that could be placed are width changes |

- **The slow scrolling run was most likely a low-power core.** Pinned there, the same run gives a median of 3.29 ms
  and 65 of 450 over; on performance cores 0.88 and none. The builder hadn't recorded the core. Over 13 unpinned
  runs, none landed there, but a person's could. Limits must name the core they are measured on.
- **Workaround 8 does nothing in the real app.** A held key still presses a button again and again: egui-winit always
  sends `repeat: false`, and egui sets it later. The test set the flag itself, so it passed.
- **Focus is often nowhere:** after Escape, and after a click on a header button. What is typed next is lost.
- **When a tool connects,** one frame takes 40 ms and the next 11 to 15. Places out of view settle in 10.7 s.
- **Workarounds, counted strictly: five faults in egui** (3, 4, 5, 7, and 8). 1 and 2 are parts we'd own anyway, and 6
  comes from our own design. So the trigger of more than five isn't met, by one.
- **Beside the samples,** with a tool and 200 earlier answers while one streams: egui's sample 123 to 126 ms a frame,
  our own toolkit's 1.4 to 3.3, this module 0.73 to 0.91. One run each, measured differently, so compare loosely.
- **Not measured:** a change while scrolled up, a real screen reader, and scrolling past answer 134 of 200.

### The toolkit layer, checked again

By a second agent, at `103f110`, with the toolkit between the components and egui. Milliseconds, whole process, as above.

| | Frames | Over 4 ms | Worst |
|---|---|---|---|
| With a tool, on performance cores 0 to 11 | 20,677 | 0 | 3.88 |
| No tool, on the same | 20,675 | 0 | 3.13 |
| With a tool, on any core | 18,783 | 6 | 4.47. At `f84f473`: 16 of 34,471, 5.10 |
| With a tool, on efficiency cores, changes | 10,036 | 49 | 6.27 |
| The same, scrolling | | 0 | 3.28 |

- **So check 2 passes on performance cores, and narrowly fails as it was written,** which names no core.
- When a tool connects, one frame takes 27 to 28 ms, where it was 40 to 41.
- Opening rows with a tool takes 4.7 ms for 100, 16 to 19 for 250, and 21 to 48 for 5,000. No gap passed 25 ms on
  screen.
- Ten runs of the changes were repeated because the machine was busy or gave no result, and weren't kept.
- By use, every earlier fault is mended.
- **It found four faults,** mended since ([how](toolkit-trial.md#what-the-second-check-found)). The worst: since
  `1aad6bf` the 1,500 drags of check 1 had read what components ask for and not what egui paints, so a wrong
  highlight on screen would have passed. They read egui's own shapes again, and pass.

## What was built

- `crates/markdown` names no toolkit: the blocks of a message, read again only where they changed; a
  conversation of messages; a selection over it; and the commands a person can give (N7).
- `crates/components`, on egui: theme, fonts, buttons, the window, and the transcript, which lays out, draws,
  selects, copies, and tells accessibility tools.
- `crates/demo`: one window to look at and measure. `mise run look -- demo answer`.

## Check 1: what is highlighted is what is copied

`cargo test -p native-components --test copying`

1,500 drags, 500 each in windows 1280, 820, and 390 wide, while the fixture's answer streams. The test reads
the rectangles and letters that were painted, works out from their places alone what is highlighted, and
compares that with the clipboard, spaces and line breaks included.

| Window | Copied something | With a line break | Reached text out of view |
|---|---|---|---|
| 1280 | 497 | 464 | 137 |
| 820 | 498 | 462 | 136 |
| 390 | 496 | 446 | 154 |

- **Weaker in one case:** in rounds that change the text size during a drag, letters are compared and white
  space isn't.
- **The test can fail:** it did when the highlight of a line's end was removed, and when copying trimmed spaces.
- **A plain click, then copy,** takes the passage clicked, and highlights it:
  `a_click_and_a_copy_take_the_passage_clicked_and_show_it`.
- **With real input in `look`:** drags over lists, a table, a quote, and code, pasted into the message field;
  and a drag held past the top edge while some 4,300 more letters arrived.

## Check 2: at most 4 ms a frame

`scripts/measure-demo.sh 2`, a release build, on Intel(R) Arc(tm) Graphics (MTL), Vulkan, Mesa 26.3.1. Each frame counts the processor time of the whole
process, all threads, from its start to the next one's. The 200 earlier answers differ from each other, so no
layout is shared. Milliseconds; each of the two runs' median and 95th percentile, and the worst frame of both.
The changes are eight rounds of width, text size, and theme while an answer arrives, 91 frames around each.

| | Shape | Tool | Median | 95th percentile | Worst | Over 4 ms |
|---|---|---|---|---|---|---|
| An answer arriving | one message | no | 0.36 / 0.39 | 0.66 / 0.82 | 1.49 | 0 of 949 |
| Scrolling | one message | no | 0.48 / 0.54 | 1.03 / 0.88 | 1.41 | 0 of 920 |
| All changes | one message | no | 0.98 / 0.99 | 1.38 / 1.44 | 3.44 | 0 of 5025 |
| Only width | one message | no | 0.92 / 0.92 | 1.37 / 1.39 | 3.44 |  |
| Only text size | one message | no | 1.02 / 1.03 | 1.40 / 1.48 | 2.53 |  |
| Only theme | one message | no | 1.01 / 1.03 | 1.41 / 1.47 | 2.78 |  |
| An answer arriving | a message each | no | 0.46 / 0.41 | 0.62 / 0.82 | 1.07 | 0 of 948 |
| Scrolling | a message each | no | 0.56 / 0.53 | 0.99 / 1.01 | 1.40 | 0 of 919 |
| All changes | a message each | no | 0.99 / 0.98 | 1.42 / 1.39 | 3.64 | 0 of 5025 |
| Only width | a message each | no | 0.91 / 0.91 | 1.34 / 1.37 | 3.64 |  |
| Only text size | a message each | no | 1.05 / 1.01 | 1.47 / 1.43 | 2.66 |  |
| Only theme | a message each | no | 1.03 / 1.00 | 1.46 / 1.39 | 2.48 |  |
| An answer arriving | one message | yes | 0.63 / 0.66 | 1.12 / 1.34 | 3.00 | 0 of 948 |
| Scrolling | one message | yes | 3.02 / 0.83 | 4.43 / 1.47 | 5.62 | 50 of 906 |
| All changes | one message | yes | 1.56 / 1.53 | 2.32 / 2.18 | 4.99 | 3 of 5025 |
| Only width | one message | yes | 1.45 / 1.42 | 2.25 / 2.21 | 4.99 |  |
| Only text size | one message | yes | 1.72 / 1.65 | 2.43 / 2.21 | 3.61 |  |
| Only theme | one message | yes | 1.50 / 1.47 | 2.18 / 2.06 | 4.24 |  |
| An answer arriving | a message each | yes | 0.66 / 0.62 | 1.48 / 1.26 | 2.40 | 0 of 949 |
| Scrolling | a message each | yes | 1.11 / 1.16 | 1.69 / 1.91 | 3.06 | 0 of 921 |
| All changes | a message each | yes | 1.68 / 1.67 | 2.33 / 2.39 | 4.37 | 3 of 5026 |
| Only width | a message each | yes | 1.56 / 1.56 | 2.32 / 2.49 | 4.37 |  |
| Only text size | a message each | yes | 1.85 / 1.82 | 2.43 / 2.44 | 3.50 |  |
| Only theme | a message each | yes | 1.41 / 1.40 | 2.16 / 2.14 | 4.00 |  |

- **With a tool, 6 of 10,051 frames around changes are over,** by at most 1 ms, mostly the frame a new width
  first shows. Every node that moved is one signal on D-Bus, some 80 µs (*estimate*), and egui's own widgets
  move in that frame too.
- **One scrolling run with a tool had 50 of 445 frames over.** It was slow from its first frame, 3.02 ms in the
  median, and the second run wasn't, 0.83. An earlier build showed the same for 12 seconds and then stopped.
  The likely cause is the processor's clock, since `powersave` was set and other work ran beside it, but that
  wasn't shown.

- **Every block is in the tree,** in both shapes: `every_block_of_two_hundred_answers_is_in_the_tree`.
- **Tab and Shift+Tab reach all 200 links,** in both shapes: `tab_reaches_every_link_and_back`.
- **Not counted above:** the one frame when an accessibility tool first connects tells some 8,200 nodes at
  once. `bench.rs` measures after that. Telling as many again, by a fault now mended, took 48 to 116 ms.
- **Places out of view lag** for a tool: after a change they are told four blocks a frame, some 11 seconds for
  2,600 blocks. What is in view is told within two frames.

## What makes a height out of date

| Change | Heights | Drawings |
|---|---|---|
| Width, text size, scale, fonts | Measured again | Laid out again |
| Theme's colors | Kept | Laid out again |
| More text | Only the blocks that changed | The same |

What is in view is always laid out exactly, in the frame that shows it. What isn't is measured outward from the
view, for at most 0.6 ms a frame, and estimated until then. The view holds on to the block at its top, or to the
end, so a wrong estimate moves only the scroll bar. `tests/layout.rs` tests each row.

## Workarounds for egui

As the code is since the toolkit layer, which replaced what an earlier table here described. Only faults in egui or
eframe count: they do what their own interface says they don't, or keep back what a program needs. All are in
`crates/toolkit-egui/src/`.

| # | Fault | Where | What we do |
|---|---|---|---|
| 1 | A held key comes to the program without the word that it repeats, which winit gave | `bridge.rs`, `down` and `last`, and where `take` sets them | Remember which keys are down |
| 2 | Text that was laid out before the texture of letters was emptied is drawn wrong, and nothing says so | `bridge.rs`, `sample` and `start_frame` | Ask for one short text each frame, and see whether it's a new one |
| 3 | eframe doesn't tell its app that an accessibility tool asks for the tree anew, and AccessKit panics on what is sent then | `window.rs`, all of `Loop` | Wrap its event loop |
| 4 | A field puts its caret where a press is before it takes the letters that came earlier in the same frame | `bridge.rs`, `later`, and `input_hook` | Keep the press for the next frame |

**Four, where 0002 reopens at more than five.** The builder once counted eight, of the code before the toolkit. Of
those, three are in the table as 1, 2, and 3. The others were egui's own selection, scrolling, Tab, and tree, and the
focus of a clicked link. They are parts that the toolkit owns by choice now, and nothing in it works around egui's.

These don't count:

- **The theme guessed from an opaque fill** (`frame.rs`, `fill`), which the reviewer calls borderline. egui has
  `set_theme`, and it works. The fault is ours: the toolkit's interface never says whether the window is dark, so this
  backend has to guess. It costs one more thing in `Backend` to mend, which 0002 asks a line for.
- **A field that something covers, told not to act and not to scroll** (`frame.rs`, `edit`). egui offers both
  settings, and can't know what our dialogs cover.
- **A field of one line put in the middle of its place** (`frame.rs`, `edit`). The toolkit asks for a higher line than
  a field of egui takes, which is a difference and not a fault.

Telling the tree in parts of 32 blocks is for
AccessKit's Linux adapter, which compares siblings in quadratic time, and not for egui.

## Commands (N7)

- **Simpler:** the component's `show` returns a list of commands, and `run` is one match that does them. Keys
  became one function with no state. A clicked link, Enter on it, and a screen reader's press are the same
  `Open`. A test runs a command with no window events at all.
- **Harder:** what a person asks for now happens after the frame is drawn, so it shows one frame later. Where
  a drag's end is stays inside the component, since it needs the drawn letters, and so does moving the focus.
- **Not there yet:** egui's own buttons still act on Enter and Space themselves, and `keys.rs` belongs to the
  router that check 3 builds.

## Dead ends

- **A scrolling measurement that didn't scroll.** It pressed keys while the conversation had no focus, and showed
  fine numbers of a view that stood still. A capture of where it ended gave it away. It sends commands now.
- egui runs a pass and throws it away when a panel comes out at another size, which each change of text size or
  theme did. We took the transcript for gone in that pass, and told a tool everything anew: 48 to 116 ms.
- With every block a sibling in the tree, a listening tool cost 8 to 12 ms a frame.
- Telling the place of everything that moved in batches, twice a second, cost 11 to 18 ms in that frame.
- Laying out the old view before the new one after a resize cost 4.0 to 4.1 ms in one frame of 2,513, twice.
  Now only what the view has room for is laid out, and lines that still fit are kept.
- `grim` sometimes gives no picture while the window changes size, and `look` then ends the run. The script
  repeats a run only when it ended without a result, and says so.

## Known flaws

- A wrapped line starts with a space when the word before it fills its line. egui breaks lines that way.
- No right-to-left text, no selection by touch, no colors in code, and a box in place of an image.
