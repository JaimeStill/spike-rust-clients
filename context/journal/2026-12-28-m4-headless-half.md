# The second backend proves the contract, not every behaviour (M4, 0019)

Each test of a component and of a screen ran twice, on egui and on the headless backend. What ships is egui. Now it runs there alone. The headless
backend keeps what shows that our interface isn't egui's own: `contract.rs` and `example.rs` of `native-components`. It also keeps the tests that name it because
they count its frames or play what can't come from egui.

**What went:** 694 tests, 325 and 369, each with a twin of the same name on egui that stays, by the two lists of nextest.

| Crate | Before | After |
|---|---|---|
| `native-components` | 693 | 368 |
| `mikoshi-preview` | 771 | 404 |

The 404 count two states of places more that walk the page before a merge, `a_chat_beside_the_others` and `an_item_in_a_place_on_a_phone`: a layout is a reason for the
choice too. So it's twenty-two now, and 125 at night.

## Would a fault have been seen by the headless half alone?

Sixteen faults planted in the shared crates, each run against all these tests before the change (`headless` and `egui` are the tests that failed there):

| Fault | `native-components`: headless | egui | Preview: headless | egui |
|---|---|---|---|---|
| a press reaches what is covered | 1 | 1 | 0 | 0 |
| a held key sends again | 9 | 9 | 0 | 0 |
| no ring on a button | 12 | 17 | 138 | 139 |
| a lost release doesn't end the press | 10 | 12 | 0 | 0 |
| what is covered is told to a screen reader | 1 | 1 | 0 | 0 |
| a second press isn't held back | 5 | 5 | 0 | 0 |
| Tab leaves one out | 11 | 11 | 59 | 59 |
| a click sends twice | 109 | 109 | 5 | 5 |
| nobody asks for the frame that shows a hint | 2 | 4 | 1 | 121 |
| a decision is ready at 0.3 s and not 0.5 | 1 | 1 | 0 | 0 |
| a decision is ready a frame late | 2 | 2 | 0 | 0 |
| nobody asks for the frame in which a decision is ready | 5 | 5 | 1 | 1 |
| focus isn't sent back | 122 | 122 | 284 | 284 |
| an Enter that ends a composition sends | 3 | 3 | 0 | 0 |
| a primary button has no legible text | 7 | 7 | 24 | 24 |
| a button is drawn elsewhere | 8 | 8 | 26 | 26 |

The sixteen weren't chosen for what the two drivers do differently, so they say little about that.

No headless test failed whose twin passed. The other way round it happened, most of all with the hint: 121 of
the preview's tests on egui saw that nobody asked for its frame, and one on headless.

## Which faults the chosen states see

The same faults against the 137 walks of a page. The first number is of the first fifteen, before seven more came:

| Fault | The fifteen | The other 122 |
|---|---|---|
| egui's driver has no key for `~` | 10 | 101 |
| a press reaches what is covered | 4 | 21 |
| a held key sends again | 10 | 104 |
| no ring on a button | 15 | 122 |
| a lost release doesn't end the press | 14 | 109 |
| nobody asks for the frame that shows a hint | 0 | 0 |
| what is covered is told to a screen reader | 5 | 21 |
| a second press isn't held back | 0 | 0 |
| a tree tells old rows under the same id | 9 | 19 |
| a decision is ready at 0.3 s and not 0.5 | 2 | 6 |
| a decision is ready a frame late | 2 | 6 |
| nobody asks for the frame in which a decision is ready | 2 | 6 |
| focus isn't sent back | 15 | 122 |
| Tab leaves one out | 14 | 118 |
| an Enter that ends a composition sends | 10 | 108 |
| a click sends twice | 15 | 122 |

The fifteen miss none that the 122 see. Two faults that no walk sees: a hint for which nobody asks a frame, since the walk never rests on a control for that long
(issue 80), and a second press that isn't held back. Other tests see both, by the table above. The walk doesn't look at how a button is drawn, so the last two of that
table weren't its to see.

## What the deletion can still miss

- **A difference between the backends in what the shared crates are told.** The contract keeps one form and one page on both, not each component. A component that
  asks a backend for something the contract doesn't try could work on egui alone, and we would learn it with a second real backend.
- **Events in one frame, in a field.** Neither driver splits a frame. Counted in `once.rs`, a list that is closed and opened in one frame is never shown closed, on
  either. But after something for a field, what means something outside of it waits for the next frame (`Typed::waits` in `native-interaction`). From egui each key comes to
  a field as egui's own event too, and so counts as that. From the headless backend only text and a command do. So an arrow and then Enter in one frame are played in one
  on the headless backend, and in two on egui, as in the app. One test is about that and names the headless window (`adrift.rs`): it holds the rule for a backend that
  edits by the toolkit's keys alone.
- **An exact count of frames.** The headless window draws one frame for each call, and egui's may draw another for its own reasons. What asks for too many frames
  is held by the tests that name the headless window, and by `look:frames` on the real one.
- **The headless backend itself** is now proved by its contract and by few users. It ships nowhere.

**With egui the only half,** its driver panics at a character that egui has no key for. Before, it sent the text alone, which took the modifiers and the repeat of the key before. So `~`
failed 111 of 137 states with nothing that named it. What a person may meet by such a key is still open (issue 361).
