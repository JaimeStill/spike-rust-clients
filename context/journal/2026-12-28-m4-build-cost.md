# Four of native's crates are built without optimization (M4, 0019)

The sixth item of [0019](../../docs/decisions/0019-economical-tests.md): what the build costs, by measurement. Since 2026-12-24 every crate is built at level 1 in `dev`, for tests that
run faster. For some of ours that costs more than it brings.

**Now** `native-components`, `native-http`, `native-design` and `native-egui` are at level 0 in native's `dev` profile. `mikoshi/` stays as it is, and `release` too.

**How it was measured:** on the build machine, held to 4 processors, all tests of a workspace, with only our own crates built again. Seconds to build and seconds to run; each pair is one
run, but for the one marked, whose two parts were measured apart.

| Workspace | As it was | Changed | What was changed |
|---|---|---|---|
| native | 119 + 43 (apart), 114 + 49, 92 + 43 | 43 + 55, 43 + 52, 38 + 52 | the four at level 0 |
| native | | 52 + 55 | `native-components` alone at 0 |
| native | | 79 + 43 | no debug information |
| mikoshi | 125 + 170, 127 + 165 | 105 + 217, 133 + 217 | `mikoshi-domain` at 0 |
| mikoshi | | 105 + 220 | no debug information |

- **Nearly all of it is `native-components`,** whose test program took 99 s of the 119. Built and run by itself it goes from 98 s to 48.
- **Measure the whole, not the crate.** By itself `mikoshi-domain` gained too, from 18 + 4 to 6 + 4, and its workspace lost 27 to 58 s by it: the tests of every crate above run through it.
- **Not worth it either:** `mikoshi-state`, `mikoshi-screens` and `mikoshi-preview` at 0, which run much longer, and three of preview's tests of time fail; four code generation units, 104 s
  to build native against 119; and no debug information, measured once, which would cost a failure its line numbers.
- **Native's crates are built twice,** once for each workspace, 22 of them. The two want different features of the same outside crates, such as `syn` and `serde_json`. Sharing would mean
  joining the workspaces.

**What it does to time:**
- The stress tests run in release, which these lines don't touch: all 18 of native pass on the build machine. The frames are held to their limit there alone, so no test in native's
  ordinary suite measures one.
- The two examples of `native-components` are run in `dev`, as their pages say. A frame of its transcript under held keys, the slowest of twenty, takes 0.71 ms so and 0.56 before on the headless
  driver or on egui, whichever is slower, against a limit of 4 (`a_transcript_keeps_its_pace`, built in `dev`, two runs each). That isn't the time to paint it.

**Not shown yet:** what CI gains by it, where outside crates may be built too, and whether a test with a time comes nearer to its limit on Windows or macOS. The draft's run says both.
