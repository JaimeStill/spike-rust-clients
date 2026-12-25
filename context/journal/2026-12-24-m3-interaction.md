# 2026-12-24: the cut between what decides and what shows

**The probe of step 5 of [0015](../../docs/decisions/0015-interface-crates.md) holds** (`m3-interaction`): the rules and the
view are two, and the rules need nothing of the view's inside. In `native-toolkit` they stand as two folders, `interaction/` and
`view/`, with `toolkit.rs`, the frame, above both. No crate has moved.

**The idiom** is the one of [the frame](2026-12-24-m3-frame.md), a state machine that does no input or output, taken to its
end: `quinn-proto` hands out what is to be sent, and here what a tool is told and when another frame is wanted are values
too. What is added is a loan. A page can only be shown where its text is measured, so the round lends its answers to whoever
shows, and takes back what was shown.

## The frame

```rust
let show = |ui: &mut Ui<'_, I>| app.show(ui);
let scene = self.view.show(rested.lend(), backend, show);
let (tree, wrote) = rested.shown(scene).tell(app.page());
if let Some(tree) = tree {
    backend.update(Update::new(tree.nodes, tree.focus));
}
// What was written goes to the program, as before.
if let Some(time) = told.end(app.page()) {
    backend.wake_after(time);
}
```

## The five questions

| | Answer |
|---|---|
| 1. `show` leaves the interaction | `Round<Rested>` has `lend(&self) -> Lent` and `shown(self, Scene)`. Without a `Scene` there is no next step, it is moved, and only a `Lent` begins one |
| 2. `Select` and `Hints` part | The rules say in one answer what lies over the page, the open list or the hint that is due (`Over`). `view/popup.rs` and `view/hint.rs` paint it. The rules never ask how high a list is, so nothing is laid out twice: `once::an_open_list_lays_each_option_out_once` counts it |
| 3. `tell` and `end` give values | `Tree`, and the time until the next frame. Each step that wants a frame adds to a value that goes with the round (`Again`), and the frame asks the window once |
| 4. One owner for the stops | `Ends`. `Page::stop_at` and `stopped_at` are gone. `Page::used(self, lists)` makes another type, `Used`, that nothing can change, and every rule that asks for a person's order takes that type |
| 5. The budget | Nothing fills one, so there is nothing to hold. `Budget` is a measure, plain data that the view keeps. `View::show` makes what is left of one frame's, and a component is handed `Left`, which can only become less |

## The two objections

- **"Each needs the other's inside."** What the rules had of the view was the hint's words and the list's rows, which they only
  carried. What the view needs of the rules is 20 questions. One thing had to be made for it: each opening of a list has a number,
  by which the view tells a list that was closed and opened again from the one it has laid out.
- **"A list could be laid out twice."** Only if the rules needed its height. They need where the list and its options came to
  stand, after that, and the names that a person was shown.

What the objection saw rightly: the open list's rows and how far it is scrolled last from frame to frame, and so somebody
keeps them. That is the view. So "keeps nothing" in 0015's row for `native-view` doesn't hold: it keeps the layout of one open
list, and the budget's measure.

## The interface

**What the rules lend, `Lent`,** changes nothing and is asked:

| Of | Questions |
|---|---|
| The window | `window`, `time`, `step` |
| A control | `control`, `focus`, `is_marked`, `is_due`, `pointer_on`, `drags` |
| A field | `in_field`: all that a backend's field is told |
| A list | `strokes`: what a person did to it, in order; `hovers`, `wanted` |
| A select | `is_open`, `active` |
| What lies over all | `over`, `covers` |
| A tool | `listener` |
| | `scene`, which begins what is handed back |

**What is said to the `Scene`:** `place`, `place_in_list`, `show_room`, `cramp`, `show_end`, `add_nodes`, `show_field`, and one
question, `fields`.

**With them** go `Drawn`, `Part`, `Room`, `Stroke`, `Turn`, `Opened`, `Over`, `InField`, `LIST` and `content_id`. **The frame**
has `Interaction` (`begin`, `focus`), `Round` with its steps, `Followed`, `Next`, `Wrote`, `Tree` and `Effect`. **The contract**
has three doors behind its feature: `Lent::unreached`, `Scene::seen`, and in the view `Ui::split` with what it needs.

It was wider: a list asked 11 questions about the wheel, the keys and the finger, and put the answers together itself. What a
turn or a finger means for one list is a rule, and `Scroll::strokes` answers it whole.

**What the rules name of the surface** is plain data, and more than geometry: `Input`, `Event`, `Wheel`, `Drag`, `Doing`,
`Edited`, `Point`, `Rect`, `Files`, and `ROOT`. `ROOT` is a number of ours that stands in the adapter, which names AccessKit. It
belongs with `aria` in `native-interface`.

## Simpler, and worse

Simpler:

- Orders that are gone: the open list's places were emptied before a frame and filled in it, and are now part of the `Scene`;
  the budget was filled first; the tool had to be told before the program heard what was written, and now its tree is made by
  then.
- The rules are tested by values: no backend is needed to ask when a hint is due.
- `Watched`, the contract's program with eyes, fed its copy of the stops back to the toolkit, a frame late. It only expects by
  it now.

Worse:

- 383 lines more of code, 4,331 to 4,714, without the contract and the 114 of the new tests by values: `Lent` is 181 of
  them, and about 40 are the budget's tests, which
  moved in.
