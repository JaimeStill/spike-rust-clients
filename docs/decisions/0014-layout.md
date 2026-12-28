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
took 347 after the trial, and a frame of them takes 9 to 18% longer, 60 µs of the 4 ms gate at the most.

## What it is

`native_design::layout`:

- **`Part`**: `row`, `column`, `stack`, `words`, `named`, `sized`, with CSS's names for the rest: `gap`, `padding`,
  `grow`, `shrink`, `min_height`, `align_self`. It is plain data, without a closure: it is compared and copied as any
  value.
- **`Measure`**: what a layout asks as it is laid out, by key: how large a control is in this much room, and a text's
  lines.
- **`Places`**: a rectangle for each key, and the texts as they were laid out for them.
- **`Breadth`**: the named break, `Narrow` and `Wide` at the web's 48 rem, for a window or for a part.
- **`outline`** draws the boxes with their names, as a browser's inspector does: `PREVIEW_BOXES=1` in the preview.
  `Places::tree` writes them as text.

**It has what a view uses, and no more.** Columns of a grid, tracks, a row that spreads its parts, an automatic margin,
a text kept on one line and a third break were built for a view that was made up for the trial, and are gone. Each comes
back with its first user; the signals view wants the grid.

**What is wrong in it is said** (C22). `Part::lay` is handed the controls that the page has there, in the page's order,
by whoever owns which there are. A screen can't write that list by hand: `Contents` in `native-components` takes it from
the page, and Clippy refuses `Part::lay` in `mikoshi/` and in `native-components`. Each of these is a fault:

- One of them has no place, or none that shows. Two of them stand in another order than the page's: a part is drawn, and
  read, in the order it is declared in, so that the eye meets another order than the keyboard and the ear.
- Two parts have one key; the screen knows nothing of a part that is named; parts are put in what holds none; the width
  is infinite or no number. To ask for a place that no part has is none: `Places::get` says that there isn't one.

A debug build, and so every test, ends with the name. **A release goes on, and loses no control:** by itself the toolkit
lets Enter press what was drawn nowhere, or, where that scrolls, lets no key press it at all, and on this screen a
person approves what an agent does. So a control that was given no place gets one beneath all the others, where it is
seen, reached and pressed. A text gets a blank place there: a tool still tells it, and nobody reads it. The faults are
kept in `Places`, the screen hands each on once, and the program writes them where it writes the rest of its own, on its
standard error. It has no log of its own.

A declaration is made, laid out by `taffy`'s own `TaffyTree` and dropped in each frame. Nothing is kept. `taffy` 0.17.0
(MIT, with `slotmap`, `smallvec` and `rustc-hash`, all in the tree already) shows in no public signature, and
`deny.toml` lets only `native-design` name it. It breaks its interface about monthly, and has one main author; the layer
is what that touches.

**Where it differs from CSS:**

- Every box is a `border-box`, and its edges are rounded to whole units.
- No margin is less than nothing, and nothing is placed `absolute`, so that in one layout only a `stack` puts one part
  over another. `stack` has no name in CSS: it is a grid whose parts are all in one cell.
- What is `hidden` is so with all in it. In CSS a part of what has `visibility: hidden` can be visible again.
- There is no `overflow`. What is higher than its place isn't cut: what scrolls is a part without a size of its own
  here, and a component draws in it.
- A session's screen tells a part that is asked how wide it would like to be no more than the layout's own width
  (`max-content`). So a name that is wider than the window counts as wide as the window, where CSS would count all of
  it.

## What it costs

On the development laptop, 2026-12-24, in release, egui's backend without a window: the middle of three runs by turns,
with nothing else running, each the median of 2,000 frames in µs. By hand is 0b90b27. `mise run look:frames -- 0b90b27`
takes them.

| | By hand | Declared | More |
|---|--:|--:|--:|
| 200 answers, 1280 | 440 | 495 | 13% |
| 200 answers, 390 | 327 | 386 | 18% |
| Two calls to decide, 1280 | 550 | 598 | 9% |
| Two calls to decide, 390 | 444 | 489 | 10% |
| Sub-agents, 1280 | 489 | 546 | 12% |
| Sub-agents, 390 | 370 | 429 | 16% |

- One layout takes 38 to 53 µs: 15 to 25 in its 12 to 20 asks for a size, and the rest in `taffy` and its tree.
- **A frame has one layout for a session.** The list of sessions has two, for what stands over it and the message to
  send, and an item, the items and a search have one. With every page converted it would be about six: the header, the
  contexts, the notices, the view with the message to send, and a dialog. That is about 0.3 ms of the 4 ms gate here, by
  reckoning and not by measurement. A phone's processor has less room, and none was measured.
- **A call that waits has a layout of its own, which is kept** while all that it was laid out by is the same: the
  declaration, the name of the box that allows always, the theme, the fonts and the width, compared as one value. Any
  number of calls may wait, in view or not, and each took a layout in every frame before.
