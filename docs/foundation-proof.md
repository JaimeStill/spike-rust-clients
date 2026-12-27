# The foundation's proof: checks 1 to 4

Evidence for checks 1 to 4 of [0002](decisions/0002-foundation.md), which records checks 5 and 6.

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

### The whole screen, after the stall was mended

The stall came back on 2026-12-21, for a dialog and the drawer with a tool listening: [0002](decisions/0002-foundation.md), at the end of M3.

At `e6e744f`, on the same laptop and graphics, nothing else running, each run in the build lock. After 200 earlier answers.
Commands: `mise run measure-demo -- 2 screen CORES` with CORES `0-11` (performance) and `12-19` (efficiency), and
`mise run measure-demo -- 1 screen 20-21` (low power). The dialog and the drawer open and close eight times, with 91 frames
around each. Milliseconds, run 1 / run 2. "Over" counts the frames of both runs over 4 ms / over 8 ms. The last two columns
are the thread that draws alone.

| Cores | | Tool | Median | p99 | Worst | Over 4 / over 8, of all | Worst, drawing | Over 4 / over 8 |
|---|---|---|---|---|---|---|---|---|
| 0-11 | A tool comes | yes | 1.36 / 1.39 | 2.19 / 2.46 | 32.00 / 31.15 | 4 / 4 of 362 | 30.14 / 29.30 | 2 / 2 |
| 0-11 | Dialog | yes | 1.63 / 1.59 | 2.64 / 2.63 | 3.26 / 3.45 | 0 / 0 of 2882 | 2.92 / 3.29 | 0 / 0 |
| 0-11 | Drawer | yes | 1.39 / 1.36 | 2.37 / 2.33 | 3.08 / 3.46 | 0 / 0 of 2882 | 2.95 / 3.43 | 0 / 0 |
| 0-11 | An answer streams | yes | 1.82 / 1.83 | 3.15 / 3.10 | 3.82 / 3.41 | 0 / 0 of 970 | 3.55 / 3.22 | 0 / 0 |
| 0-11 | Scrolling | yes | 2.09 / 2.10 | 3.23 / 2.95 | 3.31 / 3.75 | 0 / 0 of 920 | 3.17 / 3.62 | 0 / 0 |
| 0-11 | 5,000 rows opening | yes | 1.91 / 1.95 | 22.44 / 25.40 | 52.72 / 32.56 | 286 / 284 of 1214 | 13.07 / 12.70 | 18 / 18 |
| 0-11 | Dialog | no | 1.39 / 1.39 | 2.23 / 2.31 | 2.71 / 4.11 | 1 / 0 of 2882 | 2.67 / 4.05 | 1 / 0 |
| 0-11 | Drawer | no | 1.17 / 1.14 | 2.04 / 1.91 | 2.61 / 2.83 | 0 / 0 of 2882 | 2.59 / 2.77 | 0 / 0 |
| 0-11 | An answer streams | no | 1.43 / 1.46 | 2.34 / 2.32 | 2.52 / 2.69 | 0 / 0 of 970 | 2.45 / 2.65 | 0 / 0 |
| 0-11 | Scrolling | no | 1.39 / 1.41 | 2.30 / 2.23 | 3.54 / 2.52 | 0 / 0 of 918 | 3.51 / 2.43 | 0 / 0 |
| 0-11 | 5,000 rows opening | no | 1.47 / 1.53 | 2.69 / 2.74 | 3.69 / 4.08 | 1 / 0 of 1223 | 3.67 / 4.06 | 1 / 0 |
| 12-19 | A tool comes | yes | 2.30 / 2.63 | 9.20 / 6.79 | 50.01 / 44.13 | 6 / 5 of 363 | 47.60 / 41.87 | 2 / 2 |
| 12-19 | Dialog | yes | 2.74 / 2.73 | 3.82 / 3.84 | 5.01 / 4.32 | 12 / 0 of 2882 | 4.67 / 4.10 | 5 / 0 |
| 12-19 | Drawer | yes | 2.27 / 2.37 | 3.40 / 3.41 | 4.52 / 4.08 | 7 / 0 of 2882 | 4.05 / 3.49 | 1 / 0 |
| 12-19 | An answer streams | yes | 3.43 / 3.38 | 4.82 / 5.26 | 5.62 / 5.66 | 156 / 0 of 970 | 5.18 / 5.16 | 118 / 0 |
| 12-19 | Scrolling | yes | 3.20 / 3.56 | 4.46 / 4.81 | 4.83 / 5.39 | 213 / 0 of 913 | 4.64 / 5.13 | 62 / 0 |
| 12-19 | 5,000 rows opening | yes | 3.61 / 3.64 | 91.14 / 153.98 | 220.35 / 505.40 | 320 / 154 of 993 | 21.32 / 26.70 | 204 / 10 |
| 12-19 | Dialog | no | 2.24 / 2.27 | 3.12 / 3.10 | 4.02 / 4.18 | 2 / 0 of 2882 | 3.96 / 4.14 | 1 / 0 |
| 12-19 | Drawer | no | 2.13 / 2.03 | 2.77 / 2.70 | 3.26 / 3.20 | 0 / 0 of 2882 | 3.22 / 3.17 | 0 / 0 |
| 12-19 | An answer streams | no | 2.70 / 2.75 | 3.08 / 3.33 | 3.41 / 3.63 | 0 / 0 of 970 | 3.34 / 3.60 | 0 / 0 |
| 12-19 | Scrolling | no | 2.38 / 2.64 | 3.10 / 3.16 | 3.59 / 3.30 | 0 / 0 of 911 | 3.55 / 3.26 | 0 / 0 |
| 12-19 | 5,000 rows opening | no | 2.76 / 2.74 | 3.76 / 3.90 | 5.49 / 5.59 | 11 / 0 of 1215 | 5.44 / 5.52 | 10 / 0 |

