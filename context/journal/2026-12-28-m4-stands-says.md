# The rule of what waits says what it reads (M4, 351's review)

The rule that what can't be taken back stands for half a second is kept frame by frame by `stands.rs`, in `native-contract`. The review of 351 (a392fe) had four wishes:

- **Its words said that a press is held, and it presses nothing.** It reads what the window tells whoever paints it. It says so now, and names the tests that press:
  `standing.rs` in `native-components`.
- **A state passed with one decision followed, however many it had.** Each of the eight states with decisions now says its own number, 25 in all. So one that comes later than
  the first eight frames, which the rule doesn't follow, is missed by its state.
- **What a window shows less than half of was left out silently.** Now it fails where even the high window doesn't show it. It failed at once: with eight calls that wait, the last
  one was at 3,155 points and the window 3,000 high, so nobody had followed it. The window is 6,000 now.
- **The rule's name** says what is told, and not what waits.

All 147 states keep this one rule together in under 2 s.
