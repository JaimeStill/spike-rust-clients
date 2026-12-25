# 0014: How a screen is laid out

**Status:** `taffy` is Jaime's choice, and the layer over it went in on 2026-12-24, after its probe
([journal](../../context/journal/2026-12-24-m3-design.md)). Two screens stand on it, a session and a decision's card.

## The choice

A screen declares its layout by CSS's rules (flexbox and grid), and `taffy` works them out, behind a layer of our own in
`native-design`.

**The rule for a builder:** *where one part's place depends on another's size, both are declared in one `Part`; a
rectangle is reckoned by hand only where data gives the place, as a bar by its time or a list's row by its scroll, and
inside one component's own drawing.*

**It is chosen for faults and for a known standard. It is neither shorter nor faster:** the two screens took 319 lines
and take 347, and a frame of them takes 15 to 27% longer, 3% of the 4 ms gate at the most.

## What it is

`native_design::layout`:

- **`Part`**: `row`, `column`, `grid`, `stack`, `words`, `named`, `sized`, with CSS's names for the rest: `gap`, `padding`,
  `flex_share`, `shrink`, `min_height`, `align_self`. It is plain data, without a closure: it is compared and copied as
  any value. A text goes on in another line unless `nowrap` says one line, which ends in an ellipsis.
- **`Measure`**: what a layout asks as it is laid out, by key: how large a control is in this much room, and a text's lines.
- **`Places`**: a rectangle for each key, and the texts as they were laid out for them.
- **`Breadth`**: the named breaks, `Narrow`, `Middle` and `Wide` at the web's 36 and 48 rem, for a window or for a part.
- **`outline`** draws the boxes with their names, as a browser's inspector does: `PREVIEW_BOXES=1` in the preview.
  `Places::tree` writes them as text.

**A name that is wrong is said** (C22). `Part::lay` is handed the controls that the page has there, by whoever owns
which there are. A debug build, and so every test, ends with the name where one of them has no place or is hidden, where two
parts have one key, where the screen knows nothing of a part that is named, where a place is asked for that no part has,
and where parts are put in what holds none. A release goes on without the part, since a person's work would go with the
program.

A declaration is made, laid out by `taffy`'s own `TaffyTree` and dropped in each frame. Nothing is kept. `taffy` 0.17.0
(MIT, with `slotmap` and `smallvec`, both in the tree already) shows in no public signature, and `deny.toml` lets only
`native-design` name it. It breaks its interface about monthly, and has one main author; the layer is what that touches.

**Where it differs from CSS, on purpose:** every box is a `border-box`; no margin is less than nothing, and nothing is
placed `absolute`, so that in one layout only a `stack` puts one part over another; a share in a grid is `minmax(0, 1fr)`.

## What it costs

On the development laptop, 2026-12-24, in release, egui's backend without a window, medians of 2,000 frames in µs. By hand
is the middle of seven runs, and declared of three, each under the build lock.

| | By hand | Declared | More |
|---|--:|--:|--:|
| 200 answers, 1280 | 446 | 518 | 72 (16%) |
| 200 answers, 390 | 335 | 398 | 63 (19%) |
| A call to decide, 1280 | 570 | 691 | 121 (21%) |
| A call to decide, 390 | 453 | 575 | 122 (27%) |
| Sub-agents, 1280 | 496 | 568 | 72 (15%) |
| Sub-agents, 390 | 376 | 444 | 68 (18%) |

- One layout takes 38 to 53 µs: 15 to 25 in its 12 to 20 asks for a size, and the rest in `taffy` and its tree.
- **A frame has one layout for a session, and one more for each call that waits,** in view or not. The list of sessions has
  two, for what stands over it and the message to send, and an item, the items and a search have one. With every page
  converted it would be about six: the header, the contexts, the notices, the view with the message to send, and a dialog.
  That is about 0.3 ms of the 4 ms gate here, by reckoning and not by measurement. A phone's processor has less room, and none was measured.
- **A list's rows aren't each a layout of their own,** unless that is measured first: forty in view would take 1.6 ms.
- **Keeping a layout was measured and isn't built.** To compare a declaration with the last one takes 1 µs. What is
  named has to be asked again all the same, since a draft or a font may have changed it, so that keeping saves the 22 to 28 µs
  that are `taffy`'s, 0.7% of the gate, in frames that nobody waits for. It would be a second owner of where things are (C14).

