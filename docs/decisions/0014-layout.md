# 0014: How a screen is laid out

State: a draft of 2026-12-24, from the trial on `m3-layout-rules`. Jaime has decided for `taffy`; the rest is for him to
read. On that branch e51c7bf has a session and a decision's card on the layer with sizes in closures, built and tested.
The commits after it make a declaration data, as this page describes it, and **haven't been compiled**.

## The choice

A screen declares its layout by CSS's rules (flexbox and grid), and `taffy` works them out, behind a layer of our own.

**The rule for a builder:** *where one part's place depends on another's size, both are declared in one `Part`; a
rectangle is reckoned by hand only where data gives the place, as a bar by its time or a list's row by its scroll, and
inside one component's own drawing.*

It is chosen for faults and for a known standard, not for less code: the two screens tried got no shorter.

## What it is

`native_components::layout`, some 530 lines without comments and blanks, 28 of them the inspector:

- **`Part`**: `row`, `column`, `grid`, `stack`, `words`, `named`, `sized`, with CSS's names for the rest: `gap`, `padding`,
  `flex_share`, `shrink`, `min_height`, `align_self`. It is plain data, without a closure or the `Ui`: it is compared and
  copied as any value.
- **`Sizes`**: what a layout asks as it is laid out, by key: how large a control is in this much room, and a text's lines.
- **`Places`**: a rectangle for each key, and the texts as they were laid out for them.
- **`Breadth`**: the named breaks, `Narrow`, `Middle` and `Wide` at the web's 36 and 48 rem, for a window or for a part.
- **`outline`** draws the boxes with their names, as a browser's inspector does: `PREVIEW_BOXES=1` in the preview.
  `Places::tree` writes them as text.

A declaration is made, laid out by `taffy`'s own `TaffyTree` and dropped in each frame. Nothing is kept. `taffy` 0.17.0
(MIT, with `slotmap` and `smallvec`, both in the tree already) shows in no public signature, and `deny.toml` lets only
this crate name it. It breaks its interface about monthly, and has one main author; the layer is what that touches.

**Where it differs from CSS, on purpose:** every box is a `border-box`; no margin is less than nothing, and nothing is
placed `absolute`, so that in one layout only a `stack` puts one part over another; a share in a grid is `minmax(0, 1fr)`.

## What was measured

On the development laptop, 2026-12-24. The old tree is 36d656f with the choice of agent made one line high, as the new
one has it.

| | By hand | Declared |
|---|---|---|
| Code that lays out the session and the card, in lines | 345 | 346, of which about 80 say sizes, which other views can use |
| Sums on coordinates in it, by a pattern | 82 | 17 |
| `min`, `max` and `clamp` in it | 17 | 5 |
| Layout's part of a frame, 200 answers, 1280 and 390 | 21 and 18 µs | 57 and 50 µs |
| The same, two calls to decide | 59 and 59 µs | 148 and 140 µs |
| The whole frame, 200 answers | 505 and 358 µs | 551 and 408 µs |
| The same, two calls to decide | 697 and 567 µs | 804 and 670 µs |
| Allocations of a frame, 200 answers at 1280 | 4,376 | 4,657 |

Times are medians of 2,000 frames, the middle of three runs, on egui's backend without a window or a graphics card. They were
taken with sizes in closures, before the declaration was data, and weren't taken again. The lines, sums and limits are counted in the form as data.

**Places:** of 320 screens (ten states, four widths, four heights, two text sizes) 74 are the same, 170 differ by a unit or
two, since each edge is rounded, 51 by up to 8 and 25 by more. Each of the 25 was read, and has one of three causes: the
stand-in for the choice of agent, which is a select by now; a message's placeholder that has room for one letter more;
and the share of the messages that wait, which in a low window get what is left where that is less than half. So the message
to send shows whole at 1280 by 720 at the largest text, where the window's end cut it off.

## Which faults it ends

