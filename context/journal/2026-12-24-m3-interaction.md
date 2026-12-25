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

## The longest order, as one operation (after the moves)

By reading; nothing of it is built. `List::show`, for a list of controls, is already the operation: `settle`, `scroll`, `reveal`,
`settle`, paint, bar, `describe`, `measure`, all inside. `OpenList::show` writes the same out a second time, and six callers
a third to an eighth. What they do differently:

| Caller | Rows | What comes into view, and when | Between | After painting |
|---|---|---|---|---|
| The transcript | Many, laid out as text | A link, a title or what a tool asks for, by the letters laid out; or what a sheet wants (`reveal_part`, `reveal_rows`). **Before** the wheel | What the pointer selects, by the rows as they lie, before the wheel; the drag past an edge after it, which scrolls too; `follow` after a fold at the end | Bar, grips, ring, `describe` in groups, `measure` |
| `screen/body.rs`, for five views and dialogs | One, of a height known before | The control with the focus as it goes there, moves, or the body grows; what has just come. **After** the wheel | It replaces its row as the height changes | The bar by another function, `frame`, which its caller has to call. No `measure`: nothing is unknown |
| `scroller.rs` | One | The control as the focus goes there, after the wheel | Nothing | The bar |
| `away.rs`, `select.rs` | One | The same | Nothing | No bar |
| `nested.rs` | One in each of two, the inner placed by the outer's top | Nothing | Nothing | No bar |

Two differences are no caller's wish, only what each happened to write:

- **Whether the wheel or the focus goes first.** In a frame with both, the transcript scrolls from what was revealed, and the
  others reveal from where the wheel went.
- **Whether there is a `settle` between the wheel and `reveal`.** `reveal` compares with the offset of the last `settle`.
  `List::show` and `OpenList` settle in between. `body.rs` and three tests don't, so by the code they judge what is in view by
  where the view was before the wheel. No test has both in one frame, and it wasn't tried.

**The idiom** is the scroll view that owns its layout and asks for the rest, as `UITableView` asks its data source, or a lazy
list its item builder. So:

- **`List::show_rows(ui, rect, look, rows)`** has the whole order, and `settle`, `scroll`, `reveal`, `paint_bar`, `describe` and
  `measure` are private. `rows` is a trait: `lay` and `paint`, which all have; and with a default that does nothing, `wanted`
  (a row and its part, or a part of everything, or the rows themselves), `follow` (the pointer,
  with the rows as they lie; it may say how far to scroll), and `describe`. The lists of controls and the open list become two implementations of it.
- **`List::show_one(ui, rect, look, height, wanted, paint)`** is that for one row of a known height: `body.rs` and the four
  tests. It paints the bar, so `Body::frame` keeps the ring alone, and no caller can leave out `show_end`, which the stops
  go by.
- **What has to be decided:** one order for the wheel and the focus. That changes behavior in a frame with both, so it takes a
  test of its own first, on both backends, for each of the kinds above. All else should leave the recorder's frames alike.
- **What stays outside:** `replace` then `join`, and what a caller paints over the rows after them (grips, a ring).

## Could a dropped `Tree` be made impossible?

**Impossible, no; harmless, yes, and that is better.** If `end` asked for a receipt, the types could show that the tree was
opened, not that it reached the backend: whatever is handed out can be dropped, also in two parts. Only a rule that calls the
backend itself would rule it out, and that is what this cut ended.

What makes it a hole is that `Telling` notes the tree as told when it is made, and the lists' own tellers do so before that.
If the round took back a receipt before `end`, and only that noted the listener as one that knows the page, then without it the
next frame would find a tool that knows nothing, as when one first comes, and tell it everything again, the lists' rows too: they
already ask the same `listener`. That is the idiom of an acknowledgment. It is one more step in the round (`Told` only by the
receipt), some ten lines, and one test that drops the tree and finds the next one whole. Not built: it changes the interface
that is being reviewed.

## What was the same

The recorder of the frame's slice, under the tests of the toolkit, both backends, the components, the preview and the screens:
1,041 tests, 554,338 frames. It notes now the soonest time that another frame is asked for in, and no more who asks and when,
since that is what changed.

- **Against the commit that this stands on, 115 tests differ.** In the frame that was looked at whole, a region becomes a stop
  one frame sooner: `Watched` had handed the toolkit a page with the stops of the frame before.
