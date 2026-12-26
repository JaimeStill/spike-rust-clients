# 2026-12-26: a call stays where a person reads it

Issues 262 and 267, and what a press does on a call that is gone.

**The walk's seed 147.** Its call moved by 42 px as a press ended. A person had come back to a side of the session by a press of the
pointer. For the 0.3 s in which a second press may follow, `turn()` held the calls which that side had shown as they left it, so the
arrival waited, and moved the view once the press was over. A side that is come back to takes its calls in at once now
(`follow_step` lets go of `Turned`). A key's press didn't show it, which the first test of this used: it passed with the fault in.

**One rule for when the calls follow the state** (`Sees` in `whole.rs`, with m3-seen):

- *Nothing seen yet,* as on coming to a side: at once. The press that led there takes none, by the half second of `Standing`.
- *The session seen:* once no press is on.
- *A refusal seen:* they go at once, under a press too, and what is let in again waits for the press to end.

**A session opens at the first call's top (267).** Two causes, and each has its own planted fault:

- The first call was brought into view one frame after it came. It is brought in that frame now, and `Cards::is_due` is gone.
- *The window got its size after it had opened,* as one does that a desktop places. What stands over the view was laid out anew, or came out
  of what scrolls (a low window scrolls as one), and lay over the title: 37 px of it at 390 with the largest text, and 94 with other fonts.
  `Cards::fit` brings a call whose top showed back into view when the window, the text's size, or the fonts are others and the view with them. By
  the fonts alone it moved a call by 19 px where nothing had changed, which the preview's contract found.

The test of a call of 26,000 lines passed on the code before this in a window that kept its size, and failed in one that got its size
later. So the second is what 267 saw, as far as a test can tell.

**A call that is gone stays under a press on itself,** and under a key while the focus is in it. It goes by a press or a key elsewhere, by
"Next call", and by scrolling on ([A29](../questions.md)).

**What the long walk found** (300 orders of 60 steps, `joining::stress`), once it looked back over half a second, not one frame:

- *358 and what it counted:* the walk itself was wrong. It counted from four frames after "Next call", where the call had shown since the first.
- *368, a hole in `Standing`:* a call that stood under the window's edge was in the page for long, so as the window was made larger its Approve took
  a press in the very frame that showed it. A desktop that tiles does that with no act of the person's. What comes into view by
  anything but their hand has just come, now, for every control that is final, and for no other. Who scrolls to it waits for nothing, by the wheel,
  the keys or the bar, and one that showed by half has stood.

**What was tried and taken out:** that a list holds on to a part under its rows as it brings it into view, and that what a list brings isn't
counted as the person's own movement. No test needed either.

**What the kept controls cost** (`keep_controls`, at every frame that settles, release, the mean of 1000 in each frame): 3 to 4 µs with one call,
7 to 8 with five, about 150 with fifty, in a session of few messages.

**After the review** (at 0ba687df), three mends, each on the side of a press for nothing, since an approval can't be taken back:

- One point of a control in view counted as seen. Half of it has to have been.
- A wheel still gliding by a point, as the desktop made the window larger, excused whatever that brought into view. The person's
  own scrolling excuses now as much as it brought, and no more.
- `fit` took a call of which a line showed at the lower edge for one that is read, and moved the text that was. It takes one that was in view.

**Seed 30, with main and its first key taken in:** Enter closed the drawer of contexts, and by the same press a call that was gone let go of its room. The
call over it went 273 px down, to the conversation's end. A list keeps no room for what went where it is laid out anew in another width (`Rows` in
`native-view`), and that was the person's own press, so the walk now compares places within one width. Approve waits its half second there too.

**Seeds 147 and 174 have one cause:** both fail with the one line `next.turned.asks.leave()` put back in `places.rs` for `Turned::default()`, and both pass here.

**The walk's counts.** None of 100 to 399 fails, in release, with m3-unseen taken in: over those it chooses 54 times and presses for nothing
381 times. The stress test's least counts, 30 and 200, say only that the walk isn't
empty.

**Planted faults,** each seen: the turned calls kept as a person comes back; a refusal not seen; the call brought a frame late; `fit` never;
as much of the title as the end of a view shows; a press, and a key, on what is gone counted as elsewhere; an answer of somebody else's taken for
the person's; a call moved by anything still standing; no time at all; a view that drifts by a point each frame; what is gone going at once; what comes into view
taken as having stood. After the review: any point of a control as seen, any scroll as an excuse, a view that grows by half a point each frame,
and a line of a call as one that is read. Two were seen by nothing at first: a side come back to by a key alone, which is no press that `turn()` waits for, and the title in a
lower window.

**Left:** Tab within 0.3 s of a press doesn't bring what it goes to into view, nor later (`is_pressed` in `list/rows.rs`). "Always allow" looks disabled
for half a second after each tick of the person's own. At 390 by 500 with the largest text the conversation's few lines reach past the window's
edge, and a call's title can be cut there as a window is made that low: seen in the test's first form, which stops at 600 now.
