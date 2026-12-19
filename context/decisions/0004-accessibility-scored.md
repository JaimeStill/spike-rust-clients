# 0004: Accessibility is scored, not a gate

Settled with Jaime on 2026-12-19, during the M1 screen.

A framework without an accessibility tree can still be chosen. The primary audience doesn't depend
on one, and the gap could be filled later. Keyboard focus control stays a gate.

## What follows

- The M1 rubric scores the accessibility tree, and counts the cost of adding one later.
- Parity row X4, and the tree's part of candidate N4, don't block completion. If the chosen framework
  has a tree, they are still built. If it doesn't, X4 is recorded as Differs, with this reason.
- The `look` harness can't depend on AT-SPI. It drives a sample with real key and pointer input,
  and reads the tree only where there is one.
- Iced, cut for this gate alone, gets a sample. Dioxus Native stays cut: it also lacks a dialog and
  a focus trap.

## The risk taken

With no tree in the framework, adding one means changing the framework or keeping a fork, not only
our own code. Tests also lose a way to find a control by name.
