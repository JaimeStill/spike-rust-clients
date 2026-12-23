# smithay-clipboard, patched to hear of dropped files

A copy of [smithay-clipboard](https://github.com/Smithay/smithay-clipboard) 0.7.3, as crates.io has it but for its
examples, notes and lock file, under its own license, MIT ([LICENSE](LICENSE)). Each workspace that draws with egui
builds it in place of the published one, by `[patch.crates-io]` in its own manifest.

**What is ours:** `src/drops.rs`, and in `src/state.rs` and `src/lib.rs` the few lines that lead to it. The commit that
first adds this file is the whole patch, over the commit before it, which holds the copy as published. No line that
copies or pastes is changed.

**Why:** winit 0.30 has no word for files dropped on a Wayland window. A program can hear of them only on the
`wl_data_device` that its clipboard has already, since a compositor may tell no other
([decision 0013](../../../docs/decisions/0013-files-in.md)).

**Where from:** the idea and the shape are pull request
[68](https://github.com/Smithay/smithay-clipboard/pull/68), by its author under the same license. Ours differs:

- A drop for which no action was told is taken, as Hyprland tells none; one told to move is not.
- It tells that files are over the window, and where, that they left, and where they were dropped.
- The limits, in bytes and time, are its caller's. A list that another drop overtakes is told as failed.
- A data device is made and dropped as before, with the keyboard; the pull request also makes one for a seat with none.

**Who owns it:** this repository, until it goes. `native-egui`'s `files/providers/wayland.rs` is its one caller, and
`mise run look:files` tries it by hand in sway and in Hyprland, pasting and copying too. cargo-deny reads its license, but asks for no
advisories on a crate that isn't from a registry: look there when eframe is updated.

**When it goes:** in the change that brings an eframe on winit 0.31, whose own events carry drops and the clipboard.
