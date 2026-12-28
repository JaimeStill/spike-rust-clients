# 2026-12-28: a call that is gone stays while it shows

A call that waits no more keeps its card and says so, so that no other choice comes to stand where its own was. Once the person pressed
something else it went, though, where the next call was in view. That was to hold its place, and at times it couldn't.

## What was wrong

A call goes, the person clicks elsewhere or presses a key, waits, and presses where its choice was. Another call was chosen by that. The
half second of a choice that can't be taken back doesn't help, as that one had stood there for longer. Nothing was sent: that takes Decide.

- **In a short conversation** the list has less over it than the card is high, so it can't scroll back by as much, and the next call comes up.
- **With a call above it in view** the list holds on to that one, and what stands beneath comes up.

It came with the rule itself, in M3's approvals of 2026-12-26 (`keeps_gone`).

## What it is now

The card stays while any of it is in view and another call waits, whatever is pressed. Out of view its room goes, which the list always has to
give back. Where none waits it goes once the person has pressed something else, as before.

**The price:** where the whole session fits in its window, there is no scrolling the card away. It stands there until the calls that wait are
decided.

## Evidence

| What | Test | The fault planted, which it caught |
|---|---|---|
| What is pressed after it went moves nothing, and a press there chooses no other | `nothing_pressed_once_a_call_has_gone_brings_another_s_choice_there`, in conversations of 1 and of 20 turns | the old rule: in a sweep of 216 positions, 6 chose another call |
| It stays also by a line at the edge | `a_call_that_is_gone_stays_while_a_line_of_it_shows` | it stays only while enough of it is in view |
| Its room goes out of view, by the wheel either way and at both ends, and nothing moves by it, nor as the window is made another size | `a_call_that_is_gone_gives_its_room_back_out_of_view_and_moves_nothing` | the list doesn't make up for it in a frame where the person scrolls |
| A call that changed shows what it is given now, beneath the card of the one that was read | `a_call_that_changed_shows_what_it_is_given_now_in_the_width_there_is_now`, which asked before that the old card goes | |

## How it was found

By the way, and by a wrong turn: a walk that had been cut to fewer steps said that one choice took the place of another. That one was the walk's
own mistake, as Space had scrolled the page. Reading the code for a cause turned up these two, and neither was believed until a test had failed.

## Not done

- When the last call out of view goes, the line "Next call" goes with it, and at the top of a short conversation all of it moves up by 39 px: issue 346.
- A call that the person answered goes at once, as they know why. If one press comes to decide without Decide after it, that has to be looked at again.
