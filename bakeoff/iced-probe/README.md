# The Iced keyboard probe

Iced gives keyboard focus only to its text widgets. This probe asks what closing that gap costs in
our own code, without a fork. It is throwaway, and is not the full [sample](../README.md).

**Result: the gate closes**, on Iced's head at `1778a67`, through its public API alone. One wrapper
gives focus to Iced's own widgets, so no control has to be rewritten.

## What works

Captures are in `.agent/shots/iced-probe/NAME/`. Each comes from `mise run look -- iced-probe main
--name NAME --steps bakeoff/iced-probe/steps/FILE.txt`, with the options in the table. The keys are
real ones, sent through the compositor.

| Behavior | Result | Evidence |
|---|---|---|
| Tab and Shift+Tab reach every button, the field, and both links, and go around the ends | Works | `keys`, at both widths and themes |
| Enter and Space press a button once each. A disabled button is passed by | Works | `keys`; tests |
| Focus starts in the dialog's field, and both Tab directions stay inside | Works | `dialog-keys`, file `dialog`, `--width 1280`; tests |
| Escape, Cancel, Create, and Enter in the field close it, and focus returns to the opener | Works | `dialog-keys`; tests |
| Holding Enter opens the dialog without submitting it | Works | Test alone |
| The page behind the dialog ignores the mouse, and focus follows a click | Works | `mouse` |
| Tab reaches a Markdown link | Not in Iced's own Markdown (`stock` screen, file `stock`). Works with ours, where Enter follows it and Space does nothing, as on the web | `stock`, `keys` |
| Tab scrolls a hidden link into view | Works | `links-short`, file `links-narrow`, `--width 390 --height 400` |
| One drag selects from the heading to the last paragraph, through the list and code | Works | `select` |
| Ctrl+C copies the selection, proven by pasting it | Partly: list numbers are left out | `select` |
| Pinyin and Mozc compose, commit, and let Tab move on | Works, with the fault below | `ime-pinyin`, `ime-mozc`, file `ime`, `--ime ENGINE` |
| Escape while composing cancels the text, and only the next one closes the dialog | Works | `ime-dialog-pinyin`, `ime-dialog-mozc` |

The `dialog` screen is captured at both widths and themes, with no steps. The tests are in
[tests/focus.rs](tests/focus.rs): five, run by `cargo test` without a display, in Iced's simulator.

## Faults and limits seen

- The field's placeholder shows behind composing text, in Iced's own widget (`ime-pinyin`).
- A drag that starts on a link selects nothing, because Iced takes the press as a click (`mouse`).
- A selected link is hard to read in the dark theme (`select`).
- Copied blocks are separated by single newlines (source). The one-line field drops them when pasting.
- A click on empty space clears focus, and the next Tab starts from the first control (source).
- The focus outline also shows after a mouse click.
- The caret's blink can't be turned off through the API. `look` still came to rest each time, but a
  capture may hold the caret or not.
- Links take focus in paragraphs and lists, not in headings.
- If a link opened a dialog, focus would not return to it: links have no id here.
- Iced has no accessibility tree, so none of this is named for a screen reader.

## Lines

Without blanks, comments, and tests.

| File | Lines | What it holds |
|---|---|---|
| `src/control.rs` | 191 | The wrapper: focus, outline, Enter and Space, around any widget |
| `src/scope.rs` | 261 | The window's root: Tab, and the dialog that keeps focus and returns it |
| `src/focus.rs` | 160 | Moving focus around the ends, scrolling it into view, the outline |
| `src/links.rs` | 251 | Focus for links in Markdown |
| `src/app.rs`, `main.rs`, `lib.rs` | 170 | The page itself |

The gate is the first three: 612 lines, once per app. Links bring it to 863. About half of each
widget only passes calls on to the widget inside it, because `Widget` has no helper for that.

The release binary is 16,316,056 bytes, and Linux builds 248 packages, this one included
(`cargo tree --locked -e normal,build --target x86_64-unknown-linux-gnu`, unique).

## What more would cost

These are estimates from the code above and Iced's source. None of it is built.

| Control | Framework code | Why |
|---|---|---|
| Checkbox, and the same for radio and toggle | About 10 lines each | `Control` around Iced's own widget, with the message its click sends |
| Tree with arrow keys | 80 to 120 lines, and 100 to 150 without the framework | One focus stop that turns keys into messages. Rows are ordinary widgets, and open rows and the selection are plain state. Keeping the selected row in view reuses `focus.rs` |
| List of 10,000 rows | 200 to 300 lines | One widget as tall as all its rows, which draws only those in the `viewport` Iced passes to it. Rows must share one height. It can't scroll its own parent, so that takes an operation from above |

## Iced's public API

**Easy:**

- `Widget::operate` and the `Focusable` trait. Tab order, a focus trap, and returning focus are
  small operations over a subtree, and a custom widget joins by making one call.
- A widget can run operations on its children while it handles a key, so focus moves at once, with
  nothing in the app's `update`.
- The simulator takes real events, so focus is tested without a display.

**Hard:**

- Widgets keep their state private. Rich text doesn't say where its links are, so `links.rs` lays out
  each paragraph that has links twice.
- State follows a widget's position, not its identity. `Control` drops focus when another id takes its
  place (source; no test covers it).
- Iced's own `focus_next` clears focus at the end instead of going around, so we wrote ours.
- `Viewer` can replace a paragraph, but nothing smaller.

## Stability

Read from the sources of 0.12.1, 0.13.1, 0.14.0, and this head.

- `Focusable`, with its three methods, is the same in all four.
- `Operation` changed signatures at every step: `focusable` moved its arguments and gained bounds in
  0.14, which also split `traverse` from `container`. `scrollable` changed each time.
- `Widget` changed little in 0.13, then in 0.14 (`on_event` became `update`), and heavily at the
  head: `layout` returns nothing, `children` and the clipboard argument are gone, and `overlay`
  returns a list.

So the idea is stable and the signatures aren't. Each release would mean rewriting the method
headers of every custom widget, four files here, with the compiler pointing at each.

## Licenses

[deny.toml](deny.toml) differs from the main one in `allow-git` alone: Iced, its `winit` and
`cryoglyph` forks, and its lead maintainer's `cosmic-text` fork. `cargo deny --locked --all-features
check` passes.

## Recommendation

**Build the full sample.** The gate was the reason to leave Iced out, and it closes at a modest cost
that later controls share. Its selection across Markdown worked with no code of ours.

The sample should settle what this probe didn't: selection while an answer streams and across a
table, the long list's speed, and the tree. Two costs stand whatever it shows: no accessibility
tree, and a dependency on unreleased git sources until the next release.
