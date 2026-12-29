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

- The three jobs together took 81m26s and take 35m08s. With the phone samples (31m27s in three jobs, which a pull request now builds only for a change of their own) and
  `policy`, all jobs that took more than seconds went from 115m41s to 37m55s.
- **What moved to the night:** on Windows and macOS `mikoshi-screens` and `mikoshi-preview`, which a pull request there neither builds nor runs; on Linux the headless
  halves and the page's states.
- **What this can't say:** each was run once, GitHub's machines differ, and the code had grown by a day, so the second did somewhat more work than 369's code
  would have.

## The step for certificates: no gain

`trust.sh` took 275 s on Windows and 407 s on macOS in pull request 386's first run (52423650874), and 5 s and 2 s at its last (52429669321). That was taken for a saving at
first. It wasn't one: on `main` before 386 the step took 6 s and 2 s (52427952059), and 6 s and 4 s in 369 (52399402304). 386's own first form had
changed how four crates are built, so that this step no longer shared the tests' build and made its own; its last form mended that before it merged. **A pull
request's gain is measured against `main`, not against its own earlier run.**

## The night

Minutes of machine time for all jobs, at each commit: 93824a48 132 and 64ecc69c 132 before; 392b5b9a 127, 8592671d 124 and 07eb34d5 127 after. That is no
measured gain, by one run each.