**The dialog and the drawer are met with a tool on both kinds of core.** The verifier had 54 and 90 ms at worst, and they
take 3.46 and 5.01 now. Why is in [toolkit-layer.md](toolkit-layer.md#what-an-accessibility-tool-is-told-of).

Not met:

- **A tool listens, efficiency cores:** streaming has 156 of 970 frames over 4 ms, and scrolling 213 of 913, where one in a
  hundred may. None is over 8. This is our own frame and not the adapter: 3.4 ms in the median, nearly all on the thread
  that draws.
- **No tool, none may be over 4 ms:** one frame of the dialog (4.11) and one of 5,000 rows (4.08) on performance cores, two
  of the dialog (4.18) and 11 of 5,000 rows (5.59) on efficiency cores. What made the single ones isn't known.
- **5,000 rows opening with a tool:** the thread that draws takes 13.1 ms at most on performance cores, within its 16.7, and
  26.7 on efficiency cores, which isn't. The other threads then have 15 to 20 ms of work in each of some 30 frames after
  every opening and closing, and up to 505 ms in one frame on efficiency cores. It is the difference between the process
  and the thread that draws. It wasn't split further for this case. The adapter sends messages for each of 5,000 nodes that
  come or go, and a tree that is whole can't avoid those from outside. Telling rows in portions would spread them, and
  telling only those near the view would end them, at the price that toolkit-layer.md gives.
- **A tool that comes:** its first frame takes 32.0 and 31.2 on performance cores, and 50.0 and 44.1 on efficiency cores,
  where 50 is the limit. It isn't one frame alone: the next takes 15 to 20 for the process, and on efficiency cores a third
  takes 7 to 9.

Low-power cores, once, for the record. Nothing is met there with a tool, and without one only opening rows goes over 8 ms.

| | Tool | Median | p99 | Worst | Worst, drawing |
|---|---|---|---|---|---|
| A tool comes | yes | 6.18 | 22.25 | 75.80 | 72.39 |
| Dialog | yes | 5.34 | 8.19 | 9.97 | 9.46 |
| Drawer | yes | 4.52 | 7.23 | 8.66 | 8.15 |
| An answer streams | yes | 7.13 | 9.30 | 10.18 | 9.20 |
| Scrolling | yes | 6.84 | 8.89 | 9.43 | 8.94 |
| 5,000 rows opening | yes | 7.41 | 258.81 | 589.14 | 42.77 |
| Dialog | no | 4.34 | 5.89 | 7.07 | 6.99 |
| Drawer | no | 3.65 | 5.42 | 6.01 | 5.85 |
| An answer streams | no | 4.84 | 6.35 | 6.69 | 6.49 |
| Scrolling | no | 4.78 | 6.54 | 6.69 | 6.56 |
| 5,000 rows opening | no | 5.18 | 7.05 | 29.20 | 28.77 |

### Opening a list, a conversation and a text (M3, checkpoint 3)

On 2026-12-22, on the same laptop, any core. The limit is gate 2's 4 ms for what is opened again and again.

**In the demonstration,** on the Intel GPU, 200 answers in the conversation, no tool, eight openings, the whole process, one
run each: `.agent/scripts/measure-demo.sh 1 screen "" "items back"`. The worst frame of each opening, milliseconds.

| | First | Later | |
|---|---|---|---|
| 100 items open | 4.1, and 7.2 in a program just started | 1.8 to 3.2 | **The first misses** |
| The conversation, by its address | 6.7 | 6.6 to 8.2, one 14.0 | **Missed.** It is a new step, whose conversation is read anew |
| The conversation, by Back | 3.6 | 3.1 to 3.6 | Met |

- **Where the frame by the address goes:** 2.4 to 2.7 ms to parse the Markdown of 200 answers, 0.7 to show them. The rest
  wasn't split.
- With a tool, opening took 24 to 34 ms and going back 27 to 45. Nothing was done about it.

**On the client's own test window,** with a tool listening and no graphics card, the drawing thread
(`items::stress`, in release): the first frame of 100 items 3.37 ms at 1280 and 3.04 at 390, where it was 8.0; a frame of
scrolling 0.60 at worst.

**The longest text, 128 KiB,** with a tool listening and no graphics card, the first frame at 1280 / 390 pixels, best of five
(`item::stress` in `mikoshi-preview`, in release). The limit is 100 ms to open and 16.7 for each frame after.

| | egui | This client's own window |
|---|---|---|
| A table of 29,000 cells | 67.9 / 63.2 | 29.6 / 30.2 |
| A table whose words wrap | 20.1 / 29.2 | 9.8 / 10.2 |
| Many paragraphs | 25.4 / 25.1 | 15.8 / 15.6 |
| One paragraph | 24.2 / 25.8 | 31.9 / 33.4 |
| One line | 14.5 / 15.6 | 21.3 / 22.5 |
| A block of code | 12.6 / 12.3 | 4.5 / 4.4 |
| Short lines | 3.4 / 3.2 | 2.5 / 2.5 |
| Deep JSON | 2.1 / 1.5 | 1.4 / 1.2 |

The worst frame after the first is 6.3 ms, one line scrolling. All are within the limit, so 128 KiB stays, on this laptop; a
slower machine wasn't measured. A table is one block and is laid out whole, so it is what a larger limit would break first.

**Since a long block is cut** (issue 120, on the same day and laptop, by the same tests): a block over 4 KiB or 32 lines or
rows is laid out a piece at a time, so a frame costs by what shows. 1 MiB of each shape at 1280 pixels, one run each,
milliseconds, before / after: the first frame, the worst of the next, which rest and scroll, and a copy of all.

| | egui, first | next | copy | Own window, first | next | copy |
|---|---|---|---|---|---|---|
| One line | 198 / 4.6 | 7.9 / 1.3 | 6 / 1.3 | 186 / 2.2 | 31.0 / 1.0 | 30 / 0.7 |
| One word | 217 / 3.1 | 7.3 / 1.7 | 6 / 0.7 | 188 / 2.4 | 37.0 / 1.7 | 30 / 0.6 |
| Short lines | 21 / 34 | 1.4 / 1.3 | 7.3 / 5.3 | 18 / 19 | 1.3 / 1.1 | 6.3 / 4.2 |
| Deep JSON | 4 / 4.2 | 2.2 / 1.8 | 2.3 / 1.7 | 2.8 / 3.3 | 1.9 / 1.7 | 1.9 / 1.6 |
| A table of 232,000 cells | 896 / 730 | 17.6 / 2.2 | 16,289 / 9.3 | 451 / 421 | 14.6 / 1.7 | 16,034 / 8.3 |
| A table of words | 197 / 165 | 5.0 / 2.1 | 1,988 / 3.8 | 116 / 109 | 3.3 / 1.6 | 1,932 / 3.4 |
| One paragraph | 247 / 5.9 | 3.1 / 1.4 | 5.4 / 0.7 | 267 / 5.7 | 28.6 / 1.4 | 29 / 0.7 |
| One paragraph, from the right | 554 / 7.0 | 12.0 / 2.0 | 2.8 / 0.7 | 139 / 5.0 | 16.3 / 0.9 | 17 / 0.6 |
| A block of code | 98 / 33 | 0.9 / 1.4 | 14 / 5.3 | 35 / 29 | 0.8 / 1.2 | 12 / 4.4 |
| Many paragraphs | 357 / 358 | 2.8 / 2.4 | 5.3 / 4.8 | 214 / 232 | 2.1 / 2.2 | 5.3 / 4.2 |

What is left of a first frame is reading the Markdown and telling a tool of all of it. At 128 KiB the worst is that of a
table, 43 ms (67 before), and short lines take 3.5 (3.2). A word that streams into a session of 200 turns takes 74 µs in the
median on egui (66 before) and 101 on our own window (94), of the 4 ms that a frame has (`replacing::stress`).

**Why short lines open slower**, by a clock around each step, each window in a process of its own, the median of three,
milliseconds, before / after: 34 / 38 in a new process and 19 / 22 in one that has opened such a text twice, the same in both
windows. All of the difference is the cut, which moves 150,000 lines into the 4,700 lists of the pieces, 20 to 25 ns each.
Telling a tool had doubled as well, from 1.8 to 5.5, since each row was asked about its neighbours; a row now holds where
the rows that it is one with start and how many there are, and it is 2.0. In the table above egui's differ by more, since
each shape there finds the memory as the shape before left it. What remains is the price of cutting; making room for a
piece's lines at once saved 0.5 of its 3.5, too little for a rule of its own. Of the word that streams, what is left is 4 µs in
the walk over all rows in each frame, about 3 ns a row.

**Since a long text is shown whole** (issue 120, part 2, the same day, laptop and tests): the text is read off the drawing
thread, and a tool is told of it in shares. 1 MiB of each shape at 1280 pixels, one run, with a tool listening, milliseconds,
without what the test itself takes. The first frame may take 100, and each after it 16.7. "Read" is off the drawing thread.

| | Memory, MB | Read | egui, first | next | copy | Own window, first | next | copy |
|---|---|---|---|---|---|---|---|---|
| One line | 2 | 0.5 | 1.9 | 1.2 | 0.8 | 1.6 | 1.1 | 0.5 |
| One word | 2 | 0.6 | 2.0 | 1.5 | 1.1 | 1.6 | 1.5 | 0.7 |
| Short lines | 28 | 12 | 3.0 | 1.8 | 5.4 | 2.5 | 1.2 | 4.5 |
| Deep JSON | 3 | 1.2 | 2.2 | 2.0 | 2.3 | 1.5 | 1.7 | 1.7 |
| A table of 232,000 cells | 156 | 135 | 3.9 | 5.5 | 9.6 | 3.5 | 1.3 | 8.3 |
| A table of words | 54 | 37 | 2.2 | 4.2 | 4.3 | 1.7 | 1.3 | 3.1 |
| One paragraph | 2 | 4.6 | 1.8 | 1.3 | 0.9 | 1.5 | 1.5 | 0.6 |
| One paragraph, from the right | 2 | 4.6 | 2.6 | 2.0 | 0.9 | 1.3 | 1.0 | 0.6 |
| A block of code | 28 | 33 | 3.0 | 1.8 | 5.7 | 2.5 | 1.4 | 4.6 |
| Many paragraphs | 137 | 45 | 12.6 | 7.0 | 4.2 | 15.1 | 1.4 | 3.5 |

- **At 32 MiB,** one line, one word, a paragraph either way and deep JSON take 77 to 122 MB: first frame at most 7.0, the next
  at most 4.2, a copy of all at most 33, which misses a frame once. The other five would take over 512 MiB as they show,
  the limit (`MEMORY_LIMIT`), and offer the download.
- **Memory near the limit:** the 512 MiB is a weight, an estimate, and the process holds more. A table of 3 MiB weighs 468 MB,
  and the process held 776 with a tool listening and the system's own library in it, which keeps a tree of all that a tool
  was told: 1.7 times the weight, so some 850 MB at the limit. A read under way takes up to about 500 more until it is
  shown, stopped or refused. The text and its rows alone take 59 MB of the 156 that a table of 1 MiB weighs, by the
  system's count, and the rest of the weight is for the tool (`a_text_and_its_rows_take_under_half_of_its_weight`).
- **What a beginning tells of the whole:** the first 128 KiB say how much a byte of the file weighs, 2.3 for JSON as sent, 4.9 for
  code, 5.6 for prose, 8.1 for Markdown, 48 for a table, and 92 for lines of one letter. At 1 to 31 MiB the whole weighed
  0.96 to 1.00 of that estimate. Where it is over the limit, the words beside the button say that all of it may take more
  memory than a text may here: a table of 15 MiB is at 1.42. The button stays, since a file may begin with a table and go on
  in prose, and only what was read and measured is refused.
- **A stop within one block:** the parser is asked after each 1,024 events, but finds the blocks of a step in one call that
  can't be asked. The longest wait was 0.16 s, in one paragraph of 31 MiB, 0.13 in a table and 0.12 in a block of code;
  it was up to 1.1 (`a_stop_in_one_long_block_is_heard_soon`).
- **Letting go of a text** takes 25 ms for the table of 1 MiB on our own window and 50 on egui, the test's own tree of it
  included, once, on the drawing thread. That is over a frame, and is left so.
- **The system's own library for Linux,** measured in a copy with its adapter in the test's place: an update of 512 nodes takes
  2 to 4 ms, and at worst 59 in the table of 1 MiB and 115 at 3 MiB, once each, as its own table of nodes grows. It
  was 438 while the parts had no role, since it sees through those and compares all that is in one with each other.
- **Until a tool knows all:** 1.3 s for the table of 1 MiB, 1 for short lines, 5.1 for the table of 3 MiB. Until then it reads
  that more follows.
- **A word that streams** into 200 turns takes 71 µs in the median on egui and 99 on our own window. It was 359 and 389
  for a while, as a tool's pass went over every row after each word; it starts at the first row that can have moved now, and
  the test holds 200 turns to four times what 2 take.

**Which run proves a limit:** the one on a person's machine, this laptop here. Where `CI` is set each limit is twice as long
(`contract::time_limit`), and guards against growth alone.

## What was built

- `native/native-markdown` names no toolkit: the blocks of a message, read again only where they changed; a
  conversation of messages; a selection over it; and the commands a person can give (N7).
- `native/native-components`, on egui: theme, fonts, buttons, the window, and the transcript, which lays out, draws,
  selects, copies, and tells accessibility tools.
- `mikoshi/native-demo`, since renamed `mikoshi/mikoshi-preview` and now the client's own screen on a made-up service: one window to look at and measure.

## Check 1: what is highlighted is what is copied

`cargo test -p native-components --test it copying::`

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

`mise run measure-demo -- 2`, a release build, on Intel(R) Arc(tm) Graphics (MTL), Vulkan, Mesa 26.3.1. Each frame counts the processor time of the whole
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
`native/native-egui/src/`.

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
- **An inert field, told not to act and not to scroll** (`frame.rs`, `edit`). egui offers both
  settings, and can't know what our dialogs make inert.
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
