# Context

**Milestone:** M1, the UI framework ([milestones](milestones.md)).

**Next action:** finish the screen in [frameworks](frameworks.md), on the branch
`m1-framework-screen`. GPUI and Makepad are recorded. Scouts are running for Xilem and Dioxus Native,
and for egui, Iced, and Freya; if their results aren't there, run those scouts again.

**After that:** build the `look` harness, then the sample in the best two or three. `bakeoff/`,
`mise run look`, and decision 0002 don't exist until M1 makes them.

**Blockers:** none.

## State

- The workspace holds one crate, `native-sdk`, with the problem document.
- The experiment's own Mikoshi runs with `mise run stack:up`; `mise run stack:status` says whether
  it is up now. The stack's gateway keys come from the clone's own fnox setup, which this laptop can
  decrypt, and its `secrets.json` holds only the development stack's passwords.
- No UI framework is chosen.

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
  `scripts/lint-private.sh` refuses.
- `.agent/scratch/` for throwaway files, `.agent/tmp/` for `TMPDIR`, and `.agent/state/` for the
  stack's log and process id.
