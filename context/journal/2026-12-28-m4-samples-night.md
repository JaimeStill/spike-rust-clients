# The samples are built at night (M4, 0019)

`android`, `ios` and `bakeoff` build the samples of M2: an APK and an emulator, a simulator, and a program on three systems. They ran on each pull
request that touched a crate beneath them. Now a pull request builds a sample only when it touches the sample's own folder or its workflow, and the night
builds all three on what `main` then is. Their gates still report on each pull request, since they are required. `pr ready` reads the newest finished run of
each workflow.

**What they found since 22 December,** by the logs of their 14 failed runs:

| Runs | What failed |
|---|---|
| 5 | On iOS, the text that was typed into the simulator never came, or came late |
| 3 | Gradle couldn't fetch a library |
| 2 | On `m3-a11y`, the Android sample's lock file was behind a new dependency |
| 2 | On `m3-focus`, the emulator's script ended with 1. The end of the log doesn't say why |
| 1 | On `m3-organize`, the iOS sample didn't compile after a field had another name |
| 1 | `cargo deny` told of a new advisory |

The break in compiling was on iOS, and `scripts/check/targets.sh` finds such a one in every pull request, since it checks the iOS sample. It checks nothing for
Android.

**What now waits for the night:**

- Code for Android alone. Eleven source files and four manifests name that system, ten and three of them in the platform's crates. Until M6 nothing compiles it before
  a merge that touches no part of the Android sample, so a break is found the next morning.
- `cargo deny` on the three samples, their lock files and advisories with it.
- The Android sample's build after a change in `bakeoff/egui`, which it depends on.

M6 brings the phones back into each pull request. No critical base is held by a sample.