- The names of an open list's options are noted twice: as a person was shown them, by which a press is understood, and as the
  rows were laid out.
- A `Tree` counts as told once it is made. Whoever drops one leaves a tool with a hole. It is `#[must_use]`, and no more.
- Nothing in the types ties a `Scene` to the frame that it was begun in.

## The orders that still live in a caller

| Order | Whose | Held by |
|---|---|---|
| A command is done before the next step, on the page that comes of it | the frame's | nothing: it is what a driver is for |
| The tree is handed on, and the time | the frame's | `#[must_use]` |
| All is shown, and then what lies over it | the view's, in `View::show`; and the contract's `Watched` once more | a private step; in `Watched` nothing |
| `settle`, `scroll`, `reveal`, `settle`, paint, `paint_bar`, `describe`, `measure` | everyone's who shows a `List` that isn't of controls: the transcript, `screen/body.rs`, four tests | nothing, and it is the longest |
| `replace`, then `join`, before `describe` | the transcript's | a sentence in the documentation |
| What is placed later lies on top; `clear_of_fields` knows the fields shown so far | every component's | nothing: it is what drawing in order means |
| `open` and `close`, `cover` and its end | every page's | nothing |

## What was the same

The recorder of the frame's slice, under the tests of the toolkit, both backends, the components, the preview and the screens:
1,041 tests, 554,338 frames. It notes now the soonest time that another frame is asked for in, and no more who asks and when,
since that is what changed.

- **Against the commit that this stands on, 115 tests differ.** In the frame that was looked at whole, a region becomes a stop
  one frame sooner: `Watched` had handed the toolkit a page with the stops of the frame before.
- **So the same change to `Watched` alone was made in a copy of that commit, and against it every frame is alike** in all but
  `live::what_the_service_answers_reaches_the_screen_by_the_frames_alone`, which goes by the clock. That holds for the first
  form and for the one with `strokes`. The tests that came after it, a lint and the documentation's links weren't recorded.

A program outside of a test never had `Watched` around it, so nothing changed for a person.

**That it is two crates was tried,** in a copy: a script moved the two folders into `native-interaction` and `native-view`, the
first without a dependency on the second, and the toolkit, the contract, both backends and the components with their tests
compile over them. Nothing had to be made public but what is listed above. The copy is thrown away.

**The faults,** each by the tests that should see it:

| Fault | Seen by |
|---|---|
| The list is measured by another look, and so laid out twice | `once::an_open_list_lays_each_option_out_once` |
| Each opening has the same number | `once::a_list_that_is_closed_and_opened_in_one_frame_is_another`, written since no other test saw it |
| `Ends` changes and asks for no frame | `scroller::a_region_that_scrolls_is_a_stop_only_while_no_other_stop_reaches_its_end` |
| `used` makes no stop | the page's own test |
| One step more than the budget has | the budget's own test |
| A finger that drags something scrolls as well; a covered list is told of strokes; a hint that waits asks for no frame | the three tests of `interaction/tests.rs`, written since none of the components' saw them. They drive a round by values alone |

## What the moves need

- `ROOT` goes from the adapter to `aria`.
- The rules depend on the surface, which has `Backend` in it, so `deny.toml` can't hold that they don't name it. A list of what
  they may name can, as `surface_names.py` is for the surface.
- 0015's table: the view keeps the open list's layout and the budget's measure, the interaction names the surface's plain data
  and not only its geometry, and `Ends` with `Page::used` is the owner of the stops.
- `App`, `Update` and the loop over a round's steps are all that the frame has: 93 lines.

## Frame time

**Not shown to be the same: with a tool listening, scrolling and the live answer took about 0.05 ms a frame more.**
`measure-demo.sh 1 screen 0-3 'scroll live tree dialog'` in release, by `bounded.sh --alone`, two legs of each in the order
before, after, after, before. The mean of a frame in milliseconds, each leg by itself:

| | With a tool, before | After | Without, before | After |
|---|---|---|---|---|
| scroll | 1.61, 1.62 | 1.67, 1.67 | 1.07, 1.18 | 1.10, 1.16 |
| live | 1.31, 1.34 | 1.39, 1.38 | 1.10, 1.06 | 1.10, 1.09 |
| tree | 4.94, 5.04 | 4.97, 5.02 | 1.28, 1.24 | 1.28, 1.28 |
| dialog | 2.87, 2.89 | 2.91, 2.94 | 0.99, 1.03 | 1.06, 1.08 |

- In scroll and live with a tool, and in both of dialog, each leg after is slower than each before. The median of live with a
  tool went from 1.13 and 1.17 to 1.39 and 1.40. In the others the legs overlap.
- Two legs can't tell it from chance: the frame's journal had scroll with a tool from 1.55 to 1.76 over runs of one build. The
  cause, if there is one, isn't looked for.
- Six rounds were begun and stopped after these four legs, since they held both lanes from others. What was measured is
  8168c62; the commits after it add tests, documentation and one lint.
- **Open:** scroll and live alone, in one short run that alternates, when the machine is quiet.

## What slowed it

Runs noted by a script waited 178 seconds for the build lock and none for the light lane. The waits of the planted faults and of
the frame times weren't noted, and those were the long ones: the four legs took from 20:04 to 21:17, builds and waits
included, and kept others out for much of that. Four legs of four screens were too much to ask for at once.
