# A client SDK of our own

What it would take to compose our own client SDK from community crates, set beside our modules on
egui. A scout read the sources on 2026-12-19 and built nothing. Lines marked *estimate* are its
judgment. The small test at the end settles what reading can't.

## What was found

- **Nothing rules it out.** `masonry_core` 0.5.0 with the crates below resolves from releases alone,
  282 crates on Linux, and every license passes [0003](decisions/0003-licenses.md).
- **The core carries no widgets.** Ours can sit on it without Masonry's or Xilem. What cut Xilem (no
  dialog, focus trap, tree, or Markdown, and selection within one widget) lies above the core, so we
  would write all of it.
- **The tree decides order.** Hit testing, Tab order, and event bubbling follow the widget tree, not
  the order of drawing. The core has no modal layer.
- **Phones are unsolved in both.** winit 0.30.13 and 0.31-beta.5 send no input-method events on Android
  or iOS. Either way we write that: 600 to 1,200 lines for Android, 800 to 1,500 for iOS (*estimate*).
- **The core sets the pace.** It pins parley 0.12 while 0.14 is out, and the set can't take wgpu 31 or
  winit 0.31. It is young: two releases, over `imaging`, which is before 0.1 and has one owner.

## Layers

| Layer | Crate | Swap cost |
|---|---|---|
| Window, input | winit 0.30.13 | Interchangeable with review |
| GPU | wgpu 30.0.2 | A port |
| Drawing | `imaging` over vello 0.12.1 | Interchangeable with review, among `imaging`'s backends |
| Text, editing | parley 0.12.0 | A port: its types are in the core's public API |
| Tree, focus, events, layout | `masonry_core` 0.5.0 | A port |
| Accessibility | accesskit 0.25.2 | No second provider |
| Clipboard, Markdown, highlighting | arboard, pulldown-cmark, syntect | Interchangeable |

kurbo, peniko, and imaging types reach every component through the core's `paint`.

## Beside egui (*estimates*)

| | egui with our modules | Our SDK on `masonry_core` | Our own tree too |
|---|---|---|---|
| Foundation, lines | 6,000 to 10,000 | 14,000 to 24,000 | 30,000 to 50,000 |
| Breaking releases a year, direct dependencies | about 5 | about 27, held back by the core's pins | about 27 |

The full client adds 12,000 to 20,000 lines on any of them. Moving later from egui to a tree of our own
would rewrite every component body, about half or more of the foundation. Domain, state, and fixture
crates would stay.

## The small test

One screen in `bakeoff/own/`: streaming Markdown, selection across blocks, a text field, and a dialog,
with each layer a crate, and one swap tried. It fails if any of these holds:

1. It needs a git source, or a license is refused.
2. In 1,500 random drags the copied text differs from the highlight, or a selection made while
   streaming is lost.
3. Tab leaves the dialog, or focus doesn't return to what opened it.
4. Composed text is lost in Chinese, Japanese, or Korean, or Enter sends while composing.
5. A swap changes a file outside its layer and the composition root, or a swapped crate's type shows in
   another layer's public API.
6. Processor time per frame on the Intel GPU is more than twice egui's, or the binary passes 30 MB.
7. We write more than three times the egui sample's 1,500 lines that name the framework.

## What the test showed

[The sample](../bakeoff/own/README.md) passes conditions 1 to 6 and fails 7, checked independently.

- **The layers held.** Each swap changed its own crate, the workspace's manifest, and the lock file.
  The drawing swap stayed within `imaging`, so it was an easy one.
- **One layer doesn't contain its crate.** Every component implements `masonry_core`'s `Widget`, so
  replacing it rewrites about 2,600 lines. Parley is contained, against what was expected above.
- **It costs three times the code:** 4,558 lines that name the crates beneath, against egui's 1,500, and
  without the tree and list that egui's has.
- **It's as fast as egui at its best, and stays flat with length.** egui needs a module that skips what's
  off screen to come near. Memory is close once shaders are cached.
