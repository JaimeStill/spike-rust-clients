# 0015: The interface's crates

**Status:** the direction and the order of steps 1 to 4 are Jaime's (2026-12-24); what steps 5 and 6 gained after
checkpoint A is the lead's. The probes below held the same day: the types, the frame over `Interaction`, and the lead's cut between
`native-interaction` and `native-view`. Steps 1 to 5 are built, and `native-toolkit` is gone
([journal](../../context/journal/2026-12-24-m3-interaction.md)). Step 6 is
built as revised below (pull requests 208, 209 and 211); the card's move to the state and `Page`'s four functions as data
are left, by their reasons there (issue 207).

## Decided

- The interface has pillars as distinct in purpose and API as the web's: what a page is, how it looks, what happens.
- What has to be remembered graduates too. The toolkit is a place on the way, where a pattern stays until its domain is
  clear, and it empties.
- This comes before checkpoint 8's screens, as checkpoints A to C ([milestones](../../context/milestones.md)). So the
  crates graduate before the "two users and a few iterations" that [layers](../layers.md) asks for, by Jaime's decision.
- "Every element of the architecture, no matter what level of size or complexity, operates on the principle of private,
  closed loop systems with public interfaces that define integration points" (Jaime).

A study compared the web's specifications with our code, and its review broke the study's first form: one value for what
a part is and how it looks would have been a second owner of the order, which the state owns (C14). So the two are
apart.

## The crates

| Crate | Layer | Owns | Keeps |
|---|--:|---|---|
| `native-interface` | 1 | The document: parts, grouping, order, layers, meaning, keys. `native-controls` becomes it, so keys and a control as plain data keep one owner. The state declares the document as plain data (issue 68) | Nothing |
| `native-lifecycle` | 2 | Starting in layers, stopping in reverse, the single instance, the inbox for orders. Built (pull request 182) | The claim, for the process's life |
| `native-surface` | 5, lowest | What a backend provides: geometry, text, paths, pictures, input and events | Nothing |
| `native-design` | 5, on the surface | Theme, glyphs and layout. It styles parts by their ids, and alone names `taffy` | Nothing |
| `native-interaction` | 5, on the interface, and the surface's plain data: input, events, geometry | The rules of where a person is and what an event means: focus, pointer, scrolling, the typing run, which hint is due, the open list, which lists are stops (`Ends`), what a tool is told. It draws nothing, and names no `Backend` (`rules_names.py`) | Where the person is, as its only owner; the last frame as it was shown |
| `native-view` (a working name) | 5, on interaction and the surface | What a component shows itself with: `Ui`, the list that lays out only what shows and has every step of showing its rows, among them that what the focus goes to comes into view, how an open list and a hint look; the budget's type | The rows of the one open list as laid out, and how far it is scrolled; where the focus's control stood last in a list; the budget's measure |
| `native-frame` | 5, on the view | The order within one window's frame: event, page, command, show, tell. A backend calls it; it has no loop | The page, while no command ran; the budget's value |
| `native-contract` | 5, on the frame | The rules that every page and backend must pass; for tests, and for `native-headless`, the window that runs them | Nothing |
| `native-components` | 7 | Components, made from the above, and `Body`, what scrolls as one row | A component's own state |

