# Context

What is in flight. Settled design is in [`docs/`](../docs/), and what happened, slice by slice, in the
[journal](journal.md).

**Milestone:** M3, the parity client ([milestones](milestones.md)). M2 closed on 2026-12-20 ([report](reports.md)).

**Next action:** focus owned by the toolkit alone ([0008](../docs/decisions/0008-foundation-corrections.md), "Focus";
issue 35; PR 47), its review's four must-fix items with a fresh fixer; the factory's tooling (PR 48) in review after
its merge. Then step 4's second half (the screens split, parity tests on the real screens, the demo's window retired,
shared test support), then step 5 (platform). No new screen is built until step 4 is done. Then settings at parity and
the web client's chrome ([0007](../docs/decisions/0007-parity-first.md)). Carried items are
[issues](https://github.com/JaimeStill/spike-rust-clients/issues), labelled by the slice that mends them.

**Blockers:** none.

**Carried:** once gateway keys are stored (A4 in [questions](questions.md)), the upload notes say whose key they
belong to, by an id that isn't secret. Real model answers and real uploads are untested.

## State

- Two Cargo workspaces: `native/` holds the platform's crates, `mikoshi/` the client's and the demonstration. Each
  crate's layer is in [layers](../docs/layers.md); each one's `deny.toml` refuses an upward edge.
- The experiment's own Mikoshi: `mise run stack:up`, `stack:status`. Its gateway keys come from the clone's own fnox
  setup; its `secrets.json` holds only the development stack's passwords.
- Done in M3: settings drive the theme, the app shell, the client's own screens, what the client tells a person,
  settings a person can use, and the page as a person meets it. The [journal](journal.md) holds each, with its
  evidence; [parity](parity.md) holds each feature's status.
- After each merge, put the main folder at the newest record (`git checkout --detach origin/main`): a new session is
  shown this file from there. What a new machine or worktree needs is in [CLAUDE.md](../CLAUDE.md), "Local pieces".

## Read next

[Milestones](milestones.md), [parity](parity.md), [questions](questions.md), [journal](journal.md),
[reports](reports.md), [costs](costs.md), [factory](factory.md), [horizons](horizons.md), and in `docs/` the
[decisions](../docs/decisions/), [layers](../docs/layers.md), [tokens](../docs/tokens.md), and
[hosts](../docs/hosts.md).
