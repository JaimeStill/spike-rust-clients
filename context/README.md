# Context

What is in flight. Settled design is in [`docs/`](../docs/), and what happened, slice by slice, in the
[journal](journal/), which through pull request 149 is [one page](journal.md).

**Milestone:** M3, the parity client ([milestones](milestones.md)). M2 closed on 2026-12-20 ([report](reports.md)).

**Next action:** the foundation, in four checkpoints of its own ([milestones](milestones.md)), by the plan in
[0015](../docs/decisions/0015-interface-crates.md) (Jaime, 2026-12-24). A and B are done: the toolkit is gone, and each
of its domains is a crate with its own page and its place in [layers](../docs/layers.md); the agents' profiles follow
what they know, not crates. **Next is the design review** (Jaime, the same evening): who built none of it looks at the
crates, the tests, and CI with our scripts, once, within the limits in milestones. **Then C, a page said once,** which
opens checkpoint 8. No feature is built while they run.
Checkpoints 1 to 7 of M3's nine are done: 74 of 94 rows pass ([parity](parity.md)). Beneath checkpoint 8 the signal flow
is built without a screen (`m3-signals`), and what a decision and a retried ingest can come to is walked in every order
(`m3-orders`; issues 205 and 179). The media probe is done ([0012](../docs/decisions/0012-media.md)); its open questions are A16 to A19, and
playing is built in checkpoint 9, after Jaime has worked through how a file that can only be saved looks. Heavy jobs one
at a time in each of two lanes, by `.agent/scripts/bounded.sh`, and one or two builders at once. Carried items are
[issues](https://github.com/JaimeStill/spike-rust-clients/issues). What follows this project is in
[horizons](horizons.md) and [the drone's ground station](follow-on-drone.md).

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
