# 0019: Tests and checks that earn their time

Settled on 2026-12-28. Jaime asked for it as a critical priority: to "overhaul the entire test and check suite to be fast, efficient, and cover all
of our critical bases", with what comes of it written so that the Standards Lab can use it. The rules are C10 of [the standards](../../STANDARDS.md),
and what must never fail is [a list of its own](../critical-bases.md).

## What was measured that day

| | |
|---|---|
| Tests in a full run on Linux | 2,886, taking 3,536 test-seconds |
| Of those, the contract that tries every control on each state of the screens | 761 tests, 70% of the time; its walk of a whole page alone 137 tests and 51% |
| What one fault did | It failed 111 of 158 stress tests with one message; another failed 51 on a Mac with one message, and was the test's own |
| A pull request that changes the app | 19 to 45 minutes on each of three systems. On Windows, in one run, over 11 of 29 were building the tests |
| The same tests again | Once by the author before handing back, and once on `main` after each merge, 154 to 170 machine minutes in three runs looked at |
| `main`'s stress tests | Failed from 18:12 until the evening while merges went on, since nobody had to look |
| Failed runs of pull requests since 20 December in which Linux passed | 23. What Windows and the Mac found: compiling, files, the network, the keyboard, and once a player that came to rest differently |

The guard of what a person can lose is not what costs. The state's 551 tests, where most of it is held, take 192 seconds. What costs is one proof
repeated: a rule of the toolkit proved again on each of 137 states, each time over the whole frame of the app.

The audit's plainest finding is about the lead. A lane for heavy jobs, another machine and a plan of what to run were built around a slow walk, and
nobody had asked for a week why it was slow.

## The decision

1. **A behaviour is proved once, where it is decided.** A rule of the toolkit is proved on a small program, and a screen proves only what it adds. The
   contract's walk takes the controls that a state adds, and the frame of the app once for each width.
2. **What ships is tested.** The headless backend keeps the components' contract and their example, which is what shows that the interface isn't
   egui's own. The screens are proved on egui.
3. **Where a test runs follows what it can find.** A pull request runs what it touches: on Linux all of it; on Windows and the Mac it builds and lints
   all, and tests every crate but `mikoshi-screens` and `mikoshi-preview`. Most of the time goes there, and since 20 December Windows alone failed
   nothing in them, and the Mac alone three times: a name that was taken, a player's rest, and a rule of the contract that was itself wrong. Each night the newest `main` runs whole on all three, stress tests included, and a red night is the next
   thing mended. Nothing runs whole after each merge, nor before CI by the author.
4. **What may come in any order is a property,** drawn at random, shrunk when it fails, and the failure kept as a test of its own. What is small enough is
   gone through whole instead.
5. **A test waits for nothing.** Time is handed to it, and it writes to a folder of its own. One that needs a real device, a real program or a real wait is a
   system test, and runs at night. A test that fails now and then is mended or taken out within the week, and is never tried again until it passes.
6. **A test goes to the night before it is deleted,** unless what it proves is named elsewhere. Suites that were cut by coverage alone missed up to half of the
   builds that really failed, in [one study](https://mir.cs.illinois.edu/gyori/pubs/issta18.pdf).

## What stays though it costs

- **A new test is seen to fail once,** by a planted fault. The lead doubted it, since no study of it was found. The records speak for it: weak tests came
  out in 4 of 28 plants, 4 of 24, 1 of 18 and 1 of 19, and once 94 tests that passed with no text drawn. Several go into one build.
- **The exhaustive walks of what is deleted,** in the state, where they are cheap.
- **Lint and build on every system,** since that is most of what the other systems found.

## What goes

- Mutation tests at the end of each slice, which 4 of 85 journals name. They run once a week, on the files that hold the critical bases.
- More tests of our own scripts. The plan of what to run, the bounds on heavy jobs and their guard keep theirs.
- Rounds of review beyond one, and one look at the mends.

## What is given up

A fault that shows only on Windows or the Mac outside the crates that meet the system, or on one state together with the app's frame, is found by the next
morning and not before the merge. So is one that two pull requests make together. What the list of critical bases names runs before the merge.

## How it is judged

By the same figures, taken again when it stands: the test-seconds of a full run, a pull request's minutes on each system, the machine minutes of a day,
and what the nights found that a pull request had let through. If a night finds a fault of a critical base, its test comes back before the merge.

Taken from others, with their evidence, by a review of practice on the same day: tests by what they may touch and not by set shares; pairs of factors
before all of their product, since one or two together set off [70 to 97% of faults](https://csrc.nist.rip/groups/SNS/acts/documents/TSE-0172-1003-1.pdf) in
four fields; and waiting on time as [the first cause](https://huang.isis.vanderbilt.edu/cs8395/paper/flakytest.pdf) of tests that fail now and then.
[What was learned from Blood](../../context/from-blood.md) comes in with 4, its first piece. Its third, leaving out a test whose inputs are the same to the byte,
waits until these cuts are measured, since they may leave little to save.