Files, picking and addresses have no clear domain yet, and travel with the surface. The budget is no part of the
surface: nothing in `Backend` provides or reads it, and a backend's window only passes on the one it is given, by
`set_budget` (checkpoint B's first probe, 2026-12-24, whose journal comes with its slice). The frame owns its value and
alone begins it. Its type lives with what spends it, the view, since `Ui` lends it to components and `List` counts by it: a
component is handed `Left`, which can only become less. The interaction doesn't name it, since it asks a clock (C21).

**What checkpoint A drew otherwise** (2026-12-24; journals of [the types](../../context/journal/2026-12-24-m3-closed.md)
and [the frame](../../context/journal/2026-12-24-m3-frame.md)). The open list is no part of the focus: it is open only
while the stay it began in goes on. Where things were shown, which fields showed and how much room a list had are one
value, a frame as it was shown, and the next one takes its place whole. The lead proposes, from the frame's last review,
that the interaction and what draws for it part: together they are a state machine with a drawing kit, of about 5,400
lines. The frame's journal holds the case against: each needs the other's inside, and a list could be laid out twice.

**What the moves settled** (2026-12-24). `Page`, `Used` and `Take` are names for the document's with `Files` in them. They
stand in `native-interaction`, the lowest crate that has both, and the view lets them through, as the frame does `Effect`: so a component, a
screen and a backend never name the interaction, which `deny.toml` holds. Three doors in the interaction, the view and the frame
are for the contract alone, behind the feature `contract`: only `native-contract` may turn it on, through `native-frame` and
`native-view`, which `deps.sh` holds. Features unify, so a build that includes the contract, as a test's does, has the doors open for
every crate in it: there only review keeps others out.

## Rules

- The state is the one owner of order and of which controls there are. Design never makes a control.
- The document holds no pixels, no closures and no window widths, so that a tool, a test or another host can read it.
- An exception to one order for eye and ear has a name: a group that is one node, a detour.
- Interaction never calls the app, and hands back what a tool is told and whether another frame is wanted, for the
  frame to do. The one exception to C21 is the view: it is handed the surface to show a page with, since to paint
  needs the text's measures at once, and 0002 refuses a protocol for measuring.
- `native-frame` drives and `native-interaction` decides (C21). So the frame imports no key, kind, role or rectangle,
  and never asks what an event means. Components and state may not depend on it directly, which `deny.toml` holds.
- A thread is a property that a subsystem states. Windows take turns on the main thread, since winit wants its loop
  there on every system. A window's values aren't `Send`, on purpose.
- What must be done in an order is in the types, or is one operation (C22): a crate's public steps can't be taken
  wrongly.
- Starting and stopping is one contract, and commands and events another. No trait holds both.
- A second window, a surface that a program draws itself, a browser and a device are doors kept open, and no work (C12).

## The order

Main works after each step, and a move is apart from a change.

1. What is under way lands: the select (pull request 180). The layout trial waits on the branch `m3-layout-rules` for
   step 4.
2. **First probe, held:** the 47 fields of `Toolkit` in `native-toolkit/src/toolkit.rs` (counted at d727726) become
   closed types where they stand, with private fields. The toolkit's contract keeps every rule and assertion; what it
   read by field it reads through a view of its own.
3. **Second probe, held:** a window's frame is a function over one type's public methods, `Interaction`, and the order
   of its steps is in the types.
4. `native-surface`, `native-interface` and `native-design` move out, the last with the layout.
5. **A probe first, held:** `show` leaves the interaction, and `Select` and `Hints` part into what decides and what paints,
   without laying a list out twice. If it fails, the two stay one crate. What a tool is told and the wish for another
   frame are given back as values. Then `native-interaction`, `native-view`, `native-frame` and the contract's crate
   move out, and the toolkit is gone.
6. **A page is said once** (revised 2026-12-25, by a [probe](../../context/journal/2026-12-25-m3-page-once.md)). The
   page stays, and a layout asks it by name: for its texts, and for what has to have a place. The other way, a page that a
   screen lays out only by exceptions, was built for the decision card and works. It saves only the order, and a row that
   keeps room for what is hidden is still put together by hand. It is some 29 lines on top of this one, so it can come
   later, once most screens are seen to repeat their page's order. **The card's declaration stays in the screen,** and
   moves to the state only if the state comes to own the screen's ids: moved alone, it needed a third set of names, and
   the card took 693 lines for 655. That is the price of the move, in either way of laying out. `Page`'s four functions
   (`write`, `on_focus`, `fallback`, `files`) stay functions until one makes a mistake that data would prevent (issue 207).

Steps 2 and 3 are checkpoint A, 4 and 5 are B, and 6 is C.

**If a probe fails, the domains are drawn wrong,** and they are redrawn before any crate moves.

The decision card, written so, must pass each of these. It was held to them on 2026-12-25, and
the table says where one was changed:

| Test | It fails when |
|---|---|
| It is told as before (that it is declared without a window went with the move to the state) | The accessibility tree of any state of the preview differs from the commit before |
| The order is the same | The preview's and the state's tests of order had to be changed |
| A large call stays cheap | 1 MiB of arguments, as in the [approvals' journal](../../context/journal/2026-12-24-m3-approvals.md), takes a frame more than 0.65 ms at the median on our own backend, or 0.85 ms on egui, while it scrolls (0.57 and 0.73 now); or its bytes are copied in a frame, by a test that counts allocations. A frame in which the card moves makes one copy all the same: AccessKit's node owns its words (`a_frame_copies_nothing_of_what_a_large_call_was_given`) |
| The borrow holds | It needs any new interior mutability (`Cell`, `RefCell`, `Mutex`) |
| Scrolling is the same | The tests of coming into view had to be changed |
| A fault is seen | Two parts swapped, or one left out, pass every test |
| It is shorter: **the card by 11 lines, 644 for 655** | It takes more lines than what it replaces. The lines of the layer beneath are given beside it: 308 more in `native/`'s sources, their documentation among them, so in all it is longer until other screens use it |

## What it changes in other decisions

- **[0002](0002-foundation.md)** puts focus, the order of Tab, scrolling and the tree in `native-toolkit`; they go to
  the crates above. Its contract names keys, roles and rectangles, and the components' tests run it, so by the rules
  above it can't live in `native-frame`. Nor can it go with `native-interaction`, since it drives whole frames (the
  second probe, 2026-12-24). It is a crate of its own above `native-frame`, `native-contract`, for tests and for `native-headless`, which
  runs them, and reads the interaction by one read-only view behind a feature. `native-headless` stays frozen until M3's end, as
  0002 has it: a move changes what it imports, and nothing more.
- **0002** also refuses a measuring protocol and a styling system. Layout by `taffy` revises that in a decision of its
  own, 0014, a draft on the branch `m3-layout-rules`, which also has the licence. `taffy` enters `deny.toml` with step
  4.
- **[Layers](../layers.md)** is written anew as each crate moves. It keeps the tree's updates in layer 5 until a second
  backend ships, and that stands: checkpoint A closes telling into a type, and B doesn't move it out by itself.

## Known limits

- By reading eframe 0.38.1, a second window gets no accessibility tree: only the first is given an adapter. It would
  fail N4. A window of our own beside eframe's is untried, and matters once a program needs two.
- A part that ignores the deadline it is handed still holds up a program's end.
