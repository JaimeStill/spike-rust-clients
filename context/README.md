# Context

**Milestone:** M1, the UI framework ([milestones](milestones.md)).

**Next action:** finish the Iced sample in `bakeoff/iced/` on `m1-probe-iced`, in the worktree
`.agent/worktrees/probe-iced`. Have `parity-verifier` use it, and `architect-reviewer` read it.

**Before the decision:** study what our own client SDK would take beside egui with our modules, as step
3 of M1 says. Then run the egui sample on an Android emulator, in CI: does it open, take touch,
bring up the on-screen keyboard, and accept text from an input method? egui's own CI only checks that
Android compiles, and it has open faults with mobile text input.

**After that:** write decision 0002 from the three samples' READMEs, weighed as
[milestones](milestones.md) says. Jaime leans to egui.

**Then build the full Mikoshi client,** M2 to M4. The framework decision is a step, not the end.

**Blockers:** none.

## State

- The workspace holds one crate, `native-sdk`, with the problem document.
- The experiment's own Mikoshi runs with `mise run stack:up`; `mise run stack:status` says whether
  it is up now. The stack's gateway keys come from the clone's own fnox setup, which this laptop can
  decrypt, and its `secrets.json` holds only the development stack's passwords.
- `mise run look -- TARGET SCREEN` opens a target in a private session and captures it, with real
  input, input methods, and the accessibility tree. `scripts/look.sh` documents it.
- Seven UI frameworks are screened, two are shortlisted, and Iced awaits a probe. None is chosen.

## Read next

- [Milestones](milestones.md): what each one does and when it ends.
- [Frameworks](frameworks.md): the M1 screen, gate by gate.
- [Parity](parity.md): the features, their status, and evidence.
- [Decisions](decisions/): what is settled, and why. Start with
  [0001](decisions/0001-scope-and-licensing.md).
- [Journal](journal.md): what happened, newest first.
- [Questions](questions.md): what waits on Jaime, each with its default.
- [Costs](costs.md): time, agents, and interventions, for the report.

## Local pieces

Git ignores `.agent/`. On a new machine, recreate it:

- `.agent/repos/capstone-mikoshi` at `ce3a365`, the parity baseline, and beside it
  `.agent/repos/capstone-data-intelligence`, whose tooling loads the demo tree. `mise trust` and
  `mise install` each, and the first one's `web/`.
- `.agent/private-patterns.txt`, one regular expression per private name, which
  `scripts/lint-private.sh` refuses. `.agent/private-allowed.txt`
  lists lines that match by chance. A new worktree needs a copy of both.
- `.agent/scratch/` for throwaway files, `.agent/tmp/` for `TMPDIR`, and `.agent/state/` for the
  stack's log and process id.
