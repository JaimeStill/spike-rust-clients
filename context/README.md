# Context

What is in flight. Settled design is in [`docs/`](../docs/), and what happened, slice by slice, in the
[journal](journal/), which through pull request 149 is [one page](journal.md).

**Milestone:** M3, the parity client ([milestones](milestones.md)). M2 closed on 2026-12-20 ([report](reports.md)).

**Next action:** checkpoints 1 to 5 of M3's nine ([milestones](milestones.md)) are done: 54 of 94 rows pass. How files
reach the platform is built ([0013](../docs/decisions/0013-files-in.md), issue 82). Before the client's upload dialog
and rows, checkpoint 6 (U1 to U6, with issue 113), comes the code's structure (C18, issue 123), whose review and
refactoring Jaime gave the lead on 2026-12-23: one move a pull request. A move changes no behavior; a commit that does
says so. A request's own type, what a file is shown as, `Picker`, the uploads' own type and the page declared by
region are done, so checkpoint 6 is next. The media probe is done ([0012](../docs/decisions/0012-media.md)); its open questions are A16 to
A19, and playing is built in checkpoint 9, after Jaime has worked through how a file that can only be saved looks. One
heavy job at a time, by `.agent/scripts/bounded.sh`. Carried items are
[issues](https://github.com/JaimeStill/spike-rust-clients/issues).

**Blockers:** none.

**Carried:** once gateway keys are stored (A4 in [questions](questions.md)), the upload notes say whose key they
belong to, by an id that isn't secret. A real model answer came through whole on 2026-12-22 (issue 84); a real upload's
ingest is untested.

## State

- Two Cargo workspaces: `native/` holds the platform's crates, `mikoshi/` the client's and the demonstration. Each
  crate's layer is in [layers](../docs/layers.md); each one's `deny.toml` refuses an upward edge.
- The experiment's own Mikoshi: `mise run stack:up`, `stack:status`. Its gateway keys come from the clone's own fnox
  setup; its `secrets.json` holds only the development stack's passwords.
- Done in M3: settings drive the theme, the app shell, the client's own screens, what the client tells a person,
  settings a person can use, and the page as a person meets it. The [journal](journal/) holds each, with its
  evidence; [parity](parity.md) holds each feature's status.
- After each merge, put the main folder at the newest record (`git checkout --detach origin/main`): a new session is
  shown this file from there. What a new worktree needs is in [CLAUDE.md](../CLAUDE.md), a new machine in
  [leading](leading.md).

## Read next

[Leading](leading.md), [milestones](milestones.md), [parity](parity.md), [questions](questions.md), [journal](journal/),
[reports](reports.md), [costs](costs.md), [factory](factory.md), [horizons](horizons.md), [improvements for
Mikoshi](mikoshi.md), and in `docs/` the [decisions](../docs/decisions/), [layers](../docs/layers.md),
[tokens](../docs/tokens.md), and [hosts](../docs/hosts.md).
