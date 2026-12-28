# 0002: Our own client SDK, in layers, on egui

Settled on 2026-12-19 by the lead session, after `architect-reviewer` challenged it twice. Jaime set what it
is judged by, and leaned the same way.

**Reopened the same evening by its own rules.** Check 2 fails with an accessibility tool listening: 56 of 13,775
frames took more than 4 ms, 5.62 ms at worst. Its builder counted eight workarounds for egui, where more than five
reopens the choice; an independent check counts five, and confirms the failure at 16 of 34,471 frames, 5.10 ms at
worst. Check 1 passes, and so does check 2 with no tool ([evidence](../foundation-proof.md)). The
limits stay as they were written. The [toolkit layer](../toolkit-layer.md)'s trial, on egui and on our own SDK, decides it. Work that
names no toolkit goes on.

## Settled again, 2026-12-20

**egui stays, beneath a toolkit layer of our own, and is the only backend that ships.** Settled by the lead after
`architect-reviewer` sent the first draft back and then accepted the code and the choice, with checks 1 to 4 run and
check 3 confirmed by use. Jaime accepted the limits below. Checks 5 and 6 pass, and went to Jaime with a recommendation: keep both phones in
scope on egui, with iOS text composition and a test on a real device as the open risks, before any phone screens.

| Check | Result |
|---|---|
| 1. Copied equals highlighted | Passes |
| 2. Speed | **Not all met**, below. A miss is work for our own code, by the rule below, and none lies in egui |
| 3. A whole screen, one press for one command | Passes on both backends, and by hand in the real window: every control tried sent one command, the same by key and by click |
| 4. egui's newest commit | Passes with no line changed, which is weak proof: it is 19 commits after a release |
| 5. Android: selection by touch, at most 600 lines | **Passes,** in 251 lines, on CI's emulator (run 50682634304): a long press and both handles, and Copy puts exactly what is selected on Android's clipboard. [Evidence](../../bakeoff/egui-android/README.md) |
| 6. iOS: opens, draws, and takes typed text, at most 800 lines | **Passes,** in 234 lines, on CI's iPhone simulator (run 50685649466): the app reads back what was typed. eframe's own UIKit path does it, with no shell of ours. Text composition is missing in winit 0.30 on iOS, so Chinese and Japanese input, dictation, and suggestions wait on a `UITextInput` of ours or winit 0.31. [Evidence](../../bakeoff/egui-ios/README.md) |

**Check 2, on the whole screen, at `1510ef5`,** with 200 earlier answers, two runs each, pinned. Performance cores are
0 to 11, efficiency cores 12 to 19. [The table and its commands](../foundation-proof.md).

| Limit | Performance cores | Efficiency cores |
|---|---|---|
| No tool: no frame over 4 ms | **Missed** by 2 frames of some 20,000: 4.11 and 4.08 ms | **Missed** by 15 frames, 5.59 ms at worst, most of them as 5,000 rows open |
| A tool listening: 99 of 100 within 4 ms, none over 8, on the dialog and the drawer | Met: 3.46 ms at worst. It was 54 | Met: 5.01 ms at worst, 19 of 5,764 over 4. It was 90 |
| The same, while an answer streams and the view scrolls | Met: 3.82 ms at worst | **Not measured on a fair screen,** below |
| A tool connects: one frame, at most 50 ms | Met: 32 ms | At the limit: 50.0 and 44.1 ms |
| 5,000 rows open with a tool: the drawing thread within 16.7 ms | Met: 13.1 ms | **Missed:** 26.7 ms. Other threads take up to 505 ms in one frame, in AccessKit's adapter for Linux |

**The streaming scene was unfair.** With 200 earlier answers, the test screen shows 200 "Save answer" buttons in the
view's toolbar, which fill the pane and hide the answer that streams, and cost 0.8 to 1.3 ms a frame. With them taken
out, a median frame takes 1.1 ms on performance cores and 1.8 on efficiency cores. The web client keeps those answers in
a dialog, and the native client will too, so no person sees this screen. The counts over 4 ms on a fair screen are
measured again after M3's first slice.

