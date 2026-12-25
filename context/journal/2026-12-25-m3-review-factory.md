# 2026-12-25: after the design review, CI and the scripts

**The measure that failed on main wasn't one slow moment.** In run 51720613836 all five medians of the 4K path were 30 to
31 ms, where the rasterizer alone took its usual 3.7 to 4.0; the same commit, run again, gave 18.7 to 19.2 and passed at
4.92 of 6. A frame takes some 30 MB of new memory, and the rasterizer alone, timed beside it, took none, so what slows
memory slowed one side. Beside another build, here, it gave 5.72, and the icons failed at 6.07. Both sides now take
memory alike and are timed by turns, the least of 200 (`stress::a_path_as_large_as_a_4k_window_takes_a_few_frames`).

| Times what the work takes once | the 4K path | icons |
|---|---|---|
| this laptop, also beside 14 processes that copy memory | 0.90 to 1.10 | 1.06 to 1.10 |
| three of GitHub's machines, five runs each | 1.02 to 1.19 | 1.04 to 1.11 |
| all drawn twice (planted) | 2.27, fails | 2.06, fails |
| only rasterized twice (planted) | under the limit of 1.6: not seen | fails |

A first form, whose meshes were moved where a frame copies them, gave 1.37 on GitHub's machine and 1.13 here.

**The test jobs' time,** a plan of everything, in seconds. The first two columns are single runs before; the last two are
pull request 201, whose first run had no cache to start from, and whose second had its own.

| Test job | 51695154141, part of a cache | 51720613836, main | no cache | cache, not saved |
|---|---|---|---|---|
| Windows, whole | 1,901 | 1,224 | 1,821 | **897** |
| its test step | 1,484 | 948 | 1,499 | 748 |
| building native/, then mikoshi/ | 675, 451 | 207, 440 | 607, 472 | 160, 320 |
| saving the cache | 157 | 127 | 41 | 0 |
| macOS, whole | 1,307 | 976 | 1,130 | 764 |
| Linux, whole | 1,039 | 1,086, no cache found | 1,195 | 715 |

**What a merge waits for is Android's workflow now, 19 to 21 minutes** where it was Windows' job, 25.6 on pull request 198.
On pull request 201 Android took 1,281 seconds, then 1,150: its emulator 802 and 923 of them, after the build of the
packages, 452 without a cache and 203 with the one that the first run had saved. So Windows' gain is worth some five
minutes of a merge's wait, and not the ten that its own job lost since. The phones' and the sample's caches stand in each
pull request's own scope, since main never runs those workflows (issue 206).

- Windows' cache is 560 MB, from 1,467. By line tables alone a build from nothing was no faster on Windows; what gains
  is the smaller cache, that it isn't saved, and that main's is there. The times of single runs differ by some 20%.
- The first run of main after the merge starts from nothing, and so does each pull request until that has ended.
- **The platform's crates are built a second time for mikoshi/** by their paths: Cargo hashes a crate's folder relative to
  its workspace, and native/ lies outside mikoshi/'s. Five crates from outside had other features too (`image`, `zbus`,
  `uuid`, `zune-jpeg`, `serde_json`). With those made alike, all 375 shared units matched by Cargo's own graph, and still
  every native-* crate was compiled again: 66 of 503 seconds of work, 13% of that build. One workspace would end it, and
  undo [0008](../../docs/decisions/0008-foundation-corrections.md); it was left.

**The iOS simulator lost typed text twice,** in runs 51730260657 (pull request 200) and 51740052672 (202), each time with
"the app never printed field" and all 17 characters typed at once.

- **What the second run's log shows:** 38 key events reached the app's process within 50 ms, from 06:38:02.034; two more
  had come 10.6 seconds before. At 02.226 the keyboard arbiter logged `failedConnection`, at 02.227 the first responder was
  resigned, at 02.260 the text session ended, and at 03.329 UIKit's keyboard queue timed out. The next session began at
  09.544, so iOS had none for some seven seconds. The app printed "Hello from CI" and nothing after it.
- **Why the connection failed isn't known.** The burst isn't what differs: runs 51739068258 and 51736312129 had the same
  one, and the whole text came. A busy machine is a guess. The first run's system log is gone, so whether it failed
  alike can't be shown.
- **A trial, not a mend of a known cause:** `bakeoff/egui-ios/ci/simulator.sh` types one character, waits 15 seconds, by
  that one run's gap, and then types four more pieces, each once the app has printed all before it, within 120 seconds
  for the whole. None is typed again. A failure names the piece, and how often the log has the two signs above. With
  stand-ins for the simulator's commands, a lost piece failed by its name; on a simulator only the pull request's run
  tells.
- If it fails a third time, the typing isn't mended further: the question is then whether this sample's job should hold up
  a merge at all.

**`mise run live`** ran 15 tests on our own Mikoshi, one at a time, in 11 seconds; all passed. The three that ask its agent
take `--agent` and weren't run: the gateway says which side answered to the service alone, so a paid answer couldn't have
been seen.
