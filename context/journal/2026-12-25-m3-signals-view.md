# 2026-12-25: the signal flow (F1 to F5)

**The Signals view shows how one ingest job crosses the layers:** the choice of a job, how the read stands, the queue and the
retries on a line each, and the job's lanes on one axis. The Events button opens every event that was read. It is the first whole
view built on the new foundation, by `Body::lay` and `Layout` alone.

- **What a component knows and what the client knows:** `Waterfall` (`native-components`) lays and paints lanes on an axis and knows
  no word of the client. Which lanes there are, and what they say, is the domain's.
- **The clock is the feed's.** `Feed::now` gives the time, once a frame, and the state says how long all of it stays as it is
  (`Shown::stays`). So a wait that is counted asks for one frame a second, and at rest, once the read is lost, or in another
  view, none is asked for: `signals::a_wait_is_counted_a_frame_a_second_and_at_rest_none_is_asked_for`.
- **A tool hears** how the read stands, once, as it changes, and never an event or a second. It reads a lane as "queue, from 100ms to
  400ms", and one that goes on as "from 0s, goes on".
- **Nothing over the lanes moves** as events come, with no retry and with 13, before the first job and after it. A line that has
  no room is cut, and all of it is its hint.
- **A click while rows arrive is the row's it was pressed on,** at both ends of a list. The mend is the list's (`List::hear_press`): it
  holds a row from the press until the pointer lets go. Once it lets go, the end is followed again if nothing came meanwhile, and
  not where the press gave the focus to a row that shows, since that would go out of view.
- **Issue 221:** Send has the mark of what is under way from the press on, and after a second the line under the conversation says that
  the calls are being read again. A tool that asks has the reason from the start.

- **A thousand jobs to choose from cost 8 ms a frame,** twice the gate, when it was first measured (`contract::stress::
  frames_keep_their_pace_where_they_cost_most`, in release), after this slice had already written that it wasn't the slowest. A page is built
  about five times in a frame, and each made every option three times, two of them only to learn that the choice is there and what leaves
  it. The state now answers those without the options (`State::left_by`, `has`), and only the option that shows closed has its short form:
  2.0 ms, and 3.0 with the events open. What is left is a gap beneath the screen: a select's options are made whole for every page, where a
  list's rows are asked for (`Many`).

**On the experiment's own Mikoshi** (`live::the_signal_flow_is_read_from_the_end_and_on_from_where_it_broke`, twice): the read began at the
relay's end. The connection was cut, a second small file was sent and read meanwhile, and once the way was open again its whole job showed, with
no gap and by a request with `Last-Event-ID`. The two contexts and four items of the two runs were deleted by their ids. The screen itself
was not looked at on the real service: the test is of the client by its commands.

**Whether the foundation pays:**

| What | Count |
|---|---|
| Lines, without tests | `screen/signals.rs` 263, `screen/events.rs` 420, `native-components/src/waterfall.rs` 182, the preview's `signals.rs` 97 |
| Stopped by the compiler | 11 errors, each a slip of writing (a wrong argument, a moved value, a name that was taken), none of the design |
| Stopped by the contract | 5: the count of events had no width beside a long standing; an empty list was declared and not shown; it was told outside of the page; the foot of the upload dialog painted words that its page didn't have (by this slice's change); a cut line's hint, which the contract took for a fault and now allows |
| Stopped by Clippy | 9: an `expect` in the events' rows, a loop over a whole iterator, and seven `unwrap` in tests. None was a fault a person would meet |
| Found by eye | 4: bars that didn't fill their track, a closed choice that cut the time before the name, and what moved as the first job came, which the lead saw in the first pictures; and Send's mark, which touched its name |
| Found by the measure of frames | 1, below |
| Found by my own tests | 3: the first form of the list's mend followed the end after a click on a link, moved a finger's scroll by 4 points, and lost its row where the oldest go as new ones come |
| Found by the contract after the merge of 226 | 1, in the preview: it chose a job under the open events' dialog, which was refused, and the notice of that had stood in the state unseen |
| Found by an older test | 1, older than this slice: a path that something else was already reading was taken for a new one (`fresh.rs`; the walk in `focus.rs`, seed 15) |
| Found on the real service | 0 |
| Done by hand that a crate should do | 2: the events' rows place their own words, since a list's row has no `Layout`; the dialog knows by name that this body is a list |

- **`Body::lay` and `Layout` served.** They lacked paint for a part that does nothing, as a track, and have it now.
- **The page's order is said once for the lanes and not for the rest:** what is over the lanes is declared in one order and laid in rows that
  name each part again. The contract holds the two to each other.
- **The guide was enough for the view.** It said nothing of a clock, or of a dialog that holds a list. Both are in it now.

**What differs from the web:** "relay to client", since this is no browser; a lane's summary under its track where the window is
narrow; "Reading live" beside the count; "Try again" where the read broke down; the choice of a job shows the time without the
day while it is closed; an event's members in two columns, whole, where the web cuts them; one Close in the events' dialog, not two; lanes
in small bold; no hint on a bar for how long it lasts. The events aren't a live region, by the brief: the web's log is.

**What stays open:**

- A row that opens can't say so by `expanded`, as any button (issue 217): it says "data hidden" in its description.
- A connection that breaks is said only after five tries in a row, about 15 seconds: until then the line says "Reading live". That is the
  reading's own rule (`Reconnect`), as for the stages.
- The banners scroll with the view: nothing holds in place over what `Body::lay` scrolls.
- What issue 179 says of the domain's limits is as it was.

**Evidence.** Each new test was seen failing by a fault of its own, in four runs. Three things came of that. Two tests saw nothing at first:
one of what counts as the very top, which matters only to a view with pieces and is tried there now (`holding::
what_counts_as_the_very_top_is_the_top_again_once_the_view_goes_elsewhere`), and one of the path that something else reads (`fresh::
a_path_that_is_read_for_something_else_as_an_event_comes_is_read_once_more`), which now has another reader in it. And two were stopped by the
layout before they came to what they try, so they were run again without that fault.

Captures, each at 1280 and 390, light and dark: `.state/shots/preview/sg-signals/`, `.state/shots/preview-built/sg-*/` for each state and for a
window 360 high, and beside the web's in `.state/shots/sg-pairs/`.
