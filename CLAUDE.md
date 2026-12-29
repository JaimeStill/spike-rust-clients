# spike-rust-clients

A Rust native client for Mikoshi, built autonomously by agents, to draft a Rust standard, native clients included.
The building ended on 2026-12-29: `context/README.md` says what came of it, and what is left to carry out. `docs/` holds the
settled design. `STANDARDS.md` holds the code rules; the principles it cites are in `~/architecture/architecture/`.

The lead session also reads [`context/leading.md`](context/leading.md): how work is cut, given to agents, and merged.

## Commands

- **Heavy work runs by `.agent/scripts/bounded.sh [--limit SECONDS] COMMAND`:** one at a time in each of two lanes,
  within a time and a memory, on a machine a person is using. That is any `cargo` that builds or tests, `mise run check`
  and `mise run stress`; a hook refuses one given without it. `check:fast`, `mutants`, `plant` and `look` use it
  themselves. When it says that too little memory is free, wait; don't go around it. A series, such as a run for each
  planted fault, takes it once for each run, so that others get in between.
- **What is small goes by `bounded.sh --light`,** a lane of its own that doesn't queue behind builds: one crate's tests,
  Clippy or docs, within the two minutes and the memory that its usage names. A run that is ended there belongs in the
  other. What measures time takes `--alone`.
- **Tests of more than about three minutes go by `.agent/scripts/remote.sh COMMAND`** to another machine, on the pushed
  commit, two at once. Push the branch for it early, without a pull request: on 2026-12-29 the same tests took three
  minutes there and over twenty in the lane here. Without that machine's name it says so, and the build lane takes it.
- `mise run check` runs every gate CI runs, by the step scripts in `scripts/check/`. CI is where it runs: a pull request's
  draft starts it.
- `mise run check:fast` is the check while working: what the diff against `origin/main` touches; `--own` leaves out the
  crates that depend on it.
- `mise run plant` injects one fault. `mise run mutants` mutation-tests changed lines: once a week, on the critical bases' files.
- `.agent/scripts/copy-work.sh DEST` copies the work to build it elsewhere, under `.agent/`, with its own
  `CARGO_TARGET_DIR`.
- `mise run look` captures a screen; `look:places` and `look:frames` compare places and frame times with an earlier
  commit. `mise run crate:new` starts a crate.
- `mise run pr` pushes the branch and opens a draft pull request.
- `mise run stack:up`, `stack:load`, `stack:status`, `stack:down` run this experiment's own Mikoshi. `mise run live`
  runs the client's tests against it, those that ask its agent only with `--agent`.

The code is two Cargo workspaces: `native/`, the platform, and `mikoshi/`, this client. Run `cargo` inside one; both
build into `target/` at the top. A crate's page is the top of its `src/lib.rs`; its place is in `docs/layers.md`. The agent's tasks are in `.agent/mise-tasks/`, loaded under `MISE_ENV=agent`.

## Every task

- **Question the brief.** Say at once when an item isn't worth its cost, another order is better, or a rule gets in the
  way, and go on with the rest meanwhile.
- **Start with the brief's probe:** the riskiest assumption, tried in about 15 minutes and reported before building on it.
- **Follow `STANDARDS.md`.** When a rule gets in the way, say so with the code that shows it; don't bend the code quietly.
- **Idiom first** (C16): before designing an operation, or when one keeps failing, find the open standard or the
  established way and build from it; say what an innovation adds.
- **Ask the owner** (C14): before adding state, a guard or a rule, find the one mechanism that owns that operation. If
  none does, or two do, report it instead of adding another.
- **Give a time limit to any command that could hang,** a wait of your own among them. Wait for a job's exit where it
  has one; a wait on its words matches a whole line that the job alone prints.
- **Commit as you go,** each commit naming the item it closes, so that a crash or a handoff loses nothing.
- **Look for the faults reviews keep finding** before handing back: a test, a comment or a record that claims more than the code holds; a test that
  passes with nothing done, or by another cause than it names (count what it did); safety that rests on the order of calls;
  a read, a walk, or a wait without a stated limit; a test that depends on the machine (its fonts, paths, clock, or
  speed); an operation with more than one owner (C14); a record left stale.
- **Test a behaviour once, where it is decided** (C10): not again on each screen, size, backend and system. See each new or changed
  test fail once, by a planted fault, several to a build. What can cost a person their work is in
  [`docs/critical-bases.md`](docs/critical-bases.md).
- **Match the depth to the stakes.** What sends, deletes, or stores a person's work is checked exhaustively.
- **Record evidence, not claims:** a test's name, a capture's path, a measurement with its command; failures too.
- **Clean up:** a scratch copy, a build folder, or a process you started goes when your task ends.
  On the stack, delete only by the ids that your own script wrote down as it made them, never by a name or its beginning:
  another agent may be working there.
- **Only the lead marks a pull request ready.** An author may open a draft with `mise run pr`, never `pr ready` nor the
  `reviewed` status.
- **One whole check, and it is CI's.** Push when `mise run check:fast -- --own` passes with the tests that the change could
  break in other crates, and not to find out whether they do. Open the draft and name the commit; the lead reads CI's run and
  brings back what it found. Two things CI can't answer: `native-sound`'s tests on a sound server, which a change to that crate
  or beneath it runs here; and a time at its true limit, which CI doubles. The lead runs both before a build goes to Jaime.
- **End the report with what slowed the work,** in a line or two.

## Local pieces

Git ignores `.agent/`, except its tasks and scripts, and `.state/`, where tools write. `mise run worktree:new` makes a
worktree with all it needs. Two worktrees never share a target folder: Cargo names a workspace's members by their path
within it, so each would get the other's stale crates. `.agent/tmp/` is for `TMPDIR`, `.agent/scratch/` for throwaway files. What a new machine needs
is in [`context/leading.md`](context/leading.md).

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
