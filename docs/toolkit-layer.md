# A toolkit layer of our own

Proposed by the lead session on 2026-12-19, after Jaime asked which patterns would contain egui's friction once,
for every component. Jaime then chose to explore it against both egui and our own SDK, as the toolkit layer
that could emerge on top of a core SDK: the long run matters more than the overhead. Nothing here is built. The
trial decides the reopened [0002](decisions/0002-foundation.md).

## What the code shows

The transcript (`native/native-components` on `m2-proof`, 2,536 lines) solved problems that belong to no transcript,
inside itself:

| Solved inside the transcript | Who needs it next |
|---|---|
| Rows with estimated heights, held in place as they change (`rows.rs`) | The context tree, item lists, search results, notices |
| Our own wheel, drag, and scroll bar | Every scrolling region |
| Accessibility nodes and Tab stops for what isn't drawn (`tree.rs`) | Every long list |
| Focus asked for again, the focus ring, held keys dropped | Every control |
| A time budget for work off screen | Anything that measures or loads ahead |

Of its eight workarounds for egui, five are about who a control is, where focus goes, and what accessibility tools
hear (3, 4, 5, 6, and 8). They have one cause: egui knows a control only while it is being drawn.

## The proposal

1. **Declare once, derive the rest.** A component declares each control to a registry of ours: a stable id, its
   role, its name, its place in the order, and the command it sends. The accessibility tree, Tab order, focus, the
   router's input, and what tests read all come from the registry. It outlives the frame, so order stops coming from
   drawing. egui lays out text, paints, and delivers input.
2. **One virtual list,** taken from the transcript, with its scrolling and its anchor, used by every long list.
3. **One budget for a frame.** Components queue work off screen, and one scheduler spends what is left. Today each
   component would take its own share, and ten of them would add up.
4. **One shape for components:** `show(ui, theme, &state) -> Vec<Command>`. They change nothing themselves.
5. **One contract test** that any component runs: every key on every control, one press for one command, focus never
   lost, every width, and the time a frame takes. Each rule in 0002's list is then written once.
6. **A gallery** that shows every component in every state, for captures and for trying things by hand.

## Two backends

| Layer | Holds | Names egui? |
|---|---|---|
| Components | Button, transcript, tree, dialog, with our opinions | No |
| **Toolkit** | Registry, focus, Tab order, accessibility tree, virtual list, frame budget, contract tests | No |
| Backend | A small interface: measure and lay out text, paint, clip, edit text, deliver input, wake | Only inside one of two crates |
| Controls (`native-interface`) | A page of controls as plain data, their order, keys and what one means, and what a tool reads in WAI-ARIA's names | No |
| Core SDK and domain | Network, operations, commands, state | No |

What an accessibility tool reads is said once, in WAI-ARIA's names: roles such as `button`, `checkbox`, `textbox`,
`tree`, and `treeitem`, and states and properties such as `aria-level`, `aria-expanded`, and `aria-selected`, counted
from 1 ([0008](decisions/0008-foundation-corrections.md), decision 5). `native-interface` holds them as plain data, so
that the state could declare a page without the toolkit. `native-surface`, what a backend provides, has the one module that
names AccessKit, `adapter`: it turns nodes into the accessibility tree update every backend hands to the system, and reads
one back for a test as AccessKit's own adapters do. A backend hands that update on in AccessKit's names. It also
names AccessKit for a text field, whose node it builds itself or takes from its framework, for the letters in it. All else
of that node is what `Control::node` says, by the adapter's `describe`, as for every other control. A frame's update is of the
page that it drew, so that such a node is always in the tree that it is sent with; what was typed is run after it.

