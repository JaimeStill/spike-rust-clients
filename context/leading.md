# Leading

How the lead session cuts the work, gives it to agents, and merges it. What every agent needs is in
[CLAUDE.md](../CLAUDE.md); why each rule came, and what it did, is in [the factory](factory.md).

## The loop

1. Read [README](README.md). Do its next action.
2. Give each bounded task to the profile that fits (`.claude/agents/`), with the paths to read. **One or two agents at
   once,** which `mise run worktree:new` holds, and one heavy job at a time in each lane of `bounded.sh`.
3. The agent that builds something never approves it, and neither does the lead what the lead built.
   `architect-reviewer` reviews the code against [STANDARDS](../STANDARDS.md); `parity-verifier` checks a screen against
   [parity](parity.md) by using it.
4. CI runs beside the review, on a draft. When both accept a commit, `mise run pr -- ready SHA` marks that commit
   `reviewed`, which the ruleset requires, and GitHub merges it once CI passes. No person approves a pull request.
   Read each run's result when the next report comes: a failure on one system alone shows nowhere else.
   Close the last round by name; what comes after is an issue, unless it loses a person's work or place.
   **Push once the author has handed the commit over,** and not before.
5. A slice writes one record, its own file in [`journal/`](journal/), with its evidence and the rows it is for. The lead
   alone sets README and the parity matrix, on the records' branch, after the tester's look; a row says how it stands and
   links to the journal. Since 2026-12-22, 27 of 46 merges of main had files resolved by hand, the matrix in 8 of them.
   Work that isn't recorded is lost at the next compaction or handoff.
6. After a merge, see that `main`'s own run is green, the stress tests above all, which no pull request waits for: a
   red one is the next thing mended. Put the main folder at `origin/main`, and end the branch's worktree by
   `mise run worktree:done`.

The lead decides what its agents propose, writes the decision records, and closes a milestone once its end conditions
in [milestones](milestones.md) hold. At each milestone, notify Jaime in a few lines, with a contact sheet once there are
screens.

## Drawing before building

**Whatever a person will see or use is drawn first, as a page that Jaime can try, and built once they have chosen** (Jaime, 2026-12-28:
"That is a strategy we should use from now on when designing anything"). On that day seven parts of the design were settled so, and in most
of them what Jaime changed in the drawing was what mattered most: actions that show wherever they fit, details as a panel and not a page.
Each would have been a slice built and then built again.

A page that worked had:

- **One question,** and about four answers to it, drawn with the app's own colors, names and sizes and switched by a button.
- **The cases where they differ:** a desktop, half a screen and a phone, light and dark, and the awkward moments, such as a long name,
  nothing there yet, something that failed, or something that waits.
- **What moves, moving.** A key is pressed, a slider is dragged and a sound is heard. A still picture settles only how a thing looks.
- **A recommendation, with what each answer costs,** the rules that would follow from it, and where the reasons come from. What nobody
  has studied is said to be our own judgment.
- **At most three questions at its end,** each with the lead's answer. When Jaime has chosen, the page shows what was chosen, and the
  questions go.

**Before it is shown,** a script tries every state at every width for what overflows, and the lead looks at a picture of each kind.
**Before it is drawn,** the code is read for what the thing does today, so that a drawing leaves nothing out and promises nothing that
can't be built. **After it is settled,** the choice becomes principles in [the design principles](../docs/design-principles.md), with what is
Jaime's and what is the lead's told apart, since the drawings aren't in the repository.

A small change that a settled principle already decides needs no drawing. The tools for such pages are in `.agent/reports/kit/`, on the
lead's machine alone.

## Cutting the work

- **Each iteration realizes a whole concept** (Jaime, 2026-12-20, after Kaizen): small and verifiable, and enough to see
  what it changes for the rest of the work. A slice is a view, not a fault.
- **What decides goes first.** Measure or try the riskiest thing before polishing anything around it.
- **A brief has one outcome** (Jaime, 2026-12-20), at most five items, what ends it, what is left out, and the probe it
  opens with. **The agent reports within about an hour,** finished or not, so that the lead can redirect it.
- **Before a brief or a finding changes how the program answers a person, look for what Jaime has decided of it,** in
  `context/` and `docs/decisions/`, and name it in the brief, a reviewer's too. On 2026-12-23 the lead ordered a rule
  for every button about double clicks, which Jaime had refused on 2026-12-20; a reviewer had proposed it, and the
  builder stopped it.
- **A brief for a screen names what its builder tries by use** before handing back: long names, many of whatever can grow,
  and the keyboard alone. Checkpoint 1's faults were found there, by someone else and later. The contract holds a window
  of 390 by 500 with the largest text (`keep_low`): in the preview's states what Tab stops at shows whole, or as
  much as there is room for, and nothing lies over what can be pressed. What it can't see is written in the rule. So a new state goes into the preview, and into that list.
- **A control that the web client has and we lack is a question for the lead,** not a reason for another control. Radio
  buttons and steppers stood where the web has a select, in the choice of agent, the filters and the rules, until Jaime
  asked why (2026-12-24). The choice of agent cost faults in low windows.
- **A tester uses each part as soon as it runs on the service,** not all parts at a checkpoint's end. Four rows of
  checkpoint 7 had passed every test and review, and failed within the first hour of use.