**Each miss has a date:** M3's first slice replaces the test screen, whose page was then built four times a frame, and is
measured again against these limits. What still misses at the end of M3 goes to Jaime with the measurements, split into
the page, the drawing, telling the tool, and egui. The limits aren't loosened again.

### Check 2 measured again, 2026-12-26, at the end of M3

At `df35be95`, by M2's own bench, on the same laptop and graphics card, with 200 earlier answers, two runs on each kind of core, in
the lane where nothing else of ours runs. **It is `mikoshi-preview`,** the client's own screen on made-up data in a window
of its own: what `mikoshi-app`'s network and files take isn't in it. Commands: `mise run measure-demo -- 1 screen 0-11`, and
with `12-19`. Milliseconds of the whole process unless it says drawing; M2's are of `1510ef5`, above.

| Limit | Performance cores: M2 | M3 | Efficiency cores: M2 | M3 |
|---|---|---|---|---|
| No tool: no frame over 4 | 2 over, 4.11 at worst | **Met:** none of 8,866, 3.63 at worst | 15 over, 5.59 at worst | **Missed:** 10 of 8,851, 5.45 at worst; 8 of them as 5,000 rows open |
| A tool listening, the dialog and the drawer: 99 of 100 within 4, none over 8 | 3.46 at worst | **Missed:** 669 of 5,764 over 4, 649 over 8, 30.9 at worst | 5.01 at worst | **Missed:** 858 of 5,764 over 4, 848 over 8, 51.7 at worst |
| The same, while an answer streams | 3.82 at worst | **Met:** none of 970 over 4, 3.04 at worst | not on a fair screen | **Met, just:** 9 of 970 over 4, 4.61 at worst |
| The same, while the view scrolls | 3.75 at worst | **Met:** none of 915 over 4, 3.53 at worst | not on a fair screen | **Missed:** 20 of 910 over 4, 5.12 at worst |
| A tool connects: one frame, at most 50 | 32 | 14.5 at worst, but 18 frames in a row over 8 | 50.0 and 44.1 | 19.1 at worst, but 19 in a row over 8 |
| 5,000 rows open with a tool: the drawing thread within 16.7 | 13.1 | **Met, thinly:** 13.4 in both, and 17.7 once in the run without the line below | 26.7 | **Missed:** 22.3 and 23.4. The process takes up to 99, where it was 505 |

The answers' "Save answer" buttons are in a dialog now, so the screen that streams is the fair one. Low-power cores weren't
measured. The table leaves out a page of 100 items and the conversation again, which these limits don't name. They miss them too: with no tool up to
5.1 on performance cores and 7.3 on efficiency cores, and with a tool 29.4 and 52.6 (`items` and `back`).

**Where the time goes:**

