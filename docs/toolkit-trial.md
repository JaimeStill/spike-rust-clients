# The toolkit layer's trial

Evidence for the conditions in [the toolkit layer](toolkit-layer.md): on egui, and on a second backend of our own
parts that has no window.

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

`native-toolkit` names no egui. `native-egui` fills its `Backend` trait, and `native-controls` holds what keys mean,
moved out of `mikoshi-state` so that both can use it without the one needing the other.

- **The transcript and the button moved onto it.** Compared pixel by pixel in `look` with the proof's binary, the
  conversation is the same. Four things differ: the field's border and caret, as it has the focus from the start,
  its label by a pixel, the buttons' corners, and "No messages yet", which stands some 20 px higher.
- **What moved:** focus, Tab order, the marker of the keyboard, held keys, clicks, the accessibility tree, the list
  with its anchor, scrolling, and bar, and the time for work off screen.
- **What didn't:** selecting text, which has one user (C12). Clicks on links moved later, below.

**Dead ends**

- *The colors of light and dark differed by a hair from before.* egui blends letters by its own theme, so the
  backend has to know which one it is. It was told by `darken`, and now infers it from the window's background.
- *The focus came back unmarked after an arrow key,* since the program moves it, by a command. Whether it's marked
  now follows from what the person used last.

## Step 2: the context tree

`tree.rs` holds how a row looks. The rows, their keys, and their names come from `mikoshi-state` through one adapter
in the demo, which is the only place that knows both. `mikoshi-state` got `State::stops()`, one for each tree, and
`Tree::version()`.

| Row | Test in `mikoshi/mikoshi-preview/src/parity.rs` (then `native-demo`) |
|---|---|
| T1 | `t1_the_root_is_open_and_children_come_a_page_at_a_time` |
| T2 | `t2_a_click_opens_closes_chooses_and_reads_on` |
| T3 | `t3_each_key_goes_where_it_should_and_tab_stops_once` |
| T4 | `t4_it_opens_down_to_the_chosen_context_however_many_pages_that_takes` |
| T5 | `t5_a_query_says_so_and_does_not_open` |

They run on fixture data. Nothing here read from Mikoshi.

**Other than the web client's:** loading is a row of its own, and not a word beside the name. Whether a row is open
is in the node, but AccessKit's Linux adapter (`accesskit_atspi_common`) has no word for it, so Orca can't hear it.

## One contract

