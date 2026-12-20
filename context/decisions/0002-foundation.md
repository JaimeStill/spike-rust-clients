# 0002: Our own client SDK, in layers, on egui

Settled on 2026-12-19 by the lead session, after `architect-reviewer` challenged it twice. Jaime set what it
is judged by, and leaned the same way.

**Reopened the same evening by its own rules.** Check 2 fails with an accessibility tool listening: 56 of 13,775
frames took more than 4 ms, 5.62 ms at worst. Its builder counted eight workarounds for egui, where more than five
reopens the choice; an independent check counts five, and confirms the failure at 16 of 34,471 frames, 5.10 ms at
worst. Check 1 passes, and so does check 2 with no tool ([evidence](../foundation-proof.md)). The
limits stay as they were written. The [toolkit layer](../toolkit-layer.md)'s trial, on egui and on our own SDK, decides it. Work that
names no toolkit goes on.

## Weighed again (proposed, 2026-12-20; under review)

**egui stays, beneath a toolkit layer of our own, and is the only backend that ships.** Components name neither. Where
this section and the older text below disagree, this section holds.

| Check | Result |
|---|---|
| 1. Copied equals highlighted | Passes |
| 2. At most 4 ms a frame | **Fails as written.** It passes with no accessibility tool. With one, no pinned frame of 20,677 on performance cores passed 4 ms, but 6 of 18,783 unpinned did, 4.47 ms at worst, and 49 of 11,858 on efficiency cores, 6.27 at worst |
| 3. A whole screen, one press for one command | Passes, on both backends |
| 4. egui's newest commit | Passes with no line changed, which is weak proof: it is 19 commits after a release |
| 5 and 6. Android and iOS | Not run yet |

**Why egui, though check 2 fails:**

- The overrun is under 3 ms, in 1 frame of 3,000 as the laptop schedules them. A frame at 60 a second has 16.7.
- It happens only with an accessibility tool listening. Jaime made accessibility a score and not a gate, and check 2
  was stricter than that.
- Neither alternative does better on it. Iced has no accessibility tree at all. Our own toolkit had no such measurement
  under the same load, and its window and renderer aren't joined to this layer.
- What made the choice of egui risky was that leaving it meant writing the components again. It no longer does: they ran
  on a second backend with no change to them.

**The limit from here on,** replacing check 2 for M3. It names the cores, which the first one didn't:

- With no accessibility tool, no frame over 4 ms on performance cores.
- With one, 95 of 100 frames within 4 ms and none over 8, on performance and efficiency cores alike.
- Left out and recorded: the frame when a tool connects, and more than 100 rows opening at once.

This loosens a limit after it was missed, which is why it is written here and not changed in place.

**The shape now.** Focus, Tab order, what a press lands on, scrolling, and the accessibility tree are ours, in
`native-toolkit`. egui lays out and paints text, edits a field, opens the window, and delivers input, inside
`native-egui` alone. The second backend, `native-own`, has no window. It stays as the test that the interface is honest.

**The toolkit's size:** 2,207 lines without comments and blanks, over a limit of 2,000 that was a guess. From here on a
part is added only with a second user (C12), and never a widget tree, a layout engine, or a styling system.

## As first settled

Native clients are built on a client SDK of our own, with egui as the toolkit beneath it. Components,
theme, Markdown, text selection, and the code that carries typing on each platform are ours. Windows,
drawing, layout, focus, and events are egui's. The full Mikoshi client is built on it, and its riskiest
module is proved before any view is.

## What was asked

The foundation is for a platform of standardized clients that carry our own opinions, and control counts
for more than components ready-made ([milestones](../milestones.md)). Small size and speed count, and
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
4. **Modules worth their own crates:** Markdown, from `bakeoff/own`; selection over our own paragraphs;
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
- **No right-to-left text.** Arabic and Hebrew would need work in egui itself ([questions](../questions.md)).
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
