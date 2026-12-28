# 2026-12-28: the page contract's tests cost less, and see more

Of the 3417 test-seconds that CI's Linux job spent for pull request 321, `mikoshi-preview` took 88%, most of it in `contract::page`: each of
133 states goes through every control, by key, click, finger and tool. Every change to a screen runs them, on three systems.

**What the time was,** by callgrind on the slowest, `page::eight_calls_that_wait`: 287 thousand million instructions, 21,897 frames in 264
windows. Half of the frames were `Driver::stand`, which showed 32 frames, one each 16 ms, to let the half second go by after which what can't be taken back
takes a press. Building the page took 38%, seven and a half times a frame. Cutting the icons into triangles took 15 to 17%, and 30% of a state
with less text: each icon, anew in each frame. Laying out text took 6%, opening windows 3%.

- **The time that a person waits goes by as it does in their window.** `Driver::pass` shows the frames that the window asks for, when it asked for
  them, and none besides: the way of a test clock that goes to the next timer, such as Tokio's. `stand` and the wait after a double click are made of
  it. A window that forgets to ask for the frame in which its button comes to take a press now fails, where 32 frames hid that.
- **What the 32 frames could see is a rule of its own,** `stands.rs`, frame by frame, once for each state with a decision: it takes no press one
  frame short of the half second, takes one at it, and no control and no text moves meanwhile. It begins at a real height,
  and then the window is made so high that every decision shows, however the page is laid out. What that brings into view has to stand for its own half
  second. `contract::decisions` does it for each kind of
  decision, a verdict, "always" and the sending, on both backends, and fails where one of them isn't in view. Before, no test here saw that half second become 0.3 or
  0.53 s; only `native-components`' own did.
- **A path that stays is cut once.** The headless backend keeps the last frame's triangles by path, paint and clip (`path::Kept`).
- **The rules' own page is built once a frame** for the two rules that look at it, not twice.

The app's own four builds of the page a frame are another change (`2026-12-28-m4-page-once`), and what the state builds again for each control is
in issue 197.

**Measured** on the build machine, 8 threads, one after the other, the machine shared with others' runs. "Before" is main at 158a1a3a, and "Now" is
c2da58bc, before the rule had its second window height and before main's newer rules.

| | Before | Now |
|---|---|---|
| All contract tests of `mikoshi-preview`, by the clock | 128 s | 96 s |
| Their test-seconds | 1016 | 760 |
| `contract::page`, 136 tests | 685 | 491 |
| `contract::drawn`, 272 | 197 | 170 |
| `contract::low` and `low_alone`, 348 | 132 | 96 |
| The slowest test | 24.0 | 10.9 |
| Instructions of `page::eight_calls_that_wait` | 287 G | 152 G |
| Instructions of `page::an_undo_with_no_answer` | 42.7 G | 30.7 G |

The instructions are callgrind's, which no other run disturbs. What is left is spread: opening 215 windows takes 18% of the second of these, the
app's page 29%.

**Nothing is checked less.** 18 faults were planted before and after, the same list. The same tests see each of them by the same rules, 15 with
the same count of tests, and three are seen by more: the half second that is too short or too long by none before and 10 now, and a window that asks for no frame as it
ends by 7 and not 5, now in the rule of the keys, which comes before the one that saw it. One of the 18 no contract test sees, before or after: a press
on what has just taken another's place. Ten of `native-components`' do. For the new tests seven more faults were planted. Two weren't seen at first, a kept path in another color and one
that is never forgotten, and have a test each now (`path::tests`).

**The tests' own counts are the same.** Each prints what it went through: how many commands were sent, clicks compared, acts followed until the
window rested, controls found and drawn. Those 758 lines are the same before and after, but for the new count of what was followed for the half second.

**A decision that is out of view at a real height** was held by the toolkit's tests alone (`standing::what_shows_as_more_of_the_view_does_has_just_come`
and two beside it). With a fault that counts what comes into view as if it had stood there, the 71 tests of the screens' decisions passed, as did the
138 of the contract's page. Nine of those fail now, by the rule above: `contract::decisions::each_kind_of_decision_takes_a_press_once_it_has_stood` on
egui and on the headless backend, and of `contract::page` `calls_that_wait`, `calls_that_wait_on_a_phone`, `calls_that_are_chosen_on`,
`eight_calls_that_wait`, `a_call_that_was_decided_elsewhere`, `a_call_that_nobody_knows` and `calls_whose_targets_lie_outside`.

**What that rule costs,** both heights together, at a5c537bc by callgrind: 0.8 of the 174 G instructions of `page::eight_calls_that_wait` (0.5%), 0.4 of the
69 G of `page::a_call_that_nobody_knows` (0.6%), and 0.1 of the 36 G of `page::an_undo_with_no_answer`, which has no decision (0.3%). So it takes back
about a fiftieth of the 28% that `contract::page` was made cheaper by. The first and the last of these took 152 and 31 G in the table: the rest of the rise came with
main, whose own rules had grown by then, and wasn't looked into.

**Left:** building the tests with more optimization and splitting them over more machines were allowed and not needed yet. The count of the half
second in `mikoshi-screens`' own walk is issue 327. Its walk meets a choice that a larger window brings into view (seed 368), and yet passed with that fault.