`native_toolkit::contract::keep` opens any program through a `Driver`, which a backend fills. The button, the
transcript, and the tree beside the transcript keep it: some contexts, 200, 5,000 (only with optimizations, so the
suite skips it and `mise run stress` runs it: 2.7 s on the demo's own screen, then `native-demo`, and 8.5 s on own and
25 s on egui on the real screen, [issue 65](https://github.com/JaimeStill/spike-rust-clients/issues/65)), none, loading,
and failed. Each rule was seen to fail:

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
sample, except "changes, no tool, after", which spent two thirds on efficiency cores. None was on low-power ones.

| What | Tool | Pinned to | Before | After |
|---|---|---|---|---|
| Scrolling, one message | no | 0-11 | 0.55 / 0.96 / 1.38 | 0.51 / 0.98 / 1.26 |
| Scrolling, one message | yes | 0-11 | 0.88 / 1.46 / 2.00 | 0.72 / 1.18 / 1.69 |
| Scrolling, 200 messages | no | 0-11 | 0.53 / 1.06 / 1.73 | 0.60 / 1.13 / 1.32 |
| Scrolling, 200 messages | yes | 0-11 | 1.19 / 1.99 / 2.54 | 0.94 / 1.49 / 2.02 |
| Changes, one message | no | 0-11 | 0.98 / 1.31 / 2.83 | 0.98 / 1.32 / 3.01 |
| Changes, one message | yes | 0-11 | 1.53 / 1.99 / 3.02 | 1.37 / 1.78 / 3.17 |
| Changes, 200 messages | no | 0-11 | 0.98 / 1.31 / 2.85 | 0.98 / 1.33 / 3.15 |
| Changes, 200 messages | yes | 0-11 | 1.70 / 2.21 / 3.60 | 1.46 / 1.92 / 3.56 |
| An answer arriving | no | 0-11 | 0.40 / 0.78 / 1.19 | 0.42 / 0.84 / 0.94 |
| An answer arriving | yes | 0-11 | 0.64 / 1.21 / 1.85 | 0.67 / 1.22 / 1.57 |
| Scrolling, one message | no | none | 0.54 / 0.98 / 1.28 | 0.54 / 0.99 / 2.14 |
| Scrolling, one message | yes | none | 0.88 / 1.43 / 2.21 | 0.81 / 1.34 / 1.93 |
| Changes, one message | no | none | 0.98 / 1.40 / 3.20 | 0.98 / 1.39 / 3.51 |
| Changes, one message | yes | none | 1.53 / 2.17 / 3.12 | 1.38 / 1.94 / 4.23 (1 over) |

- **With a tool, better,** but for an answer arriving, which is the same. Pinned, no frame took more than 4 ms on
  either side.
- **Without a tool, the same to slightly worse:** scrolling 200 messages takes 0.07 ms more, and the slowest frame of
  a change 0.2 to 0.3 ms more. Each was run once, so this may be chance. At `36d04c9` both were equal.
- **Unpinned, one frame in 2,513 went over 4 ms,** to 4.23, with a tool.
- "After" is commit `a5a1703`, with the review's changes. The second backend added a list to `edit`, which egui leaves
  alone. It wasn't measured by itself: two runs with it, and with the rows told a few at a time, gave 0.99 / 1.57 / 2.46
  for scrolling and 1.45 / 1.93 / 3.45 for changes, with a tool and 200 messages.
- One unpinned run of "before" gave no result twice, and then did. The cause isn't known.

The tree's own, pinned, at `36d04c9`: the focus goes down a row each frame, then the root closes and opens. The
second set is the thread that draws. The last row, run again three times at `a5a1703`, had 28 to 59 ms at worst.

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

**A dead end: telling a tool that has just come of 32 rows out of view a frame** (`23f4db1`, taken back in `f1a5f6c`).
Three runs each, 5,000 rows:

| | Frames over 4 ms | Worst, process | Worst, drawing thread |
|---|---|---|---|
| All at once | 140, 143, 143 | 28, 29, 59 ms | 11.5 to 12.1 ms |
| 32 a frame | 175, 186, 196 | 44, 150, 160 ms | 7.8 to 8.4 ms |

It is the same work in all, more of it late, and the tool has part of the tree for 2.5 seconds. The time is spent off
the drawing thread, so what would help is there, or telling only of a window of rows.

## After the review

### Text, keys, and the focus are under the contract

Typed text is an event like any other, `Toolkit::frame` holds back what comes after it, and `Driver` can type and
compose. What a backend's own field alone understands, such as Backspace, passes through as `Event::Own`.

| Rule | Broken by | Tests that failed |
|---|---|---|
| Tab forward, against the order of declaration | Tab skips one | 5 |
| A tool is told the focus | It isn't | 3 |
| A region's key doesn't repeat | It does | 2 |
| What is placed is declared | One isn't | 1 |
| Letters, then Enter, all go | Nothing is held back | 1 |
| A composed Enter sends nothing | It isn't marked | 1 |
| A field's node has its text | It hasn't | 1 |
| The same text laid out again is cheap | No cache | 5 |
| A frame's time | 60 ms more for each event | 3 |

**Two things the older tests hid.** egui's test harness shows one frame for each event, so letters and Enter never came
in one frame; the driver now puts them in together. And a button with no name passed, until a test of its own.

### One owner for the pointer

`Toolkit` decides what a press lands on, what covers it included, and gives a component only drags. Links are controls.
No component reads `ui.input.events`. It stayed small: 453 lines added and 181 taken out, 172 of them new tests.

| Broken by | Test in `components/tests/pointer.rs` or the contract |
|---|---|
| A press goes to what is beneath | fails |
| A link that can't be used works | fails |
| A finger's tap does nothing | fails |
| A drag that ends on its own link follows it | passed at first, and fails since the test was extended |
| A second press isn't counted; a small tremble is a drag | fail |

32 captures of 8 screens, at 1280 and 390, light and dark, have no pixel that differs from `36d04c9`.

### Step 3: the same on our own parts

`native-own`, which is `native-headless` since 2026-12-24, has text and an editor from [`bakeoff/own`](https://github.com/JaimeStill/spike-rust-clients/tree/bakeoff-samples/bakeoff/own), on parley, records what is painted, and has no window. 41 tests
run on it as on egui: the contract, the five rows of parity, and all that drive a window through `Driver`. 5,000 rows
pass too, in release, in 4.7 s.

**What had to change for it:**

| Where | Change |
|---|---|
| Components | Nothing |
| Toolkit | `Ui::edit` takes the drags on a field, as the transcript does, and passes them on |
| Trait | `edit` has a fourth argument, `drags`. egui ignores it, as its field follows the pointer by itself |
| Contract | `keep_backend` checks a field's node too, since our own could leave it empty there |
| `deny.toml` | The font license, for a second crate |

**The field fits, with a seam:** the pointer reaches it in two ways, one for each backend. And what a field is asked
by keys is the backend's to know, so each has its own table for them.

**Faults in it, all seen to fail:** no cache, no drags, an empty node, an unmarked composed Enter, no scrolling to the
caret.

**What it doesn't prove:** a window, real painting, real input methods, undo, pasting, a finger in a field, or speed.

| Crate | Lines | Without comments and blank lines |
|---|---|---|
| `native-toolkit`, without the contract | 2,601 | 1,995 |
| Its contract | 1,034 | 868 |
| `native-controls` | 328 | 237 |
| `native-egui`, with 264 of its test window | 1,130 | 949 |
| `native-own`, with 175 of its test window | 1,004 | 824 |

### What still names egui

- `native-egui`, and `demo/src/main.rs`, which opens it. An example in the documentation of `mikoshi-state` does too.
- Two tests in `components/tests/tree.rs` and one in `layout.rs`, which need its scale and its thrown away passes.
- The line in each test macro that picks the backend.

## What the second check found

A second agent used the toolkit at `103f110` and broke it on purpose. Four faults, mended here.

**1. No test saw what a backend paints.** The tests read what components asked for, so egui could paint no text at
all and pass, and eight of nine breaks in our own parts did. Each driver now says what came out on its far side:
`Driver::screen` gives boxes, edges, and letters with their place, size, color, weight, and slant, from egui's
shapes and from the mesh of each letter there, and from the recorded painting here. `look` finds every mark that was
asked for among them, in its order and inside its clip, with each letter where `Laid::lines` says it is. `keep` does
it at every width and after every step, and the tests that read a highlight read it from there.

| A backend's own promises | In `contract/form.rs` |
|---|---|
| Letters large, heavy, slanted, colored, and over several lines; boxes; edges; clipping | `styles_come_out` |
| Each key of the field, Backspace and Delete by letter and word, copy and cut | `keys_work_in_a_field` |
| The field's letters inside it, and the caret beside them | `a_field_shows_its_text` |
| The clipboard, the next frame, the pointer's shape, closing | `what_is_asked_for_comes_out` |

And one for components: a window that asks for no more frames looks, and reads to a tool, as it does after four
more. `native-own` records wakes, so a forgotten one shows there too.

**2. The focus went out of view.** A list that follows its end went on following when Tab reached a link already in
view. Now it holds, also while what it shows is shorter than the view, and after a click on a link:
`a_link_with_the_focus_stays_in_view_while_more_arrives`.

**3. Large text covered the header at 320 and 420.** Its buttons now wrap. The contract tries the largest text at every
width, 420 added, and refuses two texts painted over each other. Captures after nine presses of Larger:
`.state/shots/demo-built/header-large/`.

**4. A key that left the focus where a click had put it showed no mark.** Enter, Space, and every key that moves
now show it. Escape and shortcuts don't.

**All 26 breaks are caught,** the verifier's 15 and 11 more, with the 1,500 drags left out of the run: the three of
the highlight (4 to 8 tests each), egui's text, boxes, edges, clip, weight, clipboard, wakes, hand, and close
(1 to 22), our own parts' nine (1 to 21), and one for each mended fault (2 to 8). Before the mending the new rules failed
28 of 91 tests, for faults 3 and 4 and for a mistake of their own: the font for code joins two dashes into one sign, so
only letters and digits are looked for in code.

**Not seen still:** lines under and through a text, how round a corner is, and a selection that egui's own field
paints.

## Check 3: a whole screen

`mikoshi/mikoshi-preview/src/client.rs` (then `native-demo`) shows the header, the context tree, the conversation, the message field, the drawer at 390,
and a dialog that makes a context. All of it comes from `mikoshi-state`, on fixture data: the controls, their order,
what each sends or why not, what is inert under what, and where the focus goes. `mise run look -- demo client` at the time, and
`client-dialog`, `-query`, `-drawer`, `-notices`, `-long`, `-empty`, `-loading`, `-failed`.

| 0002 asks | Evidence, on both backends |
|---|---|
| Tab follows a declared order | `tab_goes_round` in the contract, over the state's `stops()`: forward and back, once each, in view, marked |
| One press sends one command | `key_sends_once`: 12 keys on every stop, pressed and held |
| The same one a click sends, for every control | `a_click_is_its_key`: compares the commands themselves, in fresh windows. 37 places at 1280, 14 at 390, 25 in the drawer, 3 and 7 in the dialog |

The contract runs at 1280 with nothing open, the dialog, the dialog with a filter, and the notices, and at 390 with
nothing open, the drawer, and the dialog. `overlay.rs` makes a context by keys alone and by clicks alone, and ends in the
same place.

**What was open after the review is settled,** each by a rule that was seen to fail:

| Question | Answer | Broken on purpose |
|---|---|---|
| What is inert | `Page::cover`, which the screen fills from the state's `covers()`. Tab passes it by, and nothing reaches it. It was hidden from tools, and [isn't any more](toolkit-layer.md#what-an-accessibility-tool-is-told-of). Nothing else decides it | Tab, the press, the wheel, the hidden flag, and the order of drawing: 4 to 6 tests each |
| Hover that ignores a modal above it | `Ui::pointer_on` asks what is on top, and `pointer_in` isn't public any more. What comes under a pointer that rests is lit | 6, and 1 for that last part |
| A press on a dialog's empty area | Does nothing, since the ground is placed as a region without a command | 2, by the notices, which make nothing inert. Under the dialog a press is stopped by the modal already |
| A surface that isn't a control | The same | |
| A release never heard | `Event::Lost`, sent when the window goes behind another: the drag ends, and a late release is no click | 6, and 3 for egui's bridge alone |

**What the screen needed that the toolkit didn't have:**

| Added to the toolkit | Left in the screen or the components |
|---|---|
| `cover`, `hear`, and `scrolls` on the page | Boxes side by side (`flow`), in components |
| `place_option`: one of a choice's options as a place to press, and as a node for tools | The shade, the sheet, where everything stands |
| `pointer_on`, in place of `pointer_in` | The dialog's body that scrolls: a `List` of one row |
| `Doing`: the field is told when something lies over it | Why an inert control couldn't be used before, see below |
| `Event::Lost` | A hint in a field, cut to its width |

Still no widget tree, no layout engine, and no styling system.

**Faults that the screen found:**

- **The tree of a program that changes its controls could end the program.** A control that went away and came back
  wasn't told to accessibility tools again, and AccessKit panics at a child it doesn't know. No screen so far had
  controls that go. Both drivers now hold what is told to AccessKit's own rules.
- **A list could rest half done.** When the last row out of view was measured, the scroll bar was already painted, and no
  other frame was asked for. It showed as one failure in some 50 runs, on a busy machine. The contract now starts
  counting at the first frame, and fails each time without the mending.
- **egui's field felt the pointer through the dialog:** the pointer's shape changed over it.
- **An inert control loses its reason.** The state answers `Covered` for each, so Send lit up under the shade, having
  been gray. The screen remembers the last reason. `mikoshi-state` should say both.

Move, Upload, and Tool rules open dialogs with a tree or files of their own. They are refused here with a reason.

**What the first dialog cost:** 96 lines in the screen, 40 for a body that scrolls, and 275 for the field, the choice,
and boxes side by side, which every later dialog shares. The toolkit grew by some 270 lines for all of the screen, the
contract by some 1,000 with the mending above. It taught that inertness is more than something drawn on top: Tab, keys,
the wheel, the pointer, the tool's tree, and the backend's own field each have to be told. The last two were wrong at
first, and only the contract showed it.

**Compared with the web client** (`.agent/scratch/shots/13` and `14` of the main checkout): buttons say their names,
where the web shows icons with a key. The context's path over the view and over the tree, the line under Chat, people's
messages at the right, and the hint in the message field are missing. The dialog has the web's words and order. A view
that isn't a session shows its controls and says so. This screen is for the check, and M3 builds the real one.

**Captures,** each looked at, at 1280 and 390, light and dark: `.state/shots/demo-built/client*/`. With real input, a
context made while the pointer, the wheel, and a drag tried what is inert: `real-keys/`, and the drawer:
`drawer-hover/`. A name that is taken: `client-refused/`. Looking found what no test did: typed text stood 4 points too high
in egui's field, and rows of options stood too far apart. Both are mended.

**All 18 breaks are caught.** Five runs weren't a fair try at first: two didn't compile, and three were judged by tests
that couldn't see them. One of those three needed a new test, another a new step in the contract.

**Time,** after the screen was built (`mise run measure-demo -- 1`, on any core, with other work beside it, so compare
loosely): with a tool 3 of 6,893 frames over 4 ms, worst 5.09. Without, 0 of 6,889, worst 3.92. This measures the
conversation, and not the whole screen.

## Check 4: egui's newest development commit

On the branch `m2-egui-next`, which is never merged: egui, eframe, and egui_kittest at
`74e4dac7ac472446af76e8e6ec85581bb777fdfb` of 2026-12-17. `deny.toml` allows that one source there.

| | |
|---|---|
| Lines of code that name egui, before | 63, of which 62 are in `native-egui` and one is in a component's test |
| The limit, a tenth | 6 |
| Lines of code changed | **0.** Three lines of `Cargo.toml` name the commit |
| Tests | `mise run check` passes, with 534 tests |
| What broke | Nothing |
| What broke silently | Nothing found: 16 captures of 4 screens have no pixel that differs |
| Time | 15 minutes, with two starts lost to files missing in the new worktree, and no work on the code |

**It passes, and proves little by itself.** The commit is 19 commits after the release of 0.38.0, on 2026-12-01, and
touches little that we use. To see more, the same code was tried on older releases, without keeping it:

- On 0.37.0, from 2026-10-15, it builds unchanged, and the 57 tests on egui pass.
- On 0.36 the features of eframe have other names, so Cargo refuses. It wasn't tried further.

One change may matter on macOS, where no test of ours runs: Control with a click is now the other button's click.

## The conditions

| Condition | Found | Met |
|---|---|---|
| At most two workarounds that components know about | None for egui | Yes |
| The tree has no code of its own for focus, Tab, accessibility, or scrolling | None in `tree.rs`, 170 lines. It paints the keyboard's mark | Yes |
| No component names egui | None in `components/src` or `toolkit/src`. Three of their tests do, above | Yes |
| The same contract tests pass on both backends | They do, with no change to the components and one to the trait | Yes, without a window |
| Frame times on egui no worse | Above | Yes with a tool, within 0.3 ms without one. Thousands of rows at once with a tool miss 4 ms |
| Under 2,000 lines without backends | 2,873, or 2,207 without comments and blank lines, with what a whole screen needed. It was 2,601 and 1,995 before that, and 2,276 and 1,742 before the review | **No** |

## Left undone

- `Role::Area` has the shape of `m2-live`. There, `router.rs` is still in `mikoshi-state/src/kit`, so the merge has to
  take this crate, which also has Page Up and Page Down. `focus.rs` is split there, and `tree.rs` changed on both.
- The contract's clock leaves out painting and telling the tool. The bench has both.
- No test with a real screen reader, or by finger in a real window. With an input method, pinyin was tried by hand in
  `look`: the Enter that accepts doesn't send.
- The contract gives a tree 600 frames to be told, and the demo changes by itself after 1.5 seconds, so a row that is
  told late by luck passes.