- **The dialog and the drawer: telling the tool, and it is M2's stall again.** What a dialog covers has been hidden from a tool since
  `40b3ae31` (2026-12-21), which undid what [the toolkit's page](../toolkit-layer.md#what-an-accessibility-tool-is-told-of)
  chose the day before for this very cost, and that page said otherwise until 2026-12-26. Our own part tells of a few nodes, but AccessKit's adapter for
  Linux then takes each node beneath away, and puts it back. With that one line out and all else the same, on performance cores, one
  run: 2.9 at worst for the dialog and 3.4 for the drawer, none over 4. In exchange a tool could again walk out of the dialog.
- **5,000 rows opening, on efficiency cores,** split by a clock around each step: of 21 to 22 on the drawing thread, the page's drawing takes 10, what comes
  before it 1.3, our telling of 5,002 nodes 1.5, and all after that, egui's end of the frame and the adapter, 8 to 9. Closing takes 12 to 17, of which ours is under 2.
- **A tool that comes** is told in shares now, some 560 nodes a frame. Ours is 1.3 of each frame, on efficiency cores, the drawing
  thread 4 to 8, and the adapter's other threads the rest.
- Scrolling with a tool, and the single frames with none, weren't split.

**A tree of long names as its width moves,** which since `a7fa9df6` may lay a row out up to eight times more. The docked pane is
320 wide where the window has room and nothing on it can be dragged, so this is the drawer, as wide as its window, on 5,000 contexts
of 6 to 19 words, 240 frames with a new width in each, `c4530ff4` beside `df35be95` by turns, by a test that isn't kept, with no graphics card. **No
difference:** the page takes 9.1 and 8.8 in the median on performance cores, five turns each, and 14.0 and 14.3 on efficiency cores.
After one change of width it takes 159 frames and some 640 ms of work until each row is measured again, in both. How many of the
rows were laid out more than twice wasn't counted. The 9 to 14 a frame aren't new, and are over 4.

**Why egui, though check 2 isn't all met:**

- The overrun is under 3 ms, and a frame at 60 a second has 16.7. It counts against egui's score all the same: check 2
  named the accessibility tree on purpose, after accessibility had become a score.
- **Iced doesn't do better:** it has no accessibility tree. Its last release is still 0.14.0, of 2025-12-07, its
  development version still needs forks from git, and its accessibility work is an open draft. `masonry_core` is still
  at 0.5.0. Both were looked up on 2026-12-20, and nothing released since changes the answer.
- **The live alternative is our own backend, finished.** `native-headless` (`native-own` until 2026-12-24) runs the same
  components, without a window or a renderer. Nothing measured says that it would be slower. It would add a window, a
  renderer, input methods, and five platforms to what we own, and no fault met so far asks for that.
- What made egui risky was that leaving it meant writing the components again. It no longer does: they ran on a second
  backend unchanged.
- **Faults in egui that we work around: four, and one borderline,** counted in the code by the reviewer. More than five
  would reopen the choice ([the list](../foundation-proof.md)).

**The limits from here on.** The lead set them after the measurements above, and they loosen check 2, so they are a
new limit and not a pass. Jaime accepted them on 2026-12-20: what is sought is the best foundation to build from, and
speed is worked on as we learn. Processor time of the whole process for
each frame, on the whole screen, pinned to performance cores and again to efficiency cores:

- With no accessibility tool, no frame over 4 ms.
- With one listening, 99 of 100 within 4 ms and none over 8, which is one frame at 120 a second.
- When a tool connects, one frame of at most 50 ms.
- When up to 5,000 rows open with a tool listening, at most 16.7 ms on the thread that draws.
- Low-power cores are measured and recorded, without a limit.

A miss is first worked on in our own modules: what they allocate, and what they do in each frame. It reopens the choice
when the cause lies in egui and we can't mend it from outside.

**The shape now.** Focus, Tab order, what a press lands on, scrolling, and the accessibility tree are ours, in
`native-toolkit`. egui lays out and paints text, edits a field, opens the window, and delivers input, inside
`native-egui` alone. This reverses the reason given below for leaving focus and events to egui: the proof's faults were
mostly there, and owning them took about 2,200 lines and not the thousands the study guessed for a whole toolkit.

It replaces these parts of the older text: what egui owns in the first paragraph; items 2 and 5 of "The shape", since N6
now holds for egui too; and of "What we accept", that order comes from drawing, that egui copies text that isn't
highlighted, and that leaving it rewrites the components.

**`native-headless` is frozen:** no window and no renderer. It is kept until check 5 says whether phones need its text
field, and dropped at the end of M3 if by then it has caught nothing that egui's run didn't.

**What keeps the toolkit small.** It has 2,207 lines without comments and blanks, over a limit of 2,000 that was a guess
and couldn't tell growth that pays from growth that doesn't. These replace it:

- It depends on `accesskit` and the router alone, and CI checks that.
- A part enters with two users named, or is listed with its one user and a date.
- Layout is a function from a declaration and a width to rectangles, by CSS's rules ([0014](0014-layout.md)), and what it
  can't know it asks by key. The declaration is data and goes with the frame. There is no tree of widgets that is kept, and no
  styling system: a part has no color, no font but its text's, and takes nothing from the part around it. (Until 2026-12-24:
  functions from rectangles to rectangles, and no protocol for measuring.)
- A new public trait, or a new method on `Backend`, needs a line here. There are five and 13.
- At 3,000 lines it is reviewed whole.

## As first settled

