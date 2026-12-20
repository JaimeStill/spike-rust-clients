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
  kept all the same: the tree took 170 lines, and little in the toolkit has one user only.
- **Where the layer stops,** since focus, events, hit-testing, and scrolling are already ours: no widget tree, no
  layout engine beyond help with rectangles, no styling system. A text editor of our own only if phones force it.
- **Four rules of the contract passed while broken,** and text was outside it. They are mended before step 3.
- **Step 3 is done without a window first:** our own text and editor, painting that is recorded, and events put straight
  in. It runs the contract and the parity tests on components that don't change, which is what the step asks. The
  window and Vello are added only if 0002 then leans toward our own backend. Both were shown to work in
  `bakeoff/own`, so what stays unproved is the two together.
- **Before the first dialog: one owner for the pointer.** Three places now decide what a press lands on, and links take
  their own clicks, past the check for what covers them. That breaks N7.

## A window onto the state (Jaime, 2026-12-20)

The state a program holds is whole, and what is rendered is a small window onto it. One module beneath every component
decides what the window holds, so that no component solves this again.

| Output | Follows the window today |
|---|---|
| Layout | Yes. What is out of view has an estimated height, measured a little in each frame |
| Paint | Yes |
| The accessibility tree | No: every row is told, which is the likely cause of the stall when a dialog opens |
| Reading from the service | Not yet. M3's lists of items need it |

- **The window is derived and read-only.** A second copy that something could write to would drift from the first.
- **What works on everything reads the state,** and not the window: copying, searching, and sending.
- **The limit is what a tool can ask for.** A screen reader has to be able to read from the first row to the last, so
  narrowing its tree needs the count of rows, the position of each, and more rows as it nears the edge.
- **Accessibility is a module of its own, above the state and the UI, that derives from both** (Jaime, 2026-12-20; being
  weighed). Names, roles, order, and counts come from the state, and places from the layout. What changes in neither has
  nothing to tell, such as a conversation that a dialog opens over. It owns only what the tool was last told.
