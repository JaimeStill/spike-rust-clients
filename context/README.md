# Context

What is in flight. Settled design is in [`docs/`](../docs/), and what happened, slice by slice, in the
[journal](journal/), which through pull request 149 is [one page](journal.md).

**Milestone:** M3, the parity client ([milestones](milestones.md)). M2 closed on 2026-12-20 ([report](reports.md)).

**Next action:** checkpoint 9, "Finish" ([milestones](milestones.md)): I4 and I5, what is left of X1 to X7, and Undo's place (issue 137).
Checkpoint 8, "Watch it work", is done (2026-12-25): an item's stages and the signal flow, the first two screens on the
foundation's crates, tried by use and counted against the earlier ones ([costs](costs.md)).

86 of 94 rows pass ([parity](parity.md)).

- **In flight:** the PDF's screen (`m3-pdf-screen`, pull request 236), reviewed and tried, and being mended by both. What a tester still
  met across the screens is mended ([journal](journal/2026-12-25-m3-finish.md)); X1, X4 and X5 wait for a last look.
- **Next, needing nothing from Jaime:** the demo walked through whole (X6), and a read-only pass behind a private CA (X7).
- **Then, as Jaime answered on 2026-12-25** ([questions](questions.md)): the view of a file that Mikoshi can't show, playing sound and video
  with it (I5), and a zoom and a way to a page for a PDF. Nothing in M3 waits for Jaime.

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
[reports](reports.md), [costs](costs.md), [factory](factory.md), [horizons](horizons.md), [improvements for
Mikoshi](mikoshi.md), and in `docs/` the [decisions](../docs/decisions/), [layers](../docs/layers.md),
[tokens](../docs/tokens.md), and [hosts](../docs/hosts.md).
