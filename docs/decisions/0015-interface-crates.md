# 0015: The interface's crates

**Status:** the direction and the order are Jaime's (2026-12-24). The domains are a proposal until the two probes below
have held, and this page is set right by what they show.

## Decided

- The interface has pillars as distinct in purpose and API as the web's: what a page is, how it looks, what happens.
- What has to be remembered graduates too. The toolkit is a place on the way, where a pattern stays until its domain is
  clear, and it empties.
- This comes before checkpoint 8's screens, as checkpoints A to C ([milestones](../../context/milestones.md)). So the
  crates graduate before the "two users and a few iterations" that [layers](../layers.md) asks for, by Jaime's decision.
- "Every element of the architecture, no matter what level of size or complexity, operates on the principle of private,
  closed loop systems with public interfaces that define integration points" (Jaime).

A study compared the web's specifications with our code, and its review broke the study's first form: one value for what
a part is and how it looks would have been a second owner of the order, which the state owns (C14). So the two are apart.

## The crates

| Crate | Owns | Keeps |
|---|---|---|
| `native-interface`, layer 1 | The document: parts, grouping, order, layers, meaning, keys. The state declares it as plain data (issue 68) | Nothing |
| `native-surface` | What a backend provides: geometry, text, paths, pictures, input and events | Nothing |
| `native-design` | Theme, glyphs and layout. It styles parts by their ids, and alone names `taffy` | Nothing |
| `native-interaction` | Focus, pointer, scrolling, the typing run, hints, open layers | Where the person is, as its only owner |
| `native-frame` | The order within one window's frame: event, page, command, show, tell. A backend calls it; it has no loop | The page, while no command ran |
| `native-lifecycle`, layer 2 | Starting in layers, stopping in reverse, the single instance, the inbox for orders. Built (pull request 182) | The claim, for the process's life |
| `native-components` | Components, made from the above | A component's own state |

Telling an accessibility tool and windowed lists are domains of their own, and graduate once they are closed. Files,
picking, addresses and the budget have no clear domain yet, and travel with the surface.

## Rules

- The state is the one owner of order and of which controls there are. Design never makes a control.
- The document holds no pixels, no closures and no window widths, so that a tool, a test or another host can read it.
- An exception to one order for eye and ear has a name: a group that is one node, a detour.
- Interaction never calls the app, and uses the surface only when it is handed it to show.
- `native-frame` imports no key, kind, role or rectangle, and never asks what an event means. Components and state may
  not depend on it, which `deny.toml` holds.
- A thread is a property that a subsystem states. Windows take turns on the main thread, since winit wants its loop there
  on every system. A window's values aren't `Send`, on purpose.
- Starting and stopping is one contract, and commands and events another. No trait holds both.
- A second window, a surface that a program draws itself, a browser and a device are doors kept open, and no work (C12).

## The order

Main works after each step, and a move is apart from a change.

1. What is under way lands. The layout trial waits on its branch for step 4.
2. **First probe:** the toolkit's fields, 47 of them, become closed types where they stand, with private fields. The
   toolkit's contract passes unedited.
3. **Second probe:** a window's frame is a function over those types' public methods alone.
4. `native-surface`, `native-interface` and `native-design` move out, the last with the layout.
5. The state declares groups and what is said; the decision card comes first, by the tests below.
6. `native-interaction` and `native-frame` move out, and the toolkit is gone.

**If a probe fails, the domains are drawn wrong,** and they are redrawn before any crate moves.

The decision card, written so, must pass each of these:

| Test | It fails when |
|---|---|
| It is declared without a window | Its document needs a backend, or differs from the old one in any state of the preview |
| The order is the same | The preview's and the state's tests of order had to be changed |
| A large call stays cheap | 1 MiB of arguments takes a frame well over 0.6 ms, or is copied |
| The borrow holds | It needs a new `RefCell` beside the transcript's own state |
| Scrolling is the same | The tests of coming into view had to be changed |
| A fault is seen | Two parts swapped, or one left out, pass every test |
| It is shorter | It takes more lines than what it replaces, the layer counted apart |

## Known limits

- By reading eframe 0.38.1, a second window gets no accessibility tree: only the first is given an adapter. It would fail
  N4. A window of our own beside eframe's is untried, and matters once a program needs two.
- A part that ignores the deadline it is handed still holds up a program's end.
