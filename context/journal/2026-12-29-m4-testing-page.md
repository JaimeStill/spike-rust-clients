# M4: What the cheaper tests saved (branch `m4-testing-page`)

The numbers behind [the page for the Standards Lab](../../docs/proposals/economical-tests.md), from GitHub's own times for each job and step.

## A pull request

**Before** is pull request 369 at 8f5edb9c, run 52399402304. **After** is draft 390 at 773c4579, run 52432200618, on `main` at 6231e5b2, made for this and closed.
390 changes one blank comment line in each of the seven crates that 369 changed, so its plan names the same seven and the same five that depend on them. Both runs
restored their whole cache on every system.

| | Linux before | after | Windows before | after | macOS before | after |
|---|---|---|---|---|---|---|
| Building the tests, seconds | 469 | 373 | 963 | 394 | 501 | 281 |
| Running them, seconds | 762 | 351 | 1,145 | 158 | 576 | 133 |
| The whole job | 22m55s | 14m21s | 38m43s | 11m58s | 19m48s | 8m49s |
| Tests run | 2,989 | 2,193 | 2,961 | 1,257 | 2,961 | 1,257 |

- From a run's start to its last test job: 38m58s and 14m40s. The first run's macOS job waited six minutes for a machine.
- The three jobs together took 81m26s and take 35m08s. With the phone samples (31m27s in three jobs, which a pull request now builds only for a change of their own) and
  `policy`, all jobs that took more than seconds went from 115m41s to 37m55s.
- **What moved to the night:** on Windows and macOS `mikoshi-screens` and `mikoshi-preview`, which a pull request there neither builds nor runs; on Linux the headless
  halves and the page's states.
- **How much of the saving is only moved,** in seconds saved. The tests are summed over their threads, the builds are by the clock:

  | | Windows | macOS |
  |---|---|---|
  | Tests, in all | 3,918 | 1,331 |
  | of it the two crates that wait for the night | 3,726 (95%) | 1,365 (all) |
  | of it cheaper tests of what still runs | 192 | none, 34 more |
  | Builds, in all | 569 | 220 |
  | of it `native/`, which is still built | 230 | 54 |
  | of it `mikoshi/`, at most the two crates | 339 | 166 |
- **What this can't say:** each was run once, GitHub's machines differ, and the code had grown by a day, so the second did somewhat more work than 369's code
  would have.

## The step for certificates: a cost of the cuts themselves, mended

`trust.sh` runs one test. Before the cuts it took 6 s on Windows and 4 s on macOS (369, run 52399402304). When pull requests stopped building the screens' tests on those two
systems, it was the one step that still built them, for itself: 268 to 364 s on Windows and 360 to 500 s on macOS, in each of the eleven runs of that evening that reached it
with a narrowed plan (373, 377, 380, 381, 382, 384, 385 and 386). Pull request 386 mended it ([its record](2026-12-28-m4-trust-build.md)): 5 s and 2 s (52429669321).

So 386 gives back what the cuts had cost, and saves nothing against the time before them. It was told as a saving at first. Two things to keep: **a gain is measured against
the state before the work began,** and after a cut every step's time is looked at, not only the one that was cut.

## A full run

Machine minutes of all jobs together, by GitHub's times. Some of the first eight ended in a failure, which may have made them shorter.

| When | Runs |
|---|---|
| After a merge, on 2026-12-28, before the work began | 2523eb94 119, 158a1a3a 135, 0ad633ba 154, e86cb6eb and 2b5ead29 158, 76388990 164, 95ae8670 167, 8e6ede7e 170 |
| The same whole run as a night, once the new order had begun | 93824a48 132 (135 by its jobs' own times), 64ecc69c 132, 392b5b9a 127, 8592671d 124, 07eb34d5 127 |

[0019](../../docs/decisions/0019-economical-tests.md) names 154 to 170, from three of the first eight. The nights are all of one evening and of the new order, so they aren't a before and an after: at first
the first two were taken for a before. There was no night until then. What was saved is the run after every merge.
