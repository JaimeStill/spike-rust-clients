# native-components is built without optimization (M4)

The last of six ways to make the tests cheaper that Jaime asked for on 2026-12-28: what the build costs, by measurement. Since 2026-12-24 every crate is built at level 1 in `dev`, for
tests that run faster. For `native-components` that costs more than it brings.

**Now** that one is at level 0 in native's `dev` profile. `mikoshi/` stays as it is, and `release` too. And the trust store's test builds no more than the tests before it
([its page](2026-12-28-m4-trust-build.md)).

**How it was measured:** on the build machine, held to 4 processors, all tests of a workspace, with only our own crates built again. Seconds to build and seconds to run; each pair is one
run, but for the one marked, whose two parts were measured apart. The machine does other work too, which shows in the pairs that differ.

| Workspace | What was changed | Runs |
|---|---|---|
| native | nothing | 119 + 43 (apart), 114 + 49, 92 + 43, 92 + 44, 122 + 54, 93 + 43 |
| native | `native-components` at 0 | 52 + 55, 49 + 48, 49 + 48, 49 + 48 |
| native | that, `native-http`, `native-design` and `native-egui` at 0 | 43 + 55, 43 + 52, 38 + 52 |
| native | no debug information | 79 + 43 |
| mikoshi | nothing | 125 + 170, 127 + 165 |
| mikoshi | `mikoshi-domain` at 0 | 105 + 217, 133 + 217 |
| mikoshi | no debug information | 105 + 220 |

- **From 135 to 176 s down to 97 to 107.** The test program of `native-components` took 99 s of a build of 119. Built and run by itself the crate goes from 98 s to 48.
- **The other three were in the first draft and are out** (386's review). They bring some 5 s more, less than two runs of the same thing differ by, and `native-http` has tests with a time.
- **Measure the whole, not the crate.** By itself `mikoshi-domain` gained too, from 18 + 4 to 6 + 4, and its workspace lost 27 to 58 s by it: the tests of every crate above run through it.
- **Not worth it either:** `mikoshi-state`, `mikoshi-screens` and `mikoshi-preview` at 0, which run much longer, and three of preview's tests of time fail; four code generation units, 104 s
  to build native against 119; and no debug information, measured once, which would cost a failure its line numbers.
- **Native's crates are built twice,** once for each workspace, 22 of them. The two want different features of the same outside crates, such as `syn` and `serde_json`. Sharing would mean
  joining the workspaces.

**What it does to time:**
- The stress tests run in release, which this doesn't touch: all 18 of native pass on the build machine. The frames are held to their limit there alone, so no test in native's
  ordinary suite measures one.
- The two examples of `native-components` are run in `dev`, as their pages say. The time that one frame in twenty of its transcript goes over, under held keys, is 0.71 ms and was 0.56, on
  the slower of the headless driver and egui, against a limit of 4 (`a_transcript_keeps_its_pace`, built in `dev`, two runs each, with the four crates at 0). That isn't the time to paint it.

**In CI, with the four crates at 0** (run 52423650874, one run, beside the last night, 52418506668):
- Native's build took 1m43s on Linux, 2m10s on Windows and 2m05s on macOS, against 2m51s, 4m30s and 5m26s. That run found every outside crate in the cache and the night didn't, so how much of
  it is the crates' is not known.
- The contracts that a component's page keeps got slower, the longest from 16 to 35 s on Windows, 12 to 33 on macOS and 10 to 31 on Linux. nextest calls a test slow at 60.
- The two tests of `native-http` that hold a time under 500 ms (`silence_is_counted_while_the_reader_is_away`, `a_wait_to_reconnect_is_counted_across_cancelled_reads`) passed on each system. They
  don't say how near they came, but beside their own pauses they took 271 ms at most in all, on macOS, 119 on Linux and 96 on Windows. The crate is at level 1 again.
