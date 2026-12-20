# Context

**Milestone:** M2, the core without a UI ([milestones](milestones.md)), with the foundation's proof beside it.

**Next action:** two tracks, in separate worktrees.

1. **The core:** `native-sdk` first, then domain, state, and fixture, as M2 lists them (`core-engineer`).
2. **The proof:** the six checks in [0002](decisions/0002-foundation.md), starting with the Markdown and
   selection module and the page component (`ui-engineer`). `bakeoff/own/crates/markdown` is its start.

**Gate:** M3 doesn't start until checks 1 to 4 pass. If one fails, 0002 is reopened.

**Then build the full Mikoshi client,** M3 and M4. It is the evidence for the foundation.

**Blockers:** none.

## State

- The workspace holds one crate, `native-sdk`, with the problem document.
- The experiment's own Mikoshi runs with `mise run stack:up`; `mise run stack:status` says whether
  it is up now. The stack's gateway keys come from the clone's own fnox setup, which this laptop can
  decrypt, and its `secrets.json` holds only the development stack's passwords.
- `mise run look -- TARGET SCREEN` opens a target in a private session and captures it, with real
  input, input methods, and the accessibility tree. `scripts/look.sh` documents it.
- The foundation is our own client SDK, in layers, on egui. Five samples stay in `bakeoff/` as evidence for
  it: GPUI, egui, Iced, our own toolkit, and egui on Android.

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
