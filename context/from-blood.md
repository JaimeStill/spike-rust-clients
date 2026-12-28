# What we take from Blood

[Blood](https://github.com/anomalyco/blood) is a young language whose compiler holds some of what we hold by rules. Its version 0.0.25
was set up and tried on 2026-12-27, with a small form of our approval rule in both languages. The app stays in Rust: Blood calls itself early pre-alpha,
and its interface library has no screen reader support on Linux and no input method under Wayland, by its own page.

Jaime decided on 2026-12-27 to do these four, in this order, **after M3's review**. Nothing begins before it.

| | What | How it is tried | It stays if |
|---|---|---|---|
| 1 | **Random tests that shrink what fails.** Ours are seeded walks written by hand, each with dice of its own; one that fails prints its seed and each step | `proptest`, or its state-machine crate, on the approvals' walk (`decisions::joining`), once its licence and what it pulls in pass `deny.toml`. A planted fault, before and after | The planted fault comes out as a few steps that can be run again, and the walk takes no longer |
| 2 | **"The core decides" (C21), held by the linter.** Blood refuses a function that reads a clock it doesn't name | `disallowed-methods` in the core crates, for the clock, files and the network. `mikoshi-state` reads the clock itself in two places, `app.rs` and `kit/bell.rs`, both to wait; those move to the driver, or say why not | A planted read fails the check, and no core crate needs a list of exceptions |
| 3 | **Tests that can't have changed aren't run again.** Today a change runs every test of the crates it touches, and of those that depend on them | First measure where a check's time goes now. Then a day's trial: a test program that passed, and is the same to the byte, with the same files, variables and tools, is left out on a machine of ours. CI runs all of them | The time saved is real over a day's changes, and a planted fault in each kind of input is never left out |
| 4 | **A short guide for agents, made from the code:** the signatures of the `native-*` crates, so that an agent neither guesses nor reads whole files | With M6's standard, so that another project can use it | Agents read less and get fewer calls wrong, counted on the same task with it and without |

**The danger is in 3.** A test that is left out wrongly says "passed" and isn't. What a test reads besides its program (a fixture, a
font, the clock, a service) has to be known first; one whose inputs aren't known always runs.

**What can't be taken over** is Blood's checking of one definition at a time: Rust compiles a crate at a time. Small closed
crates are our way to the same end.

One old log is why 3 is worth a trial: in a whole check on the laptop during M3, compiling the tests took 34 seconds, and running them 289. The build
of the tests has changed since.