Native clients are built on a client SDK of our own, with egui as the toolkit beneath it. Components,
theme, Markdown, text selection, and the code that carries typing on each platform are ours. Windows,
drawing, layout, focus, and events are egui's. The full Mikoshi client is built on it, and its riskiest
module is proved before any view is.

## What was asked

The foundation is for a platform of standardized clients that carry our own opinions, and control counts
for more than components ready-made ([milestones](../../context/milestones.md)). Small size and speed count, and
Android counts heavily. Four samples were built to [one spec](../../bakeoff/README.md), the last to part of
it, and an independent agent used each one and tried to prove its claims wrong.

| | GPUI | egui | Iced | Our own, on `masonry_core` |
|---|---|---|---|---|
| Gates | Partly: a drag from a table cell can't leave it, no key reaches an answer's link, and Hangul's Enter also sends | Pass, with our own fixes | Pass, with our own fixes, on an unreleased commit and four git sources | Pass, but won't run on Windows 11 24H2 without a graphics driver |
| Our lines that name what's beneath, whole sample | 1,342 | 1,500 | 3,569 | Not built |
| The same, for the answer, field, and dialog alone | Not counted | about 1,100, Markdown included | Not counted | about 4,560 |
| Binary | 54 MB | 19 MB | 17 MB | 20 MB |
| Processor time a frame, 200 earlier answers, a message each | 2.5 ms | 7.3 ms, or 1.5 with a prototype | 1.2 ms | 1.2 ms |
| The same, as one message | 104 to 117 ms, an upper bound | 8.6 ms, or 2.8 | 1.2 ms | 1.2 ms |
| Memory on Intel, first launch | 169 to 173 MiB while streaming | 72 MB, then 64 | 61 MB | 240 MB, then 82 |
| Drawn in CI, offscreen | Not tested | Linux, macOS, Windows | Not tested | macOS; crashed on Windows, and skipped on Linux for want of a driver |
| Android | No backend | [Emulator, with 475 lines of ours](../../bakeoff/egui-android/README.md) | Not claimed, not tested | Not tested |
| Accessibility tree | Yes | Yes | None | Yes |
| Right-to-left text | Not checked | **None** | Not checked | In Parley, not tested |

Fault counts aren't compared, because the checks differed in depth and grew as they went.

## Why egui

- **It gives the control asked for at the lowest cost.** The sample closed the gaps it met in our own
  modules, through the public API and with no fork. For the same parts, our own toolkit took about four
  times the code. For a whole foundation the [study](../client-sdk.md) guesses 6,000 to 10,000 lines
  against 14,000 to 24,000.
- **It's shown to work in the most places.** It draws on the three desktops, on the very Windows adapter that
  crashes our own sample, and takes typed text on an Android emulator. The typing gap there is winit's, so it
  sets egui apart from GPUI, and not clearly from the others.
- **It can be taken back early.** The core crates, Markdown, and what the tests describe carry over to any of
  the four. That holds only while there are few views, which is why the proof below comes first.

## Why not the others

- **GPUI** gives the most ready-made, which counts least here. What it gives is also what we can't change, its
  types reach into our data, and it has no Android backend.
- **Iced** keeps a tree of widgets, is flat with length, and has the smallest binary. It would be the closest rival, but
  it needs an unreleased commit and four git sources, has no accessibility tree (400 to 700 lines of ours,
  *estimate*, plus a change in Iced for text fields), and no owner of focus.
- **Our own toolkit** gives the most control: its tree decides order, where egui's drawing does. Today it rests
  on a core with two releases that pins its neighbors, which every component is tied to.

**Cost is partly a reason of schedule, and this says so.** A toolkit of our own is paid for once, and egui's
limits are paid for in every client's views. With the study's guesses the difference is some 8,000 to 14,000
lines, so several clients could repay it. We choose egui because nothing here shows yet that we would hold
focus, text, and five platforms better than it does, and our own sample had focus faults of its own.

## The shape

1. **State and logic name no toolkit** (N2).
2. **Views hold egui's `Ui`, and no panels.** A page component of ours owns the regions, their drawing order,
   the Tab order, and the filter for repeated keys, since the sample's fixes for order sat in its screen and
   root, not in its components.
