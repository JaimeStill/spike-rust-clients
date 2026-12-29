# Leading

How the lead session cuts the work, gives it to agents, and merges it. What every agent needs is in
[CLAUDE.md](../CLAUDE.md); why each rule came, and what it did, is in [the factory](factory.md).

## The loop

1. Read [README](README.md). Do its next action.
2. Give each bounded task to the profile that fits (`.claude/agents/`), with the paths to read. **Three builders at most,**
   each in its own `mise run worktree:new`, and one heavy job at a time in each lane of `bounded.sh`. With four, the build lane was busy for 93% of the
   night of 2026-12-29, and its runs waited 938 minutes to run for 319. A run of tests that took more than three minutes the last time goes by `remote.sh`, once its commit is pushed.
3. The agent that builds something never approves it, and neither does the lead what the lead built.
   `architect-reviewer` reviews the code against [STANDARDS](../STANDARDS.md); `parity-verifier` checks a screen against
   [parity](parity.md) by using it.
4. CI runs beside the review, on a draft. When both accept a commit, `mise run pr -- ready SHA`, from any folder, marks that commit
   `reviewed`, which the ruleset requires, and GitHub merges it once CI passes. No person approves a pull request.
   Read each run's result when the next report comes: a failure on one system alone shows nowhere else.
   Close the last round by name; what comes after is an issue, unless it loses a person's work or place.
   The author pushes once its own checks pass, and opens the draft, since CI's is the one whole check (2026-12-28).
   From the review on, a push is a mend that a reviewer or CI asked for.
5. A slice writes one record, its own file in [`journal/`](journal/), with its evidence and the rows it is for. The lead
   alone sets README and the parity matrix, on the records' branch, after the tester's look; a row says how it stands and
   links to the journal. Since 2026-12-22, 27 of 46 merges of main had files resolved by hand, the matrix in 8 of them.
   Work that isn't recorded is lost at the next compaction or handoff.
6. (Until the project ended on 2026-12-29.) `main` is checked whole each night, with the stress tests, and no merge starts a run. `pr ready` says when the newest one failed: a red
   night is the next thing mended. Before a build goes to Jaime, start one by `gh workflow run ci`. A pull request that failed by a fault of main's
   runs anew with the mend by `gh pr close` and `gh pr reopen`, and then `pr ready`; `gh run rerun` repeats it on the main of before. After each merge
   `mise run pr -- watch` tells it and puts the main folder there; end the branch's worktree by `mise run worktree:done`.

The lead decides what its agents propose, writes the decision records, and closes a milestone once its end conditions
in [milestones](milestones.md) hold. At each milestone, notify Jaime in a few lines, with a contact sheet once there are
screens.

## Each friction ends where it was met

**Every exchange is looked at for what could be better, by the lead first** (Jaime, 2026-12-28): "evaluate every interaction with the Japanese
perspective of Kaizen. If you notice any friction points, imperfections, or otherwise opportunities for improvement, take the time to address
them so that they are not encountered again." An exchange is any of them: with Jaime, with an agent, with a tool, with GitHub.

1. **Notice.** At the end of each, ask what was slow, done twice, done by hand, told wrongly, or had to be explained again.
2. **Find where it comes from.** Not who: which step let it happen.
3. **Mend it there and then, in its smallest form.** A step that goes wrong or is typed a second time becomes a command. A question asked
   twice gets its answer written where it was looked for. A wrong word to Jaime is put right in the next message, and its cause with it.
4. **Take out before adding.** The best mend removes a step. What is added has a cost of its own, each time it runs.
5. **See that it is gone,** the next time the same thing comes by.

What can't be mended at once is an issue with an owner, and never only a line in the lead's notes. It bounds itself: a mend answers a friction that
was met, and what follows on the factory, that it serves the client, holds for these too.

From the first day, each met more than once:

| Friction | Where it came from | Mend |
|---|---|---|
| Five commands by hand to mark a pull request ready, which once failed without a word | `pr ready` found it by the local branch, which lay behind | It finds it by the commit, from anywhere, and sees that auto-merge is on |
| A loop written anew for each wait on GitHub, and the main folder moved by hand after it | No command waited | `mise run pr -- watch` |
| Four builders in folders named after other work, whose owners the lead kept in its notes | `worktree:new` allowed two, so nobody asked it for one | It allows as many as build at once, and a new branch gets a folder of its own name |
| Jaime was told that seven pull requests waited, where six did | The lead counted from memory | **A number told to Jaime is read from its source in the same turn** |

## Drawing before building

**A question of design is drawn before it is built,** as a drawing that Jaime can try: a small working web page of its own, made as a Claude
artifact (Jaime, 2026-12-28: "a strategy we should use from now on when designing anything"). Seven parts of the design were settled so on
that day, and in several what Jaime changed was more than a detail. An item's details, drawn as a second page beside the content, became a
panel that opens and closes. A phone's bar of actions along the bottom went, and buttons stay buttons wherever there is room for them. Built
first, each would likely have been built twice.

