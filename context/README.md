# Context

What is in flight. Settled design is in [`docs/`](../docs/), and what happened, slice by slice, in the
[journal](journal.md).

**Milestone:** M3, the parity client ([milestones](milestones.md)). M2 closed on 2026-12-20 ([report](reports.md)).

**Next action:** [0009](../docs/decisions/0009-tighten-then-screens.md), in its order. A is done; B ends with one
stand-in Mikoshi for the tests ([85](https://github.com/JaimeStill/spike-rust-clients/pull/85)), and C with this record
([media](../docs/media.md)), but for dropping and picking files, which open the uploads slice (issue 82). Then D, the screens, settings and the web client's chrome first. One heavy job at a time, by
`.agent/scripts/bounded.sh`. Carried items are [issues](https://github.com/JaimeStill/spike-rust-clients/issues).

**Blockers:** none.

**Carried:** once gateway keys are stored (A4 in [questions](questions.md)), the upload notes say whose key they
belong to, by an id that isn't secret. A real upload's ingest is untested; a real answer came
through whole (issue 84).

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
[reports](reports.md), [costs](costs.md), [factory](factory.md), [horizons](horizons.md), and in `docs/` the
[decisions](../docs/decisions/), [layers](../docs/layers.md), [tokens](../docs/tokens.md), and
[hosts](../docs/hosts.md).