3. **Input becomes commands** (N7; Jaime, 2026-12-19, after this was settled). Controls declare the command they
   send, and the page component's router turns a key, with where focus is, into at most one command. This
   takes activation and shortcuts away from drawing order. Focus and Tab order still need the page component.
4. **Modules worth their own crates:** Markdown, from [`bakeoff/own`](https://github.com/JaimeStill/spike-rust-clients/tree/bakeoff-samples/bakeoff/own); selection over our own paragraphs;
   keyboard and composing text; each platform's shell. A crate is made when it's needed.
5. **N6 holds for those, and not for egui.** Jaime wanted each community crate behind an interface of ours.
   egui is window, drawing, text, focus, and accessibility in one, and can't be swapped a piece at a time.
   That is what this choice gives up, and STANDARDS.md records it against N6.

## What we accept

- **Order comes from drawing.** Three of the sample's faults came from it, and the compiler sees none of it.
  That modules and the page component contain it is a hope until the proof and the first slices show it.
- **A breaking release every 6 to 13 weeks,** five since March, which `egui_extras` and `egui_ltreeview` must
  follow too. The tree widget is one of the first to replace with our own.
- **One maintainer writes most of egui,** sponsored by Rerun, whose product is built on it.
- **No right-to-left text.** Arabic and Hebrew would need work in egui itself ([questions](../../context/questions.md)).
- **egui copies text that isn't highlighted** in one case. The sample's workaround reads its paint list. Our own
  selection module replaces it.
- **Leaving egui later rewrites the components and the views.**
- **Text input on phones is ours to write,** and selection by touch is the largest part left.

## The proof, before any view

Beside M2, which names no toolkit, build the Markdown and selection module and the page component, and show:

1. A streaming answer, with selection by our own code, copies exactly what is highlighted in 1,500 random
   drags, line breaks included, also from text that has scrolled out of view.
2. At most 4 ms of processor time a frame on the laptop's Intel GPU with 200 earlier answers, in both shapes,
   with every block in the accessibility tree and every link reachable by Tab, and right after a change of
   width, font size, and theme.
3. On a whole screen: Tab follows a declared order, and one press sends exactly one command, the same one a
   click on that control sends, for every control. Tests read the commands sent.
4. The egui sample ported to egui's newest development commit, changing at most a tenth of the lines that
   name egui, with every test passing.
5. On the Android emulator, selection by touch with handles and a copy menu, in at most 600 lines.
6. The sample opens, draws, and takes plain typed text on the iOS simulator, in at most 800 lines of ours.

**If 1, 2, 3, or 4 fails, the choice is reopened** before M3, with Iced and `masonry_core` weighed again on
what has been released by then. If 5 or 6 fails, the cost goes to Jaime with a recommendation, since phones
are wanted and don't block completion ([0001](0001-scope-and-licensing.md)).

## What reopens it later

- **Focus and order:** the verifier counts the faults of this kind that our tests missed, in each slice. If the
  second slice has more than the first, or any slice after the first has more than two.
- **Workarounds:** more than five for faults in egui at once, or one that changes what a person can do.
  Copying nothing after a plain click is one already, and check 1 has to remove it.
- **Upgrades:** the one M3 plans takes more than a tenth of the tokens of the slice before it.
- **A fork** of egui, for any reason.

## What every component and screen is tested for

Each was a fault in at least one sample:

- Enter, Space, Escape, and Tab both ways, on every control. One press acts once, on one control.
- Enter in one place never acts in another, above all with a draft waiting.
- Focus is never on something hidden or gone, and always somewhere.
- Text being composed is never lost, and the key that accepts it does nothing more, in a later frame too.
- Copied text equals the highlight.
- Reaching the end resumes following.
- Widths between the breakpoints, not only at them.

## Not settled

No one has used a sample with a real screen reader, on a phone, or on a person's Mac or Windows machine, or
measured its energy or frame time on arm. No sample touched images, dropped files, popovers, selects, changing
type size while running, live announcements, or several windows. Audio, video, and PDF (parity I4, I5) need
their own search on any of the four. The licenses of Android's Maven packages are unchecked.