- **The limit is about 70 calls that wait at once.** A frame takes 0.7 ms with 10, 1.8 with 40 and 7.0 with 100, at
  1280, so it passes the gate of 4 ms between the last two; about where is reckoned from the three. It isn't the layout
  that grows so, but the page: for each control of a call the state looks through all that wait, for each page that is built, four a frame then.
  Before, it asked for each control whose every one of them was, and 40 calls took 14 ms. `BENCH_CALLS=40,main` times
  it. Beyond the limit nothing is capped and nothing is hidden: frames only take longer. All these are frames at rest.
  Measured again on 2026-12-28, a frame took 2.9 ms with 40 and 15.4 with 100, and with a page that is built twice a frame, as it is since, 2.5 and
  12.0, so the limit is nearer to 50 until issue 197 is done.
- **A list's rows aren't each a layout of their own,** unless that is measured first: forty in view would take 1.6 ms.
- **The session's own layout isn't kept.** To compare its declaration with the last one takes 1 µs. What is named has to
  be asked again all the same, since a draft or a font may have changed it, so that keeping saves the 22 to 28 µs that
  are `taffy`'s, once a frame, in frames that nobody waits for.

## What moved

By the trial's count, against 0b90b27: 1,150 windows (23 states, five widths from 320 to 2560, five heights from 400 to
1200, two text sizes), each node that a tool is told of and each text that stands once: 190 are the same, 691 differ by
2 units at most, 242 by 8, and 27 by more. Edges are rounded to whole units now. The 27 have two causes:

- **The choice of agent** is up to 39 wider in a low window at the largest text (14 windows). Harmless: beside it are
  only the glyphs, which stay as wide, and no word is lost.
- **The messages over the one to send** give up to 14 of their height at the largest text (13 windows), so that the
  message to send stands whole. Main gave them their half whatever the conversation needed at the least, and let the
  page be higher than the window: at 1280 by 720 the message to send was cut by the window's edge, and isn't now. The
  price is in the window of 768 by 844: what scrolls there ended just under the first line of "Send again, though it may
  have arrived", and ends within that line now. It scrolls on in both. By flexbox's rules the half can't be had back
  without a sum over everything else in the page.

After its review the row over a conversation has the page's order in every width. All 1,150 windows stand as they did,
since no state of the trial had the choice of agent beside "Read the session again". The preview's `agent-lost` has both
now.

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
| A control that the page has and a screen gave no place | Not unseen: `lay` says its name in every test that shows it, and a release gives it a place | New |
| The choice of agent before "Read the session again" for the eye, and after it for the keyboard and the ear | Not in one declaration: `lay` holds its order to the page's | New |

So it ends one kind of fault, a sum forgotten or done in the wrong order, and makes no test of today's needless by
itself.

## What is harder

- **CSS's surprises come too.** A part of a row is no narrower than its longest word unless `min_width` is 0;
  `align_self` works across, so in a column it makes a track 0 wide; a flex column needs `min_height` on what scrolls;
  an empty part takes a gap all the same, which broke a button's name over two lines until it was left out.
- **A size is asked for several times,** at up to five widths. The layer remembers, so it is once for each width. What
  answers has to be cheap: an answer that walked the page's order took 30 to 45 µs of a frame.
- **A size that changes its form by its room doesn't fit.** The select of agents hides its name in a narrow place. CSS
  asks first how wide it would like to be, gets the form with the name, and shrinks that. A container query would say it
  in two forms, but the room at which one gives way depends on the words of both, so that it would be a factory for one
  use. It stays, and the select is up to 39 wider for it.
- **"At most half of what is free"** is said by two parts of `flex: 1 1 0`, the second with `max_height` its content's
  height: each has half, and what the second doesn't need goes to the first. The content's height has to be known
  before, since `taffy` has no `max-height: max-content`. Where the first is at its least, the second gets less than
  half.
- **What a declaration can't say,** a screen still has to: which of the named parts scrolls, is drawn over, or has the
  focus.
- **`taffy` has no subgrid.** The signals view would need none, since its lanes are one grid.

A wrong layout is easier to find: the boxes show with their names.

## Moving the rest

Checkpoint 8's screens begin with it. The others move when they are next changed, and at the latest in M5, each a pull
request of its own that moves no pixel but by rounding. **Each is held to the commit before it by both of these.** A
person judges what they list, since a part may be meant to move: they fail only where nothing was compared, a side ran
no test, or the two sides hold different windows.

- `mise run look:places -- COMMIT` opens the screens of a session, or those named, in 25 windows at two text sizes, and
  lists what a tool is told of or a person reads that stands elsewhere, came or went. A text that stands more than
  once in a window is only counted.
- `mise run look:frames -- COMMIT` times a frame of three of them, by turns, and says which state each side
  opened. One that the commit doesn't know isn't timed there.

**Not in any `lay` yet, even on the two screens that are:** how many calls are chosen on, with the button that sends the
choices (`arrange_count`), and the messages over the one to send, with what can be done on each (`arrange_beside`). A
control that is forgotten there is found by nothing but the page's contract, and has no place in a release.

| Views | Lines that lay out, sums in them (the trial's count) |
|---|---|
| The decisions' count, and the messages over the one to send | 122, 31 |
| Items, search and the origin | 265, 68 |
| An item | 199, 36 |
| Sessions, uploads and the view of nowhere | 174, 42 |

`flow`, `fit` and `beside_height` go with the last that uses them. The dialogs, the header and the pane weren't counted.
Not measured: the time to build, the size of the program with the layer, a phone, and the crate's rules on another
system.
