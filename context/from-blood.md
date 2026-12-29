# What we take from Blood

[Blood](https://github.com/anomalyco/blood) is a young language whose compiler holds some of what we hold by rules. Its version 0.0.25
was set up and tried on 2026-12-27, with a small form of our approval rule in both languages. The app stays in Rust: Blood calls itself early pre-alpha,
and its interface library has no screen reader support on Linux and no input method under Wayland, by its own page.

Jaime decided on 2026-12-27 to do these four, in this order, **after M3's review**. Nothing begins before it.

| | What | How it is tried | It stays if |
|---|---|---|---|
| 1 | **Random tests that shrink what fails.** Ours are seeded walks written by hand, each with dice of its own; one that fails prints its seed and each step | `proptest`, or its state-machine crate, on the approvals' walk (`mikoshi/mikoshi-screens/tests/it/decisions/joining.rs`), once its licence and what it pulls in pass `deny.toml`. A planted fault, before and after | The planted fault comes out as a few steps that can be run again, and the walk takes no longer |
| | *Row 1, as tried on 2026-12-28:* | [Taken over for the four long walks](journal/2026-12-28-m4-walks.md): what took 55, 39 and 35 steps to show comes out in 12 at the most, 12 and 31, in the same time | Not `joining.rs`, whose walk is short |
| 2 | **"The core decides" (C21), held by the linter.** Blood refuses a function that reads a clock it doesn't name | `disallowed-methods` for the clock, files and the network, in a list of core crates that the step's first hour settles: `mikoshi-state` and `mikoshi-domain` to begin with. Our own wrappers, such as `Timestamp::now`, go on the list too, or a read passes through them. Known today: in `mikoshi-state`, two waits (`app.rs`, `kit/bell.rs`) and two reads of the time of day (`service.rs`); in `mikoshi-domain`, `Timestamp::now` itself, and files that `content/` opens. Each moves to a driver, or its page says why it is one | A planted read fails the check, by a wrapper as well, and each exception stands beside its reason |
| | *Row 2, as probed on 2026-12-28:* | Left out. Clippy, with 40 entries (the clock, waits, files, variables, the network and our own wrappers) on the library code of twelve crates, names 15 reads: 4 in `native-view`'s budget of a frame, 4 in `mikoshi-state`, 5 in `mikoshi-domain`, 2 in `mikoshi-screens`, none in the other eight. Each has its reason, so the rule would hold 15 exceptions and refuse nothing | One past fault was of this kind, issue 65: a test's window took more frames on a slower machine, until its budget was counted in steps. A second test that fails now and then for such a read brings the rule back |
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
