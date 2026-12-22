# spike-rust-clients

A Rust native client for Mikoshi, built autonomously by agents, to draft a Rust standard, native
clients included. Start from `context/README.md`: it names the current milestone and the next
action. `context/` holds what is in flight, and `docs/` the settled design. `STANDARDS.md` holds the code rules, and
the principles it cites are in `~/architecture/architecture/`.

## Commands

- `mise run check` runs every gate CI runs, by the step scripts in `scripts/check/` that CI runs too. It must pass
  before a commit reaches a pull request. It runs the test suite; `mise run stress` runs the stress tests (C10).
- The code is two Cargo workspaces: `native/`, the platform, and `mikoshi/`, this client. Run `cargo` inside one;
  both build into `target/` at the top, which `.cargo/config.toml` names.
  A new crate starts from `mise run crate:new`.
- The agent's own tasks (`look`, `look:test`, `plant` for fault injection, `measure-demo`, and `check:<step>` for one
  step of the check) are in `.agent/mise-tasks/`, loaded under `MISE_ENV=agent`, which `.claude/settings.json` sets.
  Three carry a slice:
  - `check:fast` is the check while working, layer by layer: what the diff against `origin/main` touches, by
    `scripts/check/touched.py`, decides what Clippy, the docs, and the tests run on, as CI's plan job does. It
    tests the crates that changed and those that depend on them; `--own` leaves out the dependents.
  - `mutants` mutation-tests the diff's changed lines once, at the slice's end, and replaces the per-test `plant`s.
  - `pr` pushes the branch and opens a draft pull request, making a ready one a draft again before it pushes. `pr ready
    SHA`, the lead's alone, marks that commit `reviewed`, a status the ruleset requires, and lets auto-merge merge it
    once every required check passes. A commit pushed after it, by any route, has no `reviewed` and waits for the next.
- `mise run stack:up`, `stack:load`, `stack:status`, `stack:down` run this experiment's own
  Mikoshi, at the port `scripts/stack.sh` sets, from the clones in `.agent/repos/`. Its gateway keys come from the
  clone's own fnox setup.

## The working loop

1. Read `context/README.md`. Do its next action.
2. Give each bounded task to the agent profile that fits (`.claude/agents/`), with the paths to
   read. Run one or two at once, in separate worktrees when both write. Run one heavy build at a
   time: memory is the tightest resource.
3. The agent that builds something never approves it. `parity-verifier` checks each slice against
   `context/parity.md`, and `architect-reviewer` reviews its code against `STANDARDS.md`.
4. Branch, open a pull request, and merge your own when CI is green, the verifier passes its rows,
   and the reviewer accepts. No person approves a pull request. Only the first commit goes to
   `main` directly.
5. With every slice, update `context/README.md`, the parity matrix, and the journal, and commit
   them. Work that isn't recorded there is lost at the next compaction or handoff.
6. Record evidence, not claims: a test's name, a capture's path, a measurement with its command.
   Record failures and dead ends too. The final report needs them.

The lead session decides what its agents propose, writes the decision records, and closes a
milestone once its end conditions in `context/milestones.md` hold.

At each milestone, notify Jaime in a few lines with the PushNotification tool, and send a contact
sheet with SendUserFile once there are screens.

## Spending agents well

Asked for by Jaime, 2026-12-20. Work is worth an agent's time when it decides something, builds what a milestone needs,
or could change what is done next.

- **One outcome for each brief,** with at most five items and what ends it. List what is left out. A new task gets a new
  agent, unless what the old one remembers is worth more than its long history costs.
- **Each iteration realizes a whole concept** (Jaime, 2026-12-20, the iterative development process, after Kaizen). Small
  and verifiable, but not so small that there is too little to judge: enough to verify a concept fully realized, and to
  see what it changes for the rest of the work and for the project as a whole.
- **What decides goes first.** Measure or try the riskiest thing before polishing anything around it.
- **An agent reports within about an hour,** finished or not, so that the lead can redirect it.
- **Mend now only** what blocks the milestone, loses or leaks a person's work, or would be copied into later code. The
  rest goes on the list of the slice that will touch it.
- **Check once, on code that is done.** First the review and its changes, then the acceptance test. A second round looks
  at what changed and nothing else.
- **Inject a fault for each new or changed test, once,** running only the tests that should see it. Older ones aren't
  run again unless their test or the code under it has changed.
- **`mise run check` runs once, before a push.** While working, run the tests of the crate at hand. Every command that
  could hang has a time limit.
- **Match the depth to the stakes.** What sends, deletes, or stores a person's work is checked exhaustively. A screen
  that will be replaced isn't.

- **A brief opens with a probe:** the riskiest assumption tried in about 15 minutes and reported before building on it.
- **A builder checks its own work** against the kinds of fault reviews keep finding, before it hands back: a test that
  claims more than it holds; safety that rests on the order of calls; a read, a walk, or a wait without a limit that is
  stated when reached; a test that depends on the machine (its fonts, its paths, its clock); an operation with more than
  one owner (C14); a record left stale.
- **CI runs alongside review:** a draft pull request opens with the first push, and GitHub's auto-merge merges it once
  the required checks pass. The approval is a commit's `reviewed` status, which the ruleset requires: only the lead
  gives it (`mise run pr -- ready SHA`), and only once the reviewer and the acceptance test accept that commit.
