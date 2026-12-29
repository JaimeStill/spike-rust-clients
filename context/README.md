# Context

What is in flight. Settled design is in [`docs/`](../docs/), and what happened, slice by slice, in the
[journal](journal/), which through pull request 149 is [one page](journal.md).

**Milestone:** M4, one design ([milestones](milestones.md)). M3 closed on 2026-12-26 ([report](reports.md)), and Jaime reviewed it on 2026-12-28.

**Next action:** the item's Details, the layouts `split` and `mail`, a sound that shows itself, the chat's new look, moving by direction, and what is
told about work, as Jaime settled them by drawings on 2026-12-28 ([reports](reports.md)). Of M4's first group a day's trial of typing on a phone is still owed. Jaime tried `places` that day, and keeps their smaller points for
the final review, so they aren't asked for before. Why the order changed is in [0018](../docs/decisions/0018-one-design.md), and what the review taught is in [the design
principles](../docs/design-principles.md), which every change to a screen adds to.

93 of 94 rows pass and one differs with its reason, which Jaime accepted ([parity](parity.md)). What is in flight is the list of
[open pull requests](https://github.com/JaimeStill/spike-rust-clients/pulls), and why each piece came is in the [journal](journal/).

- **For Jaime to judge in use:** a press on Stop within a double click's time of Send does nothing (A24); and a dialog opens slowly while a screen
  reader listens (A47).
- **What the lead decided alone since 2026-12-25 is A29 to A54** in [questions](questions.md).

A screen begins at "To add a view", the page of `mikoshi-screens`. Heavy jobs one at a time in each of two lanes, by
`.agent/scripts/bounded.sh`, and three builders at most. Carried items are
[issues](https://github.com/JaimeStill/spike-rust-clients/issues). What follows this project is in
[horizons](horizons.md), [the drone's ground station](follow-on-drone.md), [compute for tasks](follow-on-compute.md) and [machine states](follow-on-machine-states.md).

**Blockers:** none.

**Carried:** once gateway keys are stored (A4 in [questions](questions.md)), the upload notes say whose key they belong
to, by an id that isn't secret. A real model answer came through whole on 2026-12-22 (issue 84). A real upload's ingest
ended with every stage complete, and its text was read back whole, on 2026-12-23: a text file of 5 KB
(`live::a_file_that_was_half_sent_goes_on_after_a_restart_is_placed_and_is_read`). No other kind of file was tried so.

## State

- Two Cargo workspaces: `native/` holds the platform's crates, `mikoshi/` the client's and the demonstration. Each
  crate's layer is in [layers](../docs/layers.md); each one's `deny.toml` refuses an upward edge.
- The experiment's own Mikoshi: `mise run stack:up`, `stack:status`. Its gateway keys come from the clone's own fnox
  setup; its `secrets.json` holds only the development stack's passwords.
- Done in M3: settings drive the theme, the app shell, the client's own screens, what the client tells a person,
  settings a person can use, and the page as a person meets it. The [journal](journal/) holds each, with its evidence;
  [parity](parity.md) holds each feature's status.
- After each merge the main folder goes to the newest record (`mise run pr -- watch` does it): a new session is
  shown this file from there. What a new worktree needs is in [CLAUDE.md](../CLAUDE.md), a new machine in
  [leading](leading.md).

## Read next

[Leading](leading.md), [milestones](milestones.md), [parity](parity.md), [questions](questions.md), [journal](journal/),
[reports](reports.md), [costs](costs.md), [factory](factory.md), [from Blood](from-blood.md), [horizons](horizons.md), [improvements for
Mikoshi](mikoshi.md), and in `docs/` the [decisions](../docs/decisions/), [layers](../docs/layers.md),
[tokens](../docs/tokens.md), and [hosts](../docs/hosts.md).
