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
  `Cards::fit` brings a call whose top showed back into view when the window, the text's size, or the fonts are others.

The test of a call of 26,000 lines passed on the code before this in a window that kept its size, and failed in one that got its size
later. So the second is what 267 saw, as far as a test can tell.

**A call that is gone stays under a press on itself,** and under a key while the focus is in it. It goes by a press or a key elsewhere, by
"Next call", and by scrolling on ([A28](../questions.md)).

**What the long walk found** (300 orders of 60 steps, `joining::stress`), once it looked back over half a second, not one frame:

- *358 and what it counted:* the walk itself was wrong. It counted from four frames after "Next call", where the call had shown since the first.
- *368, a hole in `Standing`:* a call that stood under the window's edge was in the page for long, so as the window was made larger its Approve took
  a press in the very frame that showed it. A desktop that tiles does that with no act of the person's. What comes into view by
  anything but their hand has just come, now, for every control that is final.

**What was tried and taken out:** that a list holds on to a part under its rows as it brings it into view, and that what a list brings isn't
counted as the person's own movement. Neither was needed by any test.

COST

PLANTS

**Left:** Tab within 0.3 s of a press doesn't bring what it goes to into view, nor later (`is_pressed` in `list/rows.rs`). "Always allow" looks disabled
for half a second after each tick of the person's own. At 390 by 500 with the largest text, the conversation's few lines reach past the window's
edge, so a call that a window made that low can have its title cut there until the page is scrolled.