- **Carried items are GitHub issues,** one each, labelled with the slice that will mend it and closed by its pull
  request; the records link them and don't restate them.
- **Validate only what a change touches** (Jaime, 2026-12-21): tests, checks and scripts are small modules, each run
  when its own inputs change, so a layer is validated by what that layer needs and no more; the time each step costs is
  measured and kept in view, since small overheads add up.
- **A fresh agent for each round after the first:** a fixer is given the reviewer's list, and a reviewer the diff since
  its last round, rather than resuming either: a resumed agent pays for its whole history (focus: a fresh fixer took
  about 150k tokens where its builder held 347k; a fresh second reviewer about 74k where a resumed one took 170k).
- **Heavy work runs by `.agent/scripts/bounded.sh`** (Jaime, 2026-12-22, after a mutant took all the memory and the
  system closed the person's programs): one at a time, within a time and a memory, on a machine a person is using. `check:fast`,
  `mutants`, `plant` and `look`'s builds do so themselves. Give it `mise run check`, `mise run stress`, and any `cargo` that
  builds or tests. When it says that too little memory is free, wait; don't go around it. A hook,
  `.agent/scripts/guard_heavy.py`, refuses a heavy command given without it.
- **Two slices at once** when they touch different crates, each in its own worktree; builds still queue on the lock.

**Improve this as the work goes on** (Jaime, 2026-12-20). The lead is to its agents what Jaime is to the lead: it gives
them the purpose and not only the task, and wants to hear where it is wrong.

- **An agent questions its brief.** It says at once when an item isn't worth its cost, when another order is better, or
  when a rule gets in the way, and proposes what to do instead. It goes on with the rest meanwhile.
- **Each report ends with what slowed the work,** in a line or two, and what would have prevented it.
- **The factory serves the client** (Jaime, 2026-12-21): investing in it is welcome where it prevents a recurring kind of
  problem or measurably speeds feature work, and not otherwise. A factory change answers a cost already seen in feature
  work, never a guess; takes the simplest form that answers it; and is recorded in the factory with that cost. The
  journal keeps the factory's share of each day's time; past about a fifth, features come first until it falls. No
  bike-shedding: a factory choice that changes no measure isn't argued over.
- **The lead keeps the pace** (Jaime, 2026-12-21): it evaluates performance and efficiency continuously and makes
  small, incremental adjustments to the way of working as needed, for a smooth and consistent pace, recording each in
  the factory.
- **After each slice the lead looks back,** in the journal: time, tokens, rework, and waste, and the one change worth
  making. A change that helps becomes a rule here or in an agent's profile. A rule that didn't help is taken out, so
  that this list stays short.

## Local pieces

Git ignores `.agent/`, except the agent's tasks (`.agent/mise-tasks/`) and scripts (`.agent/scripts/`), and `.state/`,
where tools write: the stack's log and process id in `.state/stack/`, `look`'s captures in `.state/shots/`, and
`plant`'s copy in `.state/plant/`, and `mutants`' copy, build folder, and summary in `.state/mutants/`. On a new machine,
recreate the rest:

- `.agent/repos/capstone-mikoshi` at `ce3a365`, the parity baseline, and beside it
  `.agent/repos/capstone-data-intelligence`, whose tooling loads the demo tree. Run `mise trust` and `mise install` in
  each, and in the first one's `web/`.
- `.agent/private-patterns.txt`, one regular expression per private name, which `scripts/lint-private.sh` refuses, and
  `.agent/private-allowed.txt`, the lines that match by chance. A new worktree needs a copy of both.
- `.agent/scratch/` for throwaway files, and `.agent/tmp/` for `TMPDIR`.

## Boundaries

- Only this repository changes. Everything under `~/architecture`, `~/capstones`,
  `~/lab-platform`, and the other experiments is read-only. Edits for an experiment go in the
  clones under `.agent/repos/`.
- Writes go to this experiment's own Mikoshi only. Any other Mikoshi is read-only, through the
  SDK's read-only mode.
- No private network detail enters the repository, a pull request, or a capture: hostnames,
  addresses, machine names, certificates. `scripts/lint-private.sh` checks, and the pre-push hook
  runs it. Captures use demo or fixture data only.
- Gateway keys are never printed, logged, or committed.
- Only the `JaimeStill` GitHub account is used.
- No `sudo`, no spending, no force-push, no history rewriting, no branch deletion by push.
- Dependencies carry only the licenses `docs/decisions/0003-licenses.md` allows, transitively:
  each workspace's `deny.toml`, `native/deny.toml` and `mikoshi/deny.toml`.
- Build output, tool state, and scratch files stay under this repository (`target/`, `.state/`, `.agent/`), never in
  `/tmp`, which is held in memory. Set `TMPDIR` to `.agent/tmp` for tools that write there.
- Stop only processes this experiment started.
- Commits and pull requests carry no attribution lines.

## When to stop and ask

Stop and notify Jaime when no UI framework passes the gates, when a boundary blocks the work, or
when a finding undermines the objective. Put any smaller question in `context/questions.md` with
a default, and continue on the default.
