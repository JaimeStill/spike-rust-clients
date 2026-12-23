# Context

What is in flight. Settled design is in [`docs/`](../docs/), and what happened, slice by slice, in the
[journal](journal.md).

**Milestone:** M3, the parity client ([milestones](milestones.md)). M2 closed on 2026-12-20 ([report](reports.md)).

**Next action:** checkpoints 1 to 5 of M3's nine ([milestones](milestones.md)), Make it yours, Ask a question, Find
and read, Organize, and Search, are done: 54 of 94 rows pass. Of checkpoint 3's rows S4 alone waits, for the Signals
view. Next is checkpoint 6, Add files (U1 to U6), which opens with the probe of dropping and picking a file (issue 82),
and takes issue 113. The media probe is done ([0012](../docs/decisions/0012-media.md), a draft; its questions are A14
and A16 to A19), and playing is built in checkpoint 9, after Jaime has worked through how a file that can only be saved
looks.
How the code is arranged around its data structures (C18, issue 123) is being mended before checkpoint 6, one move at a
time: a request's own type, what a file is shown as, and the tree a context is chosen from (`Picker`) are done. Next is
`uploads::Model`. One heavy job at a time, by `.agent/scripts/bounded.sh`. Carried items are [issues](https://github.com/JaimeStill/spike-rust-clients/issues).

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
  settings a person can use, and the page as a person meets it. The [journal](journal.md) holds each, with its
  evidence; [parity](parity.md) holds each feature's status.
- After each merge, put the main folder at the newest record (`git checkout --detach origin/main`): a new session is
  shown this file from there. What a new worktree needs is in [CLAUDE.md](../CLAUDE.md), a new machine in
  [leading](leading.md).

## Read next

[Leading](leading.md), [milestones](milestones.md), [parity](parity.md), [questions](questions.md), [journal](journal.md),
[reports](reports.md), [costs](costs.md), [factory](factory.md), [horizons](horizons.md), [improvements for
Mikoshi](mikoshi.md), and in `docs/` the [decisions](../docs/decisions/), [layers](../docs/layers.md),
[tokens](../docs/tokens.md), and [hosts](../docs/hosts.md).