**The work doesn't wait for the answer.** Each question has the lead's answer, which is the default from the moment the drawing is shown. What
Jaime chooses otherwise is changed. Only a direction for the whole app waits, and what [CLAUDE.md](../CLAUDE.md) says to stop for.

**What needs none:** what a settled principle decides, and a small choice such as a label's words, which is a line in
[questions](questions.md) with a default. What can only be judged by living in it is built to be tried, as the three layouts are
([0018](../docs/decisions/0018-one-design.md)); a drawing comes before that, to leave fewer to build. Nor does a drawing stand for a
brief's probe: it shows how a thing looks and answers, and not whether it is fast enough or fits the layers.

A drawing that worked had:

- **One question,** and about four answers to it, drawn with the app's own colors and sizes and switched by a button. The contexts, files and
  chats in it are made up, as in any capture.
- **The cases where they differ:** a desktop, half of its screen and a phone, light and dark, and the awkward moments, such as a long name,
  nothing there yet, something that failed, or something that waits.
- **What moves, moving.** A key is pressed, a slider is dragged and a sound is heard. A still picture settles only how a thing looks.
- **A recommendation, with what each answer costs,** the rules that would follow from it, and where the reasons come from. What nobody
  has studied is said to be our own judgment.
- **At most three questions at its end.** When Jaime has chosen, the drawing shows what was chosen, and the questions go.

1. Read the code for what the thing does today, so that the drawing leaves nothing out.
2. Draw it. Try every state at every width for what overflows, by a script, and look at a picture of each kind.
3. Have whoever will build it say whether it promises something that can't be built, while Jaime looks at it.
4. Once it is settled, write the choice into [the design principles](../docs/design-principles.md), with Jaime's part and the lead's told
   apart, and the drawing into [reports](reports.md).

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
- At each checkpoint's end the folders of merged branches go (`mise run worktree:done`), and in those that stay
  `rm -r target/debug`, while nothing is built there: on
  2026-12-28 twenty-three old folders stood there, and one build folder had grown to 340 GB in eight days.
- **What differs by system is linted for macOS and Windows before its push,** tests included: `.agent/scripts/bounded.sh --light scripts/check/targets.sh CRATE`. On 2026-12-29 `native-pdf` took 26 s for both with nothing built, and 3 s after that.
- `/tmp` is held in memory. Downloads and logs go one or two at a time, to files, not all at once.

## Keeping the way of working good

- **The lead is to its agents what Jaime is to the lead** (Jaime, 2026-12-20): it gives the purpose and not only the
  task, and wants to hear where it is wrong.
- **At each wake, see that who waits has something running:** the lock's queue (`pgrep -af 'bounded\.sh'`)
  and each agent's last commit, beside what it last said (2026-12-23: an engineer sat an hour on a wait that couldn't
  end, seen once and taken for work).
- **A resumed agent is told that the lead's folder is its own,** and its shell starts there. So every brief, and every message that wakes a builder, names the
  folder by its full path and the branch. The lead's own is `.agent/worktrees/lead`, and its name protects nothing, only the brief does: on 2026-12-26 two worked in one at
  once, and on 2026-12-28 the lead nearly switched the branch under a builder who had been woken in it.
- **Two branches that clash go in one after the other,** the second merging `origin/main` once the first is there. **While a branch
  stands on another, main comes to it through that other alone,** and one that needs two others waits for the first to merge. Otherwise it has two
  starting points in common with main (`git merge-base --all`) once the other is in, and GitHub sees a conflict where git sees none: so it was with
  pull requests 273, 280 and 377. Merging `origin/main` cleared it each time, and began the checks again.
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
  time, in a reviewed pull request; and so CLAUDE.md, with what the work taught: "feel free to keep CLAUDE.md updated with
  emergent details" (Jaime, 2026-12-28). Its boundaries and when to stop and ask stay Jaime's, and so do the settings, the
  hooks, and what an agent is permitted. Since checkpoint B: interaction, design, the client's screens, the core, the platforms, use of the
  app, research, and review.
- **A brief caps what it asks to be timed** (2026-12-24: one timing held both lanes for over an hour, and its median
  could not tell two builds apart on the base alone). Count first what a frame does; time the mean, in short turns.

## A new machine

- `.agent/repos/capstone-mikoshi` at `ce3a365`, the parity baseline, and beside it
  `.agent/repos/capstone-data-intelligence`, whose tooling loads the demo tree. Run `mise trust` and `mise install` in
  each, and in the first one's `web/`. The gateway keys come from the clone's own fnox setup.
- `.agent/remote-host`, the name of the machine that `.agent/scripts/remote.sh` runs long tests on, with a container there
  as its other side, `remote-side.sh`, says. Without it all goes by `bounded.sh`.
- `.agent/private-patterns.txt`, one regular expression per private name, and `.agent/private-allowed.txt`, the lines
  that match by chance.
- `.agent/reports/one-page/` and `way-of-working/`, the scripts of the one-page designs. Without them, start from the artifacts in [reports](reports.md).
- `.agent/reports/kit/`, with which the drawings were made, and its README. Without it, start from a drawing in [reports](reports.md), whose page
  holds all that it needs.
