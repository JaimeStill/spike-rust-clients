# 0009: Tighten the way of working, then build screens

Settled on 2026-12-22 by the lead session with Jaime, after a pause Jaime asked for and three reviews: of the goals and
the path, of the standards and the records, and of the code, the tests and CI.

## What the reviews found

The foundation holds: its layers, its state, and what protects a person's work. The churn came from four causes.

1. **Required tests measured the machine.** The contract's frame-time rule asserted 40 ms in a debug build beside other
   tests, and turned main red at 40.859 ms. The contract tests over whole screens are most of the suite's time, 218 to
   446 s of the client's on CI's three systems, and grow with each screen.
2. **Operations of our own had several owners** (C14): copying the work to build it elsewhere, the stand-in service,
   the phone samples' lock files, starting heavy work, and working rules written in up to four places that disagree.
3. **Work was cut by fault and not by screen.** 6 of 94 parity rows had passed, and what could still overturn the choice
   of egui was untried.
4. **Nothing said what proves a rule or ends M3,** so no rule of the draft standard was promoted.

The same morning a mutant that sent empty pieces for ever took all the machine's memory, and the system closed the
person's open programs. That was the second cause again: heavy work started from a dozen places, and none bounded its
memory.

## The plan

**A. Finish** pull requests 70 and 71.

**B. Tighten,** one concept, each item mended at its source:

- Heavy work has one owner, `.agent/scripts/bounded.sh`: one at a time, within a time and a memory.
- Speed is measured in release, among the stress tests; the suite asserts no time of a frame.
- A screen's page rules (order, keys, clicks, what is told) run once for each state of it; its drawing rules, on each
  backend.
- One stand-in service, in `mikoshi-fixture`. One script copies the work, for `mutants`, `plant` and reviewers.
- The phone samples share one lock file with the crates they build, so that it can't go stale apart.
- The planner chooses whole crates and those that depend on them, and nothing finer.
- The GPUI, Iced and first in-house samples go, with their builds in CI, after a tag. The egui sample stays while the
  Android one uses it.
- CLAUDE.md holds what every agent needs; the lead's rules, and history, move; each rule is written in one place.
- STANDARDS.md says what proves a rule, says each rule in a sentence, and promotes those that are proven.
- A merged branch's build output is removed when its work ends.

**C. Probe what could overturn the strategy:** showing PDF, audio and video under 0003's licenses; picking and dropping
files; one real answer from the model, by the rules of [questions](../../context/questions.md).

**D. Build screens,** by the nine checkpoints of [milestones](../../context/milestones.md), which replaced this first order on
2026-12-22: one view for each slice, about ten rows, in this order: settings and the web client's chrome; the
chat session; the context and the item; a context's actions; search and filters; uploads; the rest of chat; tool rules;
stages and signal flow; media; what holds across every view. Each slice's record says how many rows have passed.

## What it changes

- **What is left of [0008](0008-foundation-corrections.md)'s step 5 waits,** since no coming screen needs it: the typed
  composition root for M4; the page as plain data (issue 68) and egui's types (issue 69) for M5.
- **A file egui can't show may be downloaded instead** (Jaime): rows I3 to I5 may be **Differs** if the probe finds no
  way under the licenses. How the screen shows a file that can only be downloaded is worked out with Jaime before it is
  built.
- **M5's scope is settled when the client is complete** (Jaime): how many variants, and how much of the webview
  comparison, by what the client then leaves open.
- **M3 ends** when every parity row is Pass, or Differs with a reason Jaime accepts.

## Turned down

- **Raising the frame-time limit.** A slower machine would meet the next one.
- **Making the emulator's check optional.** A reviewer took a known fault of the on-screen keyboard (issue 57) for what
  fails it; its runs pass with that fault.
