# 2026-12-25: the foundation looked at whole, once

Three who built none of it read the crates as a stranger would, the tests, and CI with our scripts and what is done by
hand, on e19af74 and the records after it. Two engineers mended (pull requests 201 and 202; the scripts' own entry is
[here](2026-12-25-m3-review-factory.md)). From the first reader to the last merge: 23:56 to 02:10. A finding counted only
if it removes something, makes something faster, or prevents a mistake that was made.

## What was found, and what became of it

| Found | Now |
|---|---|
| Each file of the screens' tests had its own helpers for a press, a wait and a look, and they had drifted | One harness, `mikoshi-screens/tests/it/support`: about 690 lines fewer, and that crate's tests take 9.5 s and took 22.5, by its engineer's report |
| A stress test that fails in `native/` ended the run before `mikoshi/`'s 98 ran | Both run, and the step fails at the end with the first failure's code |
| The 4K path's measure failed on main once (8.15 for a limit of 6): it was compared with work that takes no memory | Both sides take memory alike, by turns; once drawn is 0.9 to 1.19, twice 2.06 to 2.27, the limit 1.6 |
| A shipped program could ask for a test's door in `native-egui` and pass every check | `deps.sh` reads each app's resolved graph |
| Two tests that nothing ran | `ignored.py`: an ignored test names what runs it. `mise run live` runs those against the stack |
| Nobody could write a screen from the crates' pages alone | An example, `native-components/examples/notes`, the first program on these crates that isn't Mikoshi, and a page on adding a view |
| 33 of 36 worktrees were merged and stood, and the lead broke its own limit on builders by hand | `worktree:new` refuses a third; `worktree:done` removes what is merged, and lists first what git ignores there |

**The example was worth more than any reader's finding.** Writing it met three mistakes that nothing told of, and three
things needlessly hard. They became [checkpoint C](2026-12-25-m3-page-once.md).

**A pull request's wait** is 17 minutes, by the first that began from main's own cache (208, from its first job's start to
its last one's end), and was about 26. By the checks' own times, `gh pr checks 208`. The Android
emulator and Windows' tests now end together; the samples' caches are issue 206.

## What went wrong

- **The lead gave a cause that its own numbers refuted.** The iOS sample's typing was lost twice (runs 51730260657 and
  51740052672), and the lead wrote that typing in one burst was why, with eight passing runs beside it that had typed as
  fast. The reviewer looked, and found the keyboard service's lost connection, which only the failing run had. The mend is
  a trial, and says so; a third failure asks whether that sample should hold up a merge.
- **"GitHub's wait is 15 minutes" was one job's time.** Android's had become the longest. A wait is counted from the first
  job's start to the last one's end.
- **The first shared harness was laxer than most of what it replaced:** it always gave a frame that a window must ask for.
  The review saw it. Made strict, it sees one lost wake of six that were planted; the rest are issue 204.

## Left, as issues

203, 204 and 205; 206 for the samples' caches; and one for the small ones: 212.
