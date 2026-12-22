# The bake-off

One small screen, built once per shortlisted framework, so decision 0002 compares like with like. The
[shortlist](../docs/frameworks.md) says what each sample must settle. Samples are throwaway: they
prove the framework, not our architecture, and none of their code moves to the main workspace as is.

The GPUI, Iced and first in-house samples are at the tag
[`bakeoff-samples`](https://github.com/JaimeStill/spike-rust-clients/tree/bakeoff-samples/bakeoff), and
gone from here since [0009](../docs/decisions/0009-tighten-then-screens.md). The egui sample stays, since
the Android one builds on it.

Each lives in `bakeoff/<name>/`, with a `deny.toml` that starts as a copy of the main one. `cargo deny
--locked --all-features check` passes, and every difference from the main file is listed. It adds itself
to `.agent/scripts/look-targets.sh`. The egui sample is a workspace of its own, with a committed
`Cargo.lock`. The phone samples build on the platform's crates, so they are members of
[`native/`](../native/Cargo.toml) and share its lock file.

Nothing in a sample is written for Linux alone: CI builds each one on Linux, macOS, and Windows. Its
release profile is `opt-level = 3`, `lto = "thin"`, `codegen-units = 1`, `strip = true`, and
`overflow-checks = true`.

## The screen

At 1280px, three regions side by side: the tree, the list, and the answer with a text field below it.
Below 720px, one region at a time, with a control to change it. Nothing reaches past the window's edge.

| Part | Behavior |
|---|---|
| Tree | Children load when a row first opens, after a 300ms delay with a loading row. Up, Down, Home, End, Left, Right, Enter. One row in the Tab order |
| List | 10,000 rows, only the visible ones built. Up, Down, Home, End, and Page keys. The selected row stays in view |
| Answer | `fixture/answer.md`, streamed 12 characters every 16ms, rendered as Markdown while it arrives. The view follows the end unless the reader scrolled up. One mouse drag, from the heading to the last paragraph, crosses the table and the code, and Ctrl+C copies it as plain text. A selection made while the answer streams survives |
| Text field | Several lines. Enter sends, Shift+Enter breaks the line, and neither acts while an input method composes. The caret doesn't blink when `LOOK_SCREEN` is set, so `look` can tell when the picture rests |
| Dialog | Opened by a button. Focus starts in its text field, Tab stays inside, Escape closes it, and focus returns to the button |
| Controls | Every button takes Tab, shows focus, and answers Enter and Space |
| Theme | Light and dark, switched at run time by a button as well as by `LOOK_THEME` |

## Fixture

- **Tree:** a root holding `Context 1` to `Context 12`. Each has 8 children, `Context 3.5`, and each
  of those 5, `Context 3.5.2`. `Context 7` is
  named `Context 7 `, then `with a long name ` repeated and cut at 120 characters.
- **List:** row *n*, from 1, is `document-00001.pdf`, its size `(n * 7919) % 5000` KB, and its status
  `ready`, `running`, or `failed` by `n % 3` of 1, 2, or 0.
- **Answer:** `fixture/answer.md`, 1,158 characters. Its link, `/doc/carrier`, writes its target to
  standard output.
- **Refusal:** `You can't read this context. Ask its owner for access.`

## Screens for `look`

`LOOK_SCREEN` names one. The last column is the region that shows when there is room for one.

| Screen | Shows | Narrow |
|---|---|---|
| `main` | Root open, answer complete | Tree |
| `tree-loading` | `Context 1` open, its loading row held | Tree |
| `list-end` | The last row selected | List |
| `answer` | As `main` | Answer |
| `streaming` | The answer stopped after 598 characters, inside the table | Answer |
| `dialog` | The dialog open | Answer |
| `empty` | No tree children, rows, or answer | List |
| `error` | The refusal in each region | List |
| `live` | The answer five times over, streamed from the start, then at rest | Answer |

## What to measure and report

Each sample's `README.md` records these, with the command behind each number:

- Release binary size; clean release build time with `-j 8`; unique packages from `cargo tree --locked
  -e normal,build` for Linux.
- Resident memory at rest on `main`, and after scrolling the whole list, both on software rendering.
- Frame work time, as median and 95th percentile: from when the framework starts building a frame until
  its drawing commands are submitted. Beside it, frames presented per second. Take both while the list scrolls from end to end
  and during `live`. Give it on a GPU, with the adapter's name, and on software rendering, both
  through `look`. If no GPU can be used there, say so and give the second alone.
- Lines of code by file, without tests, blanks, or comments, split into those that name the framework
  and those that don't. Say which were written or worked around because the framework lacked the part.
- Every row of the table above: works, partly, or not, with its capture or test. Copying is proven by
  pasting into the text field.
- Typing Chinese or Japanese through `look --ime`, with the composing text and the result captured.
- What `look --tree` shows for each part.
- One test that runs without a display, through the framework's own harness: it sends a key or click
  to the interface, then checks what changed.
- What its source says about Android and iOS. Building for them is the lead's, in CI.
- For egui, how text looks without its bundled fonts. For GPUI, what its last three releases broke.
