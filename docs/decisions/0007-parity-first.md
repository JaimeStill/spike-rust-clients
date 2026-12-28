# 0007: The web client's layout and elements first, proposals after

**Ended for layout and elements by [0018](0018-one-design.md)** on 2026-12-28, with M3 complete: what a person can do stays at parity, and how it looks is ours to design.

Settled on 2026-12-21 by the lead session, from Jaime's direction the same day, on seeing the settings concept's
captures.

## The rule

The native client's first layout and its interface elements match the web client's: placement, order, sizes, glyphs,
controls, defaults, and keys. The accessibility idioms (WAI-ARIA APG, C16) go underneath, as the web client's own do:
its settings rows look like "◄ zen ►" and are radio groups underneath. Where [interface](../interface.md) proposes a
difference (its "Differs:" rows, 26 decided), the proposal waits: M4 (M5's review, until 0018) tries it as one of the variants Jaime
uses, against the parity build, and only what Jaime accepts replaces the web client's way.

## Why

Parity is the evidence the foundation can carry a real client; a proposal built first can't be judged against what it
replaces, and moves two things at once. The first concepts built proposal 16 (each setting's choices shown as a row of
radios) and left two defaults unmet: the web client's mono type, and its Type setting.

## What it changes

- **Settings at parity** is M3's next concept after the tree: each setting one value between arrows, cycled by the
  arrows and by the web client's keys, radios underneath; the Type setting offered; the default type mono, as
  `default.toml` already says (`ui` and `code` in the monospace stack), though the egui backend draws the interface in
  its sans face, Inter, whatever the set names.
- Each later concept's brief names the web client's component it matches, and its acceptance test compares captures of
  both at the same width.
- Proposals already built stay until the concept that touches them; the radio rows go with settings at parity.
