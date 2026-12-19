# Context

**Milestone:** M0, bootstrap ([milestones](milestones.md)).

**Next action:** finish M0: make the first commit, create the public repository
`JaimeStill/spike-rust-clients` (Jaime authorized this), push `main`, and get CI green on all three
desktop systems.

**After that:** start M1. Send one `scout` per two or three frameworks to screen them on facts, then
build the `look` harness and the samples. `bakeoff/`, `mise run look`, and decision 0002 don't exist
until M1 makes them.

**Blockers:** none.

## State

- The workspace holds one crate, `native-sdk`, with the problem document.
- The experiment's own Mikoshi runs with `mise run stack:up`; `mise run stack:status` says whether
  it is up now. The stack's gateway keys come from the clone's own fnox setup, which this laptop can
  decrypt, and its `secrets.json` holds only the development stack's passwords.
- No UI framework is chosen.

## Read next

- [Milestones](milestones.md): what each one does and when it ends.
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
