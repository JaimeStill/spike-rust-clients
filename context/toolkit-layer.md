# A toolkit layer of our own

Proposed by the lead session on 2026-12-19, after Jaime asked which patterns would contain egui's friction once,
for every component. Jaime then chose to explore it against both egui and our own SDK, as the toolkit layer
that could emerge on top of a core SDK: the long run matters more than the overhead. Nothing here is built. The
trial decides the reopened [0002](decisions/0002-foundation.md).

## What the code shows

The transcript (`crates/components` on `m2-proof`, 2,536 lines) solved problems that belong to no transcript,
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
| Core SDK and domain | Network, operations, commands, state | No |

1. **egui:** lays out text, paints, opens the window.
2. **Our own:** `shell`, `draw`, and `text` from [`bakeoff/own`](../bakeoff/own/README.md), 1,417 lines, none of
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
  `bakeoff/own`, so what stays unproved is the two together.
- **Before the first dialog: one owner for the pointer.** Three places now decide what a press lands on, and links take
  their own clicks, past the check for what covers them. That breaks N7.

## Parts with one user

Counted on 2026-12-20, in `crates/components` and `crates/demo`, tests apart. 0002 lets a part stay with one user when it
is listed here with a date. What isn't listed has two or more.

| Part | Its one user | The second that is expected |
|---|---|---|
| `List::tell` with `Groups`: groups that differ, and rows that hold text and links | Transcript | Anything long that is read, such as an item's content. The code under it has two: a list of controls goes through the same one |
| `Backend`'s and `Laid`'s `longest_word` | Transcript, for a table's columns | Tables of items |
| `Ui::place_drag` and `Ui::drags` | Transcript, for its selection | Scroll bars, and the edge between two panes |
| `Page::detour` | Transcript, from a link to the next | None known |
| `List::scroll_by`, `scroll_lines`, `scroll_pages`, `scroll_to`, `is_at_end` | Transcript | A dialog that is read and scrolled by keys |
| `List::set_around` | Transcript, for the space between messages | None known |
| `Backend::copy` and `Backend::point` | Transcript | A button that copies, and any link |
| `Ui::place_key` | Tree, for the mark that opens a row | None known. A second tree would use it through the same component |
| `Ui::place_option` | Choice | Tabs |
| `Page::cover` and `Page::scrolls` | The whole screen | Every screen that has a dialog |

**Not moved: telling a list's rows to an accessibility tool** (`access.rs`). The review took the transcript for its
only user. `List::tell_controls` calls the same code for every list of controls, the tree among them, as one group
with parts of 32 rows. To move it, the transcript would need to see eight things that only the toolkit sees now: what was
told of each row, the rows in view, the list's width, its place on the screen, the number of the drawing, the first row
that changed, whether a tool listens, and a way to hand over nodes. The tree would need its own copy of what keeps the cost
of 5,000 rows down. That is a wider interface for about 150 lines moved, and those lines twice.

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
- **What a part holds comes from the state**, as now: `State::stops` names the controls of a region in order, and
  `State::control` says what each is. A part lists no controls itself, but for text that only the screen has.
- **Four ways to fill a part, and no more:** a row of controls that wraps, a column, a list that scrolls, and one that a
  function draws. The last is the way out for what doesn't fit, such as the transcript.
- **One function walks the table twice**, to declare the page and to cut the window. It is no widget tree: parts don't
  nest, nothing is measured and then arranged again, and nothing is kept between frames.
- **It lives in the components, not in the toolkit**, until two screens use it.
- **The test of it:** the demonstration's screen gets shorter, its order in the narrow header is right without a
  special case, and the second screen of M3 needs no fifth way. If it needs one, this is wrong, and the two functions
  stay apart with the contract between them.
