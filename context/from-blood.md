# What we take from Blood

[Blood](https://github.com/anomalyco/blood) is a young language whose compiler holds some of what we hold by rules. Its version 0.0.25
was set up and tried on 2026-12-27, with a small form of our approval rule in both languages. The app stays in Rust: Blood calls itself early pre-alpha,
and its interface library has no screen reader support on Linux and no input method under Wayland, by its own page.

Jaime decided on 2026-12-27 to do these four, in this order, **after M3's review**. Nothing begins before it.

| | What | How it is tried | It stays if |
|---|---|---|---|
| 1 | **Random tests that shrink what fails.** Ours are seeded walks written by hand, each with dice of its own; one that failed printed its seed and each step. **Done on 2026-12-28**, for the approvals' walk | A few lines of our own that cut a walk that fails ([`shrink`](../native/native-fixture/src/shrink.rs)), by delta debugging. `proptest` was tried beside it: it passes `deny.toml` and brings nine crates, and with a quick generator of ours it found two of three planted faults where our own dice found all. That is no verdict on the crate | It stays: walks that failed at steps 10 to 53 come out as 5 to 15 steps that can be run again, and a walk that passes takes no longer ([the numbers](journal/2026-12-28-m4-shrink.md)) |
| 2 | **"The core decides" (C21), held by the linter.** Blood refuses a function that reads a clock it doesn't name | `disallowed-methods` for the clock, files and the network, in a list of core crates that the step's first hour settles: `mikoshi-state` and `mikoshi-domain` to begin with. Our own wrappers, such as `Timestamp::now`, go on the list too, or a read passes through them. Known today: in `mikoshi-state`, two waits (`app.rs`, `kit/bell.rs`) and two reads of the time of day (`service.rs`); in `mikoshi-domain`, `Timestamp::now` itself, and files that `content/` opens. Each moves to a driver, or its page says why it is one | A planted read fails the check, by a wrapper as well, and each exception stands beside its reason |
| 3 | **Tests that can't have changed aren't run again.** Today a change runs every test of the crates it touches, and of those that depend on them | First measure where a check's time goes now. Then a day's trial: a test program that passed, and is the same to the byte, with the same inputs, is left out on a machine of ours. CI runs all of them | The time saved is real over a day's changes, and a planted fault in each kind of input is never left out |
| 4 | **A short guide for agents, made from the code:** the signatures of the `native-*` crates, so that an agent neither guesses nor reads whole files | With M7's standard, so that another project can use it | Agents read less and get fewer calls wrong, counted on the same task with it and without |

**The danger is in 3.** A test that is left out wrongly says "passed" and isn't. What a test reads besides its own program has to be
known first, by watching what it opens and starts and not from a list written by hand:

- files, fixtures and fonts, variables, the zone and the locale;
- **another program that it starts,** such as the one that plays a video or reads a PDF, which can change while the test's own doesn't;
- the machine beneath: the system's libraries, the graphics driver, the kernel.

One whose inputs aren't known always runs, and so does one that rests on timing or on a service: a pass that is kept would hide a race for
good, as in issue 313. Bazel and Buck keep results so, by a hash of what a test declares; the trial begins from how they do it.

**What can't be taken over** is Blood's checking of one definition at a time: Rust compiles a crate at a time. Small closed
crates are our way to the same end.

One old log, which isn't in the repository, is why 3 is worth a trial: in a whole check on the laptop during M3, compiling the tests took 34 seconds, and
running them 289. The build of the tests has changed since.
