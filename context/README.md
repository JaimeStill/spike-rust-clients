# Context

**Milestone:** M2, the core without a UI ([milestones](milestones.md)), with the foundation's proof beside it.

**Next action:** finish `m2-mend`, which mends what a review, CI, and a check by hand found in the toolkit and its first
whole screen. Then, in order:

1. Merge it into `m2-foundation` (pull request 16). Have `parity-verifier` use it again and `architect-reviewer` read it.
2. Measure the whole screen against the limits in [0002](decisions/0002-foundation.md), which Jaime accepted, and settle
   0002. Opening a dialog with an accessibility tool attached had missed them.
3. Merge pull request 16 once CI is green on all three systems.
4. 0002's checks 5 and 6, the Android emulator and the iOS simulator (`platform-engineer`).
5. Close M2: [costs](costs.md), the journal, M2's [report](reports.md), a notification, and clearing old worktrees.

**The core is done:** the network layer, contexts, items, search, commands, chat, tool rules, events, uploads, content,
and settings. Real model answers and real uploads are untested, since both may cost money.

**M3 opens with design, not screens:** the web client's interface is assessed, and the token system is designed, as
[milestones](milestones.md) says. M5 is a review of the whole, with Jaime as its user, and M6 the standard.

**Gate:** M3 doesn't start until 0002 is settled again and its checks 1 to 4 pass.

**Then build the full Mikoshi client,** M3 and M4. It is the evidence for the foundation.

**Before `mikoshi-app` first opens a disk,** in M3's first slice: let `App` take its client from `Disk`, so that no
mistake in the shell can send unfinished uploads to another service. The notes also need to say whose key they belong
to, by an id that isn't secret, once keys are stored (A4).

**Blockers:** none.

## State

- A new session is shown this file from the repository's main folder, so that folder has to stand at the newest record.
  It's on `m2-foundation`'s commits, detached, until that merges, and on `main` after. Move it with each update here:
  `git checkout --detach m2-foundation`. Left on an M1 branch, it had told a session that M1 was under way.
- The workspace holds `native-sdk`, `mikoshi-domain`, `mikoshi-state`, and `mikoshi-fixture`. The proof's branch
  adds `native-markdown`, `native-components`, and a demonstration.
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
- [Reports](reports.md): each milestone's artifact, and how to make the next.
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
