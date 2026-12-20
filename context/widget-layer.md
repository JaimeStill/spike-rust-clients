# A widget layer of our own over egui

Proposed by the lead session on 2026-12-19, after Jaime asked which patterns would contain egui's friction once,
for every component. Nothing here is built. It is an input to the reopened [0002](decisions/0002-foundation.md).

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

## What it costs, and what would show it's wrong

The registry is a small part of the toolkit of our own that 0002 turned down. That is its risk: it could grow into
one. It also makes egui easier to replace, since components would depend on less of it.

Try it by extraction, not by building ahead (C12): move the transcript onto the registry and the virtual list, and
build one second user, the context tree. Keep it only if:

- workarounds that components must know about fall from eight to at most two;
- the tree needs no code of its own for focus, Tab, accessibility, or scrolling;
- frame times are no worse, with and without an accessibility tool;
- the layer stays under 2,000 lines (*a guess at what is worth it, not an estimate*).
