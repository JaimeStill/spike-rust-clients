# Context

What is in flight. Settled design is in [`docs/`](../docs/), and what happened, slice by slice, in the
[journal](journal.md).

**Milestone:** M3, the parity client ([milestones](milestones.md)). M2 closed on 2026-12-20 ([report](reports.md)).

**Next action:** review step 5's two slices ([0008](../docs/decisions/0008-foundation-corrections.md); issues
labelled `step-5`), each by a fresh `architect-reviewer` briefed on the files that carry the change:
[#70](https://github.com/JaimeStill/spike-rust-clients/pull/70), the network crate split into `native-core` and
`native-http` with keyed writes, and [#71](https://github.com/JaimeStill/spike-rust-clients/pull/71), one
accessibility vocabulary in `native-controls`. #70 sends and stores a person's work: its `mutants` run covered 40 of
149 native mutants and none of mikoshi's (two hanging mutants took 300 s each), so run it again over the write path
alone (`native-core/src/request.rs`, `native-http`'s client write and settings, `mikoshi-state`'s service and chat)
with a short per-mutant timeout. Two points for #70's review: "expected version" has two owners (`mikoshi-state`'s
`alter` and the SDK's `If-Match`), and a setting named `format` is dropped in release by an untested path. #71's
renames make `mutants --in-diff` test untouched code; its targeted run caught all 32 viable. The two branches touch
`deny.toml`, `docs/layers.md` and `STANDARDS.md` both: whichever merges second is brought up to main first. Then
the rest of step 5 (the composition root, decision 4; issues 43, 44, 67, 68, 69), then settings at parity and the
web client's chrome ([0007](../docs/decisions/0007-parity-first.md)). Carried items are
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