- **So the same change to `Watched` alone was made in a copy of that commit, and against it every frame is alike** in all but
  `live::what_the_service_answers_reaches_the_screen_by_the_frames_alone`. That holds for the first
  form and for the one with `strokes`. The tests that came after it, a lint and the documentation's links weren't recorded.
- **That one differs as much from itself.** Its service answers on threads of its own, and what has come by a frame shows: in one
  run a notice that the service can't be reached, in another not yet. Run 21 times on the base alone it gave 8 recordings, and 21
  times on the branch 7. Six are the same in both, by the whole text of what each frame did, and 18 of the branch's 21 runs are among them.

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

**The cut costs two small allocations a frame. The live answer's median, which jumped by 0.25 ms, jumps as much on the base
alone.** First, `measure-demo.sh 1 screen 0-3 'scroll live tree dialog'` in release, by `bounded.sh --alone`, two legs of each in
the order before, after, after, before. The mean of a frame in milliseconds, each leg by itself:

| | With a tool, before | After | Without, before | After |
|---|---|---|---|---|
| scroll | 1.61, 1.62 | 1.67, 1.67 | 1.07, 1.18 | 1.10, 1.16 |
| live | 1.31, 1.34 | 1.39, 1.38 | 1.10, 1.06 | 1.10, 1.09 |
| tree | 4.94, 5.04 | 4.97, 5.02 | 1.28, 1.24 | 1.28, 1.28 |
| dialog | 2.87, 2.89 | 2.91, 2.94 | 0.99, 1.03 | 1.06, 1.08 |

The median of live with a tool went from 1.13 and 1.17 to 1.39 and 1.40. Then the cause was looked for, in copies of both
builds whose bench prints more of each frame of live with a tool:

- **The work is the same.** 485 frames in each. In each frame the thread that draws allocates up to 4 times more than in the
  same frame before, 2 in 336 of them, of about 3,770; and some 300 bytes more, of 2.4 MB. Scroll has the same 2 in 254 of its
  458, and frames that aren't at the same place in the others.
- **The same frames come in two speeds, on both builds.** The time that thread takes has two humps, near 0.8 and 1.4 ms, and few
  frames at 1.1. About half the frames are in each, so the median stands in the gap and a few frames more in the slow hump carry it
  over. That is why it jumps and the mean hardly moves.
- **A frame is slow as a whole, in code that the cut doesn't touch too.** Split at the end of the toolkit's part, two legs of the
  base and one of the branch, the frames that allocate alike (3,700 to 3,759 times): both halves are quick in 125 and 128 before
  and 133 after, both slow in 63 and 58, and 43, and only one of them in 9 and 11, and 14. The second half is egui, the drawing
  and the window.
- **Which build is slower changed with the run.** The bench's median, in all legs with a tool: before 1.13, 1.17, 1.39, 1.35,
  1.30, 1.16; after 1.39, 1.40, 1.08, 1.19. From the third leg of each on, the bench counts more in each frame; so among the
  base's own legs with the same bench, the last two, the median went from 1.30 to 1.16.

**Ruled out as what makes a frame slow:** another kind or number of frames; the processor's clock, by a sum of fixed length timed
in each frame of one leg on the base (16 µs in 470 of 485, whatever the frame took); and the core it ran on (medians of 1.13 to
1.36 on the four). **Not found:** what it is. Memory and its caches are a guess that fits, and nothing more.

**So for the cut:** two allocations, and no difference in time that these runs can show. Scroll's 0.05 ms at the mean isn't shown to
be nothing either: in the one later pair it went the other way, 1.73 before and 1.64 after. For the bench: a median of live
can't tell two builds apart. The mean, or the share of slow frames over many short legs, can.

**The whole check** passes, once, on the branch as it stands but for this line: `mise run check`, 775 and 1,288 tests, 410 seconds.

## Where the next one starts

The review's five, none begun: a `Scene` that the round makes and takes in itself; the receipt for a `Tree`; `Ends::find` taking the
page by value; the contract's copy of the stops; the list's order as one operation. The second and the last are sketched above. The
recorder says whether a frame changed, against a copy of the base with the change to `Watched` alone.

## What slowed it

Runs noted by a script waited 178 seconds for the build lock and none for the light lane. The waits of the planted faults and of
the frame times weren't noted, and those were the long ones: the four legs took from 20:04 to 21:17, builds and waits
included, and kept others out for much of that. Four legs of four screens were too much to ask for at once. The search for the cause waited 155 seconds for the
build lock by the same notes, and its runs of the bench again without a note.