| Fault | Can it still be written? | Its test |
|---|---|---|
| b7967fb: one part gave way and what stood under it stayed, over the conversation | Not in one declaration: no part has a place of its own to forget. Between two layouts that a screen puts together by hand, yes | Stays until every view is declared, then one for all of them is enough |
| 1586d0d: at 320 a button was measured on one line, and lay over the conversation | Yes, but only where a size is told and not in a screen: a size that ignores the room it is asked for. Planted, it was seen by the preview's `what_was_written_in_a_session_that_is_gone` | Stays |
| An answer's status cut off at the largest text | Not with `words`, which breaks by itself; in a component that measures one line, yes | Stays for the component |
| f637aee: in a low window the message to send gave way before the choice of agent | Yes: what gives way is a choice, now one word (`shrink`, `min_height`) and no order of sums | Stays |
| 331eee4, m3-keep: a status, or why a save failed, under the fold | Yes. It is about scrolling and the order of things | Stays |
| m3-rules: "Add rule" pushed out of a low dialog | Harder: a foot that doesn't shrink, under a body that does. Nothing forces it | Stays |
| 6fb10e3, 2430943: the name over a choice or a note on one line | Yes, inside a component | Stays |

So it ends one kind of fault, a sum forgotten or done in the wrong order, and makes no test of today's needless by itself.

## What is harder

- **CSS's surprises come too.** Met in two hours: a part of a row is no narrower than its longest word unless `min_width` is
  0; `align_self` works across, so in a column it makes a track 0 wide; a flex column needs `min_height` on what scrolls.
- **A size is asked for several times,** at up to five widths. Without remembering them a text 16 parts deep was measured 78
  times. The layer remembers, so it is once for each width.
- **"At most half of what is free"** is said by two parts of `flex: 1 1 0`, the second with `max_height` its content's height:
  each has half, and what the second doesn't need goes to the first. The content's height has to be known before, since
  `taffy` has no `max-height: max-content`. Where the first is at its least, the second gets less than half.
- **What a declaration can't say,** a screen still has to: which of the named parts scrolls, is drawn over, or has the focus.
- **`taffy` has no subgrid.** The signals view needs none, since its lanes are one grid.

A wrong layout is easier to find: the boxes show with their names.

## What 0002 has to say instead

Its line "Layout stays functions from rectangles to rectangles, in the components. There is no tree of widgets that is
kept, no protocol for measuring and arranging, and no styling system" becomes:

> Layout is a function from a declaration and a width to rectangles, by CSS's rules ([0014](0014-layout.md)), and what it
> can't know it asks by key. The declaration is data and goes with the frame. There is no tree of widgets that is kept, and
> no styling system: a part has no color, no font but its text's, and takes nothing from the part around it.

The protocol for measuring that 0002 refused is there now, as one trait of two functions, `Sizes`. It belongs with the
theme in `native-design`, where Jaime has decided that layout goes: `layout` names `native-toolkit` for `Job`, `Laid`, `Point`
and `Rect` alone, and `outline` for the `Ui`, so `outline` stays in the components.

## Before it becomes `native-design`

- Compile the form as data, run the screens' and the preview's tests on it, compare its places, and time it again.
- Merge it with the select for the choice of agent (`m3-select`). The stand-in here is one line high on a row of its own, and
  two tests of the old choice fail on it: `agents::the_choice_of_agent_leaves_the_message_to_send_in_view_in_a_low_window` and
  `agents::the_choice_of_many_agents_leaves_the_conversation_most_of_the_view`.
- Decide where `outline` goes: it draws, so it needs the `Ui`. And whether `Job` and `Laid` come to `native-design`, or it names
  the crate that has them.
- `named` and `Sizes::size` have no answer for a key that nobody knows: a screen gives 0 by 0, and nothing says so.
- Look at the boxes as `outline` draws them, which nobody has.
- Not measured: the time to build, the size of the program with the layer, and the crate's rules on another system.
- Faults not planted yet: a word that may break in a row (`longest_word` left out), which a first plant showed that the test
  didn't see; `flex_share` over a part's own size, the same; and a place that goes wrong in `gather`, for
  `whatever_gives_way_no_part_lies_over_another`, which none of twelve plants made fail. The first two have stronger tests
  that never ran. `what_is_declared_is_a_value` never ran either.

## Moving the rest

Checkpoint 8's screens begin with it. The others move when they are next changed, and at the latest in M5, each a pull request of its own that
moves no pixel but by rounding:

| Views | Lines that lay out, sums in them |
|---|---|
| The decisions' count, and the messages over the one to send | 122, 31 |
| Items, search and the origin | 265, 68 |
| An item | 199, 36 |
| Sessions, uploads and the view of nowhere | 174, 42 |

`flow`, `fit` and `beside_height` go with the last that uses them. The dialogs, the header and the pane weren't counted.
