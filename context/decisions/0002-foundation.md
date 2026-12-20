# 0002: Our own client SDK, in layers, on egui

Proposed on 2026-12-19 by the lead session. `architect-reviewer` challenges it before it is final.

Native clients are built on a client SDK of our own. Its components, theme, text handling, and platform
shells are ours, in crates with stated boundaries, and egui is the toolkit beneath them. The full Mikoshi
client is built on it, and tests this decision.

## What was asked

The foundation is for a platform of standardized clients that carry our own opinions, and control counts
for more than components ready-made ([milestones](../milestones.md)). Small size and speed count, and
Android counts heavily. Four samples were built to [one spec](../../bakeoff/README.md), and an independent
agent used each one and tried to prove its claims wrong.

| | GPUI | egui | Iced | Our own, on `masonry_core` |
|---|---|---|---|---|
| Gates | Pass, partly: part of a table can't be selected from within a cell, and no key reaches an answer's link | Pass | Pass, on an unreleased commit and four git sources | Pass, but draws nothing on Windows 11 without a graphics driver |
| Lines that name what's beneath | 1,342 | 1,500 | 3,569 | 4,558, without the tree and list |
| Binary | 54 MB | 19 MB | 17 MB | 20 MB |
| Processor time a frame, 200 earlier messages | 2.5 ms | 7.3 ms, or 1.5 with a prototype | 1.2 ms | 1.2 ms |
| Memory on Intel, first launch | about 165 MiB | 72 MB | 61 MB | 244 MB, then 82 |
| Android | No backend | [Runs, with 475 lines of ours](../../bakeoff/egui-android/README.md) | Not claimed | Not tried; the same typing gap |
| Accessibility tree | Yes | Yes | None | Yes |
| Faults the check found | 3 | 10, in two rounds | 7 | 2 that matter, unfixed |

## Why egui

- **It leaves the decisions to us at the lowest cost.** Each gap the sample met was closed through the
  public API, in our own modules, with no fork. GPUI's table limit needs a patch or a table of our own.
- **It's the only one shown to run on all five targets that matter so far:** it drew on Linux, macOS, and
  Windows in CI, and runs on Android. iOS is untried.
- **It costs about a quarter of the code of our own toolkit for the same parts**
  ([client-sdk](../client-sdk.md)), and the full client has to be finished to prove anything.
- **Speed doesn't decide it.** All four stay within a 60 Hz frame in an ordinary conversation. GPUI and our
  own are flat with length, and egui needs a module for that.

## Why not the others

- **GPUI** gives the most ready-made, which is what counts least here. What it gives is also what we can't
  change, its data types reach into ours, and it has no Android backend.
- **Iced** is the fastest and leaves as much to us. It needs more than twice the code, an unreleased commit,
  and a tree for accessibility. Its focus has no owner, so we would own that too.
- **Our own toolkit** gives the most control, and its tree decides order, where egui's drawing does. It costs
  about four times the code, ties every component to a young crate that pins its neighbors, and crashes
  Windows' software adapter. egui drew on that same adapter.

## The shape

1. **State and logic name no toolkit** (N2), as the egui sample's model shows.
2. **Components are ours, and apps use them** for every control. Views still hold egui's `Ui`: hiding it
   would mean wrapping all of egui. So N1 holds, and view code is written against egui.
3. **Modules that are worth their own crates:** Markdown, which names no toolkit and starts from
   `bakeoff/own`; text selection over our own paragraphs; keyboard and composing text; each platform's
   shell. N6 governs them.
4. **A crate is made when a slice of the client needs it,** and not before.

## What we accept

- **Order comes from drawing.** Focus, Tab, and identity follow it, one press can reach several widgets,
  and the compiler sees none of it. This caused most of the sample's ten faults. Modules contain it and
  can't remove it.
- **Breaking releases every 6 to 10 weeks.** Components and modules take the change once for every app.
- **Leaving egui later rewrites the components and the views.** State, logic, Markdown, and the
  behavior the tests describe would stay.
- **Text input on phones is ours to write,** and selection by touch is the largest part left.
- **Skipping what's off screen** must keep the accessibility tree and Tab whole. The prototype doesn't.

## What holds it together

Every component has tests for these, since each was a fault in at least one sample:

- Enter, Space, Escape, and Tab both ways, on every control. One press acts once, on one control.
- Enter in one place never acts in another, above all with a draft waiting.
- Focus is never on something hidden or gone, and always somewhere.
- Text being composed is never lost, and the key that accepts it does nothing more.
- Copied text equals the highlight, for random drags.
- Reaching the end resumes following.
- Widths between the breakpoints, not only at them.

## What would change it

Return to this record if any of these happens, with `masonry_core` first in line:

- A fault in focus, selection, or text can't be fixed without a fork of egui.
- The selection and Markdown module, the first built, can't pass the tests above while staying under 4 ms
  a frame at 200 messages with its accessibility tree whole.
- Typing fails on a real Android phone in a way our shell can't fix.
- Two upgrades of egui in a row each cost more than the slice being built at the time.

## Not settled

No one has used any sample with a real screen reader, on a real phone, or on a person's Mac or Windows
machine. The client's size is an estimate. Audio, video, and PDF (parity I4, I5) need their own search on
any of the four.
