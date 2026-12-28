# Context

What is in flight. Settled design is in [`docs/`](../docs/), and what happened, slice by slice, in the
[journal](journal/), which through pull request 149 is [one page](journal.md).

**Milestone:** M3, the parity client ([milestones](milestones.md)). M2 closed on 2026-12-20 ([report](reports.md)).

**Next action:** wait for Jaime's review of M3, with all of their feedback on the client at once (their choice, 2026-12-26;
probably Monday the 28th). **Work pauses until then:** nothing of M4 begins, and no issue is taken. M3's work is done
(2026-12-26), and its [report](reports.md) is made.

93 of 94 rows pass and one differs with its reason, which Jaime accepted ([parity](parity.md)). What is in flight is the list of
[open pull requests](https://github.com/JaimeStill/spike-rust-clients/pulls), and why each piece came is in the [journal](journal/).

- **After the review, before M4's features:** the first three of the four things we take from Blood, in their order ([from Blood](from-blood.md); Jaime,
  2026-12-27).
- **First in M4:** the process that reads a PDF isn't locked up, as the video's is (issue 315).
- **For the review:** the player's controls are half as wide as the picture; and a press on Stop within a double click's time of
  Send does nothing (A24); and a waiting call's target outside the context (issue 314); and
  a dialog that opens slowly while a screen reader listens (A47).
- **Nothing in M3 waits for Jaime.** What the lead decided alone since 2026-12-25 is A29 to A47 in [questions](questions.md).

A screen begins at "To add a view", the page of `mikoshi-screens`. Heavy jobs one at a time in each of two lanes, by
`.agent/scripts/bounded.sh`, and one or two builders at once. Carried items are
[issues](https://github.com/JaimeStill/spike-rust-clients/issues). What follows this project is in
[horizons](horizons.md), [the drone's ground station](follow-on-drone.md) and [compute for tasks](follow-on-compute.md).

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
- After each merge, put the main folder at the newest record (`git checkout --detach origin/main`): a new session is
  shown this file from there. What a new worktree needs is in [CLAUDE.md](../CLAUDE.md), a new machine in
  [leading](leading.md).

## Read next

[Leading](leading.md), [milestones](milestones.md), [parity](parity.md), [questions](questions.md), [journal](journal/),
[reports](reports.md), [costs](costs.md), [factory](factory.md), [from Blood](from-blood.md), [horizons](horizons.md), [improvements for
Mikoshi](mikoshi.md), and in `docs/` the [decisions](../docs/decisions/), [layers](../docs/layers.md),
[tokens](../docs/tokens.md), and [hosts](../docs/hosts.md).