1. **egui:** lays out text, paints, opens the window.
2. **Our own:** `shell`, `draw`, and `text` from [`bakeoff/own`](https://github.com/JaimeStill/spike-rust-clients/tree/bakeoff-samples/bakeoff/own/README.md), 1,417 lines, none of
   which names `masonry_core`. Only its `tree` crate does, and this layer takes the tree's place. That removes the
   young crate that counted most against our own toolkit. Vello's crash on Windows' software adapter stays.

So the choice between them stops being one that every component is built on.

**Where the interface may not hold:** editing text, with input methods and touch selection, is the widest part of
it, and each backend does it differently. Painting that reaches for what one backend does well would leak. The trial
must report both.

## What already exists

`mikoshi-state` (pull request 13) names every control without a toolkit: `Focus` is an id, `Control` a role, a name,
and the command it sends, and `controls()` their order. Its reviewer found that a second registry would duplicate
this. So the toolkit's registry is generic over the id and the command, and is filled from the state's controls.
`Control` then needs a level, a position, whether it is expanded, and one Tab stop for a whole tree.

## The trial

By extraction, not by building ahead (C12). Time it, and stop when a condition can't be met.

1. Take the registry and the virtual list out of the transcript, on egui. Move the transcript and a button onto them.
2. Build the context tree on them, as the second user.
3. Run the same components, unchanged, on our own backend, with a text field.

Keep the layer if:

- workarounds that components must know about fall from eight to at most two;
- the tree needs no code of its own for focus, Tab, accessibility, or scrolling;
- the component crate names neither backend, and the same contract tests pass on both;
- frame times on egui are no worse, with and without an accessibility tool;
- the toolkit stays under 2,000 lines without its backends (*a guess at what is worth it, not an estimate*).

**Then 0002 is decided on evidence:** which backend ships first, and whether the second is worth keeping. Two backends
kept alive for good cost upkeep in every change, so the default is to ship one, and keep the other only as the proof
that the interface is honest. If the third step fails and the first two hold, the layer still stands, on egui alone.

## After steps 1 and 2

Both are built, on egui ([evidence](toolkit-trial.md)), and an independent reviewer challenged them on 2026-12-20.

- **The size condition failed:** 2,276 lines, where the limit was 2,000. Without comments and blank lines it is 1,742;
  the limit didn't say which it meant, so it counts as failed. The contract adds 635 and the router 328. The layer is
  kept all the same, since the tree took 170 lines. This note also said that little in the toolkit has one user only,
  which was wrong ([the list](#parts-with-one-user)).
- **Where the layer stops,** since focus, events, hit-testing, and scrolling are already ours: no widget tree, no
  layout engine beyond help with rectangles, no styling system. A text editor of our own only if phones force it.
- **Four rules of the contract passed while broken,** and text was outside it. They are mended before step 3.
- **Step 3 is done without a window first:** our own text and editor, painting that is recorded, and events put straight
  in. It runs the contract and the parity tests on components that don't change, which is what the step asks. The
  window and Vello are added only if 0002 then leans toward our own backend. Both were shown to work in
  [`bakeoff/own`](https://github.com/JaimeStill/spike-rust-clients/tree/bakeoff-samples/bakeoff/own), so what stays unproved is the two together.
- **Before the first dialog: one owner for the pointer.** Three places now decide what a press lands on, and links take
  their own clicks, past the check for what a modal makes inert. That breaks N7.

## A window onto the state (Jaime, 2026-12-20)

The state a program holds is whole, and what is rendered is a small window onto it. One module beneath every component
decides what the window holds, so that no component solves this again.

| Output | Follows the window today |
|---|---|
| Layout | Yes. What is out of view has an estimated height, measured a little in each frame |
| Paint | Yes |
| The accessibility tree | No, and it stays so: every row is told, for the reasons below |
| Reading from the service | Not yet. M3's lists of items need it |

- **The window is derived and read-only.** A second copy that something could write to would drift from the first.
- **What works on everything reads the state,** and not the window: copying, searching, and sending.
- **Accessibility is above the state and the UI, and derives from both** (Jaime, 2026-12-20). Names, roles, order, and
  counts come from the state, and places from the layout. What changes in neither has nothing to tell. A dialog is
  the exception today: what it covers is hidden, and the stall is back ([below](#what-an-accessibility-tool-is-told-of)).
- **Its tree isn't narrowed to the window.** By their source, Orca's navigation never asks for more rows and its
  reading stops where the tree does, and the macOS adapter passes on no position or count.

## Parts with one user

Counted on 2026-12-20, in `native/native-components` and `mikoshi/mikoshi-preview` (then `native-demo`), tests apart. 0002 lets a part stay with one user when it
is listed here with a date. What isn't listed has two or more.

| Part | Its one user | The second that is expected |
|---|---|---|
| `List::describe` with `Groups`: groups that differ, and rows that hold text and links | Transcript | Anything long that is read, such as an item's content. The code under it has two: a list of controls goes through the same one |
| `Backend`'s and `Laid`'s `longest_word` | Transcript, for a table's columns | Tables of items |
| `Ui::place_drag` and `Ui::drags` | Transcript, for its selection | Scroll bars, and the edge between two panes |
| `Page::detour` | Transcript, from a link to the next | None known |
| `List::scroll_by`, `scroll_lines`, `scroll_pages`, `scroll_to`, `is_at_end` | Transcript | A dialog that is read and scrolled by keys |
| `List::set_around` | Transcript, for the space between messages | None known |
| `Backend::copy` and `Backend::point` | Transcript | A button that copies, and any link |
| `Ui::place_key` | Tree, for the mark that opens a row | None known. A second tree would use it through the same component |
| `Ui::place_option` | Choice, and the toolkit's own list of a select | Tabs |
| `Page::cover` and `Page::scrolls` | The whole screen | Every screen that has a dialog |

**Not moved: telling a list's rows to an accessibility tool** (`access.rs`). The review took the transcript for its
only user. `List::tell_controls` calls the same code for every list of controls, the tree among them, as one group
with parts of 32 rows. To move it, the transcript would need to see eight things that only the toolkit sees now: what was
told of each row, the rows in view, the list's width, its place on the screen, the number of the drawing, the first row
that changed, whether a tool listens, and a way to hand over nodes. The tree would need its own copy of what keeps the cost
of 5,000 rows down. That is a wider interface for about 150 lines moved, and those lines twice.

## A select's open list

A program declares a `Kind::Select` with its options, and hears only the command of the one that a person chose. The
toolkit has the rest, by ARIA's select-only combobox:

- **The open list is open for one landing of the focus** (`select.rs`). It names no select: it is that of the control with
  the focus, and it notes the landing that it began in. So whatever moves the focus closes it, to a control of the same
  name in a new generation too, and none opens on a control without the focus, however the events of a frame are ordered.
  The focus knows nothing of selects.
- **An open list stands as it was when it opened,** as a system's does (2026-12-25; a job that came moved another under a
  still pointer). What comes shows at the next opening. What goes says "Gone", on its own line and to a tool, and can't be
  chosen; the list stays open then. `Open` holds the options, and each choice looks for the option among those of the page
  as it is by then: by its `id`, or else by its name.
- **It is painted last, over everything,** in the hint's place, since a list is no part of the page and nothing in it has the
  focus. The component gives a `Popup` with how it looks, in each frame in which its select shows; a frame without one
  closes the list.
- **It is a `List`,** so the wheel and a finger scroll it as any other.

## What an accessibility tool is told of

**This choice doesn't hold today.** Since `40b3ae31` (2026-12-21) the page hides what a dialog covers, the first row of the table, so
that a dialog is all that a tool reads. The stall came back with it: up to 30.9 ms on performance cores and 51.7 on efficiency cores
([0002](decisions/0002-foundation.md), 2026-12-26). Which of the two holds is A47 in [questions](../context/questions.md). What
follows is the choice of 2026-12-20, as it was made.

Decided for the stall that the second verifier found: with 200 answers and a tool, opening or closing a dialog took up to
54 ms. **The cause, measured** for each part (release, cores 0-11, 9,642 nodes): covering hid every node beneath.
AccessKit's Linux adapter then takes each away and puts each back, with three messages to its D-Bus thread for each:
28,935 to open and 19,308 to close. That took 39 ms in the adapter, 2 to 4 in our own frame, and 0.1 in
`accesskit_consumer`. With 20 answers it was a tenth.

| | What a person with a screen reader gets | What it costs |
|---|---|---|
| Hide what is inert (as it was) | Can't leave the dialog | The stall |
| **Keep it as it is, and mark the dialog modal** (chosen) | Reads everything from first to last. VoiceOver stays in the dialog, since the macOS adapter passes `isAccessibilityModal` on. Orca's flat review and its jumps between headings and buttons stay in it too. Orca's and NVDA's object navigation can walk out of it, and read what is beneath, but do nothing there | 40 and 48 messages, however long the conversation. The adapter takes 0.03 ms |
| Tell only of the rows in view, and some around them | Can't read from first to last on Linux. Orca takes the next object from the tree, and its object navigation never asks to scroll. Its Say All looks up what comes next before it reads on, and stops where the tree does. Its jump to a heading looks through the tree, and says that there are no more. The place in the list, "12 of 200", would be said on Linux and Windows. The macOS adapter passes on neither number, and the Windows one has no pattern for rows that aren't there | The least, also for 5,000 rows that open |

Read in Orca's main branch (`object_navigator.py`, `say_all_presenter.py`, `structural_navigator.py`, `flat_review.py`)
and the adapters' sources. **No screen reader was run.**

- **One state, two projections.** The picture and the tree both come from the state. `tell` is close to that: names, roles,
  order, and counts come from the page and from what a list's rows say of themselves, in view or not, and opening a dialog
  changes none of it. Two things still come from the picture: the places, and the parts of a row, such as a link's place,
  once it has been laid out. A place is told in the same node as the name, so a list that moves is told again, some
  rows a frame. Places as nodes of their own would end that. The stall doesn't need it.
- **What makes others inert must be a modal dialog.** The drawer was told as navigation, and is a modal dialog now, as on the web.
  The contract checks that the focus is in one wherever something is inert, and that no action on an inert node does
  anything.
- **The window onto the rows stays the list's alone.** Layout and paint follow it, and no component decides what is in view.
  The tree of contexts uses the same telling, as one group. Loading from the service as the window moves (M3) fits:
  the list knows its rows in view and those around them, and `Many` gives a row by its place. It needs a row for what isn't
  loaded yet, and a count that is known before the rows are. A tool would be told of rows that only say that they load.

## One table for a screen

A proposal for the start of M3. Some 60 screens will copy whatever the first does, and the demonstration's screen does it
badly: `page` says in which order its parts come, and `show` says again where they are. Nothing but the contract's tests
keeps the two alike.

**A screen gives a list of its parts, once, and both read it.** Each part has a name, says what it holds, and says where it
goes. It is plain data that is made anew each frame, as the page is:

```rust
fn parts(&self, window: Window) -> Vec<Part<Region>> {
    vec![
        Part::row(Region::Header, Edge::Top),
        Part::list(Region::Contexts, Edge::Left(PANE)).when(window.is_wide),
        Part::list(Region::Conversation, Edge::Rest),
        Part::row(Region::Composer, Edge::Bottom),
        Part::over(Region::Dialog, Over::Middle(DIALOG)).when(self.state.dialog().is_some()),
    ]
}
```

- **The order of the table is the order of Tab and of the tree.** Where a part stands is an edge it is cut from, so a
  composer at the bottom can come after the conversation in both. A part that lies over the others covers those before
  it, and nobody says that a second time.
- **What a part holds comes from the state**, as now: `State::order` names the controls of a region in order, and
  `State::control` says what each is. A part lists no controls itself, but for text that only the screen has.
- **Four ways to fill a part, and no more:** a row of controls that wraps, a column, a list that scrolls, and one that a
  function draws. The last is the way out for what doesn't fit, such as the transcript.
- **One function walks the table twice**, to declare the page and to cut the window. It is no widget tree: parts don't
  nest, nothing is measured and then arranged again, and nothing is kept between frames.
- **It lives in the components, not in the toolkit**, until two screens use it.
- **The test of it:** the demonstration's screen gets shorter, its order in the narrow header is right without a
  special case, and the second screen of M3 needs no fifth way. If it needs one, this is wrong, and the two functions
  stay apart with the contract between them.