## What moved

1,150 windows (23 states, five widths from 320 to 2560, five heights from 400 to 1200, two text sizes), each node that a
tool is told of and each text that stands once: 190 are the same, 691 differ by 2 units at most, 242 by 8, and 27 by
more. Edges are rounded to whole units now. The 27 have two causes:

- **The choice of agent** is up to 39 wider in a low window at the largest text (14 windows). Harmless: beside it are only the
  glyphs, which stay as wide, and no word is lost.
- **The messages over the one to send** give up to 14 of their height at the largest text (13 windows), so that the message
  to send stands whole. Main gave them their half whatever the conversation needed at the least, and let the page be higher than
  the window: at 1280 by 720 the message to send was cut by the window's edge, and isn't now. The price is in the window of
  768 by 844: what scrolls there ended just under the first line of "Send again, though it may have arrived", and ends
  within that line now. It scrolls on in both. By flexbox's rules the half can't be had back without a sum over
  everything else in the page.

## Which faults it ends

| Fault | Can it still be written? | Its test |
|---|---|---|
| b7967fb: one part gave way and what stood under it stayed, over the conversation | Not in one declaration: no part has a place of its own to forget. Between two layouts that a screen puts together by hand, yes | Stays until every view is declared, then one for all of them is enough |
| 1586d0d: at 320 a button was measured on one line, and lay over the conversation | Yes, but only where a size is told and not in a screen: a size that ignores the room it is asked for. Planted in the trial, the preview's `what_was_written_in_a_session_that_is_gone` saw it | Stays |
| An answer's status cut off at the largest text | Not with `words`, which breaks by itself; in a component that measures one line, yes | Stays for the component |
| f637aee: in a low window the message to send gave way before the choice of agent | Yes: what gives way is a choice, now one word (`shrink`, `min_height`) and no order of sums | Stays |
| 331eee4, m3-keep: a status, or why a save failed, under the fold | Yes. It is about scrolling and the order of things | Stays |
| m3-rules: "Add rule" pushed out of a low dialog | Harder: a foot that doesn't shrink, under a body that does. Nothing forces it | Stays |
| 6fb10e3, 2430943: the name over a choice or a note on one line | Yes, inside a component | Stays |
| A control that the page has and a screen gave no place | Not unseen: `lay` says its name in every test that shows it | New |

So it ends one kind of fault, a sum forgotten or done in the wrong order, and makes no test of today's needless by itself.

## What is harder

- **CSS's surprises come too.** A part of a row is no narrower than its longest word unless `min_width` is 0;
  `align_self` works across, so in a column it makes a track 0 wide; a flex column needs `min_height` on what scrolls; an
  empty part takes a gap all the same, which broke a button's name over two lines until it was left out.
- **A size is asked for several times,** at up to five widths. The layer remembers, so it is once for each width. What
  answers has to be cheap: an answer that walked the page's order took 30 to 45 µs of a frame.
- **A size that changes its form by its room doesn't fit.** The select of agents hides its name in a narrow place. CSS asks
  first how wide it would like to be, gets the form with the name, and shrinks that. A container query would say it in two
  forms, but the room at which one gives way depends on the words of both, so that it would be a factory for one use. It
  stays, and the select is up to 39 wider for it.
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

The protocol for measuring that 0002 refused is there now, as one trait of two functions, `Measure`.

## Moving the rest

Checkpoint 8's screens begin with it. The others move when they are next changed, and at the latest in M5, each a pull
request of its own that moves no pixel but by rounding, held to the one before by comparing every place as here:

| Views | Lines that lay out, sums in them (the trial's count) |
|---|---|
| The decisions' count, and the messages over the one to send | 122, 31 |
| Items, search and the origin | 265, 68 |
| An item | 199, 36 |
| Sessions, uploads and the view of nowhere | 174, 42 |

`flow`, `fit` and `beside_height` go with the last that uses them. The dialogs, the header and the pane weren't counted.
Not measured: the time to build, the size of the program with the layer, a phone, and the crate's rules on another system.
