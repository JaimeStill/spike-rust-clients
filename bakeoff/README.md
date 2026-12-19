# The bake-off

One small screen, built once per shortlisted framework, so decision 0002 compares like with like. The
[shortlist](../context/frameworks.md) says what each sample must settle. Samples are throwaway: they
prove the framework, not our architecture, and none of their code moves to the main workspace as is.

Each lives in `bakeoff/<name>/` as a workspace of its own, with a committed `Cargo.lock` and a
`deny.toml` that starts as a copy of the main one. It adds itself to `scripts/look-targets.sh`.

## The screen

At 1280px, three regions side by side: the tree, the list, and the answer with a text field below it.
At 390px, one region at a time, with a control to change it. Nothing reaches past the window's edge.

| Part | Behavior |
|---|---|
| Tree | Children load when a row first opens, after a 300ms delay with a loading row. Up, Down, Home, End, Left, Right, Enter. One row in the Tab order |
| List | 10,000 rows, only the visible ones built. Up, Down, Home, End, and Page keys. The selected row stays in view |
| Answer | `fixture/answer.md`, streamed 12 characters every 16ms, rendered as Markdown while it arrives. The view follows the end unless the reader scrolled up. One mouse drag selects across blocks, and Ctrl+C copies it |
| Text field | Several lines. Enter sends, Shift+Enter breaks the line, and neither acts while an input method composes |
| Dialog | Opened by a button. Focus starts in its text field, Tab stays inside, Escape closes it, and focus returns to the button |
| Controls | Every button takes Tab, shows focus, and answers Enter and Space |
| Theme | Light and dark, switched at run time by a button as well as by `LOOK_THEME` |

## Fixture

- **Tree:** a root holding `Context 1` to `Context 12`. Each has 8 children, `Context 3.5`, and each
  of those 5, `Context 3.5.2`. `Context 7` is named with 120 characters, to test long names.
- **List:** row *n*, from 1, is `document-00001.pdf`, its size `(n * 7919) % 5000` KB, and its status
  `ready`, `running`, or `failed` by `n % 3` of 1, 2, or 0.
- **Answer:** `fixture/answer.md`.

## Screens for `look`

`LOOK_SCREEN` names one: `main` (root open, answer complete), `streaming` (stops halfway through the
answer), `list-end` (the last row selected), `dialog` (open), `narrow-answer`
(the answer region when one shows at a time), `empty` (no tree children, rows, or answer), `error`
(each region shows a refusal), and `live` (the answer streams from the start, then rests).

## What to measure and report

Each sample's `README.md` records these, with the command behind each number:

- Release binary size, stripped; resident memory at rest on `main` and after scrolling the whole list;
  unique crates; clean release build time.
- The time to draw a frame while the list scrolls and while the answer streams, and how it was
  taken. Software rendering can't stand for a GPU, so say which was used.
- Lines of code, and which parts were written or worked around because the framework lacked them.
- Every row of the table above: works, partly, or not, with its capture or test.
- Typing Chinese or Japanese through `look --ime`, with the composing text and the result captured.
- What `look --tree` shows for each part.
- One test that runs without a display.