- **`mise run live`** is run by the tester at each checkpoint's end, and by whoever touches what is sent to the service.
- **Mend now only** what blocks the milestone, loses or leaks a person's work, or would be copied into later code. The
  rest is an issue, one each, labelled with the slice that will mend it and closed by its pull request.
- **Mend at the source** (Jaime, 2026-12-22): find the operation's owner, or the one it lacks, before changing a symptom.
- **Validate only what a change touches** (Jaime, 2026-12-21): each test, check and script runs when its own inputs
  change, and what each step costs is kept in view.
- **Check once, on code that is done:** the review and its changes, then the acceptance test. A later round looks at what
  changed, with a fresh fixer or reviewer, since a resumed one pays for its whole history.

## The machine

- It is Jaime's, and in use (Jaime, 2026-12-22). Look at `free -g` before starting an agent that builds, and at what is
  left behind after it.
- `/tmp` is held in memory. Downloads and logs go one or two at a time, to files, not all at once.

## Keeping the way of working good

- **The lead is to its agents what Jaime is to the lead** (Jaime, 2026-12-20): it gives the purpose and not only the
  task, and wants to hear where it is wrong.
- **At each wake, see that who waits has something running:** the lock's queue (`pgrep -af 'bounded\.sh'`)
  and each agent's last commit, beside what it last said (2026-12-23: an engineer sat an hour on a wait that couldn't
  end, seen once and taken for work).
- **A resumed agent's shell starts in the lead's folder,** not in its own. Every brief names the folder by its full path and the
  branch, and the lead's folder is never given to a builder: on 2026-12-26 two worked in it at once.
- **Two branches that clash go in one after the other,** the second merging `origin/main` once the first is there. A branch that
  carries another's commits, merged apart, looked like a clash to GitHub twice where git saw none.
- **Only the lead edits [parity](parity.md), [questions](questions.md) and [README](README.md);** an author puts the words for them in
  the journal's page.
- **The lead's brief tells a reviewer** to build in a copy under the main folder's `.agent/scratch/`, started from there,
  so that `scripts/at-rest.sh` doesn't take it for the author's work.
- **The lead keeps the pace** (Jaime, 2026-12-21): it watches efficiency and adjusts in small steps, each recorded in the
  factory.
- **The factory serves the client** (Jaime, 2026-12-21): a change to it answers a cost already seen in feature work, in
  its simplest form. Past about a fifth of the time, features come first. No bike-shedding.
- **Every finding is sorted before the merge** (Jaime, 2026-12-23: a mistake isn't made twice). A reviewer's, a tester's,
  CI's and the lead's own alike. What a machine can catch becomes a check or a test; what needs judgment becomes a rule in
  [STANDARDS](../STANDARDS.md), or sharpens one; what happened once by chance is recorded, and left. **The second of a
  kind becomes a check,** or the factory's table says why it can't; the first is found in CLAUDE.md's list of faults and
  in [evidence](../docs/evidence.md).
- **Before a question goes to Jaime,** look for the decision that already answers it, in `docs/decisions/` and under
  Answered in [questions](questions.md), not only for the open question.
- **After each slice, look back** in the journal: rows passed, time, tokens, rework, and the one change worth making. A
  rule that didn't help is taken out.
- **At each checkpoint's end a fresh agent is asked one thing:** what is done by hand here that shouldn't have to be? It
  reads only, counts, and names at most five. The first time (2026-12-24) it found the corner where the checkpoint's
  faults had been, which no shared test opened (issue 185).
- **What tells a person whose words they read is never dropped to save room** (2026-12-24): a name that a model gave
  keeps its quotation marks wherever it stands. A screen is judged at its narrowest first, by the lead too.
- **Agents follow the pillars** (Jaime, 2026-12-24): a profile is a domain of expertise, such as interaction, design, the
  client's screens, the state and network, or use of the app. It is not one crate, nor a single narrow domain. What a
  domain knows is written in its crates' documents, and a profile is short and points there, since agents start fresh.
  The lead weighs the profiles again when a crate graduates and at each checkpoint's end, by the faults that came back
  and the rounds they cost, and changes them as the pillars shift. Jaime: "You should definitely evolve the subagent
  instructions as we make progress" (2026-12-28). So the lead changes the files in `.claude/agents/` without asking each
  time, in a reviewed pull request. That covers no other instruction: not CLAUDE.md, the settings, the hooks, or what an
  agent is permitted. Since checkpoint B: interaction, design, the client's screens, the core, the platforms, use of the
  app, research, and review.
- **A brief caps what it asks to be timed** (2026-12-24: one timing held both lanes for over an hour, and its median
  could not tell two builds apart on the base alone). Count first what a frame does; time the mean, in short turns.

## A new machine

- `.agent/repos/capstone-mikoshi` at `ce3a365`, the parity baseline, and beside it
  `.agent/repos/capstone-data-intelligence`, whose tooling loads the demo tree. Run `mise trust` and `mise install` in
  each, and in the first one's `web/`. The gateway keys come from the clone's own fnox setup.
- `.agent/remote-host`, the name of the machine that `.agent/scripts/remote.sh` runs whole checks on, with a container there
  as its other side, `remote-side.sh`, says. Without it all goes by `bounded.sh`.
- `.agent/private-patterns.txt`, one regular expression per private name, and `.agent/private-allowed.txt`, the lines
  that match by chance.
