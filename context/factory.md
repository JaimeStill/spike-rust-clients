# The factory

The experiment's second finding, beside the client and the standard: a way of working, a software factory of agents led
by one session and steered by one person, that builds a platform from the bottom up. Jaime saw it, on 2026-12-20, as an
evolution in effectiveness, velocity, and enjoyment, and as a way that could be scaled out to other efforts: bottom-up,
agentic modernization of technological strategy, applied to real problems. The final report gives it a part of its own; this page gathers what that part needs, as it
happens, so that nothing depends on memory.

## Where it stands in marathon's line

Jaime sees this experiment as the next stage of [marathon](https://github.com/standards-lab/claude-plugins)
(2026-12-23). The report says what each stage asks of the person and what it needs of the repository, and what of this
one could go back into marathon:

| Stage | What it is | The person |
|---|---|---|
| 1 | A workflow around the developer | Develops, with an agent |
| 2 | A task-driven software factory, marathon today | Approves each task's brief, and accepts what was built |
| 3 | A persistent agent that owns a layer of an architecture, here | Sets principles and direction, and is asked only what is theirs to decide |

The third rests on principles written where agents read them, on checks and reviewers that aren't the builder, and on
records that outlive a session. A first test of it came the same day: Jaime read one crate with the lead, agreed to two
changes, and gave the lead the rest of the review by the same principles (issue 123).

## What the report must show

Each with its source, so that each claim in the report is evidence and not recollection:

| Question | Measured by | Kept in |
|---|---|---|
| **Effectiveness:** what was built, and how good is it? | Parity rows passed by use; standards held in code; faults found, and by which check (review, acceptance testing, CI, Jaime) | [parity](parity.md), [STANDARDS](../STANDARDS.md), the reviews in each worktree's `.agent/review/` (archived in `.agent/archive/`) |
| **Velocity:** how fast, and did it get faster? | Wall time per milestone and per concept; time from brief to merge | [costs](costs.md), the journal's look-backs |
| **Cost:** what did it spend? | Tokens per agent and per concept; agents run; machine time | [costs](costs.md), each look-back |
| **Quality of the process:** how much was redone? | Rework rounds per concept, and what each found that the one before missed | The journal's look-backs |
| **The layers of intelligence:** what each is for, what it speeds up, where it is weak, and what covers it | Each fault and intervention, attributed to the layer that made it and the layer that caught it | Below, [costs](costs.md), the reviews |
| **The person's part:** what did Jaime do, and what only Jaime could? | Interventions, each sorted: direction (a goal, a principle), correction (the lead was wrong), or permission | [costs](costs.md)' interventions |
| **Enjoyment:** what was it like to work this way? | Jaime's own words, dated, quoted with consent at the report | Below |
| **What carries over:** what is general, and what was this effort's? | The process's changes, each with what prompted it and whether it helped | Below |

## The layers of intelligence

The factory has four layers, and the report says for each what it is responsible for, what it accelerates, where it is
weak, and which layer covers that weakness. A first reading from the record, each with an example; the report tests it
against every intervention and every review.

| Layer | Responsible for | Accelerates | Weak at | Covered by |
|---|---|---|---|---|
| **The person** (Jaime) | Purpose, direction, and principles; taste; what is worth doing; permissions and boundaries | Ending a wrong path in a sentence: what the platform is for, that a click acts on what is under it, the palettes' spirit | Time and attention; reading every line; knowing the language (and needing to) | The lead, which turns a direction into work and records; the records, which keep what was said |
| **The lead session** | Turning direction into concepts and briefs; deciding what agents propose; integrating; keeping the records; the process itself | Breadth: many agents, many crates, many decisions a day; finding the next whole concept | Its own memory, which compaction cuts; judging its own work; drifting from the purpose (it made the toolkit guess at intent, and rounds too small) | The person, for direction and correction; the reviewers, for its briefs' results; the records, for memory |
| **Specialist agents** (builders, reviewers, verifiers, scouts) | One outcome each, in a fresh context: building, reviewing against the standard, checking by use, researching | Depth and parallel work: a crate, a review, a check in an hour; a fresh reading that isn't anchored on the lead's | Seeing beyond the brief; knowing when to stop; a builder judging its own work | Each other (a builder never approves its work); the lead, which scopes and redirects; the machine, which can't be argued with |
| **The machine** (compiler, tests, lints, CI, captures) | What can be proven mechanically: types, behaviour under test, licenses, private names, every platform's build | Certainty at no attention: 632 tests, five platforms, every push | Only what it was told to check; tests that pass while the window can't do it | Reviewers, who plant faults so a test proves what it claims; the check by use, which found what no test could |

How each covers another, from this effort:

- The machine caught what agents missed: CI's Android build found that a pull request broke both phone samples.
- An agent caught what the machine missed: acceptance testing found that no window kept a person's settings, while every
  test passed.
- A reviewer caught what a builder missed: six must-changes in the first concept, among them a notice that came back
  after it was dismissed.
- The person caught what the lead missed: the toolkit refusing a person's fast clicks, rounds too small to judge, the CSS
  question being about runtime and not syntax.
- The lead caught what the person couldn't spend time on: hue rules measured against GitHub, Catppuccin, and Tailwind;
  every finding of every review, sorted into now and later.

## What each layer requires

The table above says what each layer does. The report goes deeper: what each layer must bring for the factory to work,
and at what depth. The person isn't asking for "do this and make no mistakes"; the factory moves the expertise it needs
from the person up to another level, and doesn't remove it. A first reading, to be tested.

### The person

What Jaime brought, sorted by the kind of knowledge each intervention needed (from [costs](costs.md)' interventions and
the questions answered), and the depth each needed:

| Kind of knowledge | Depth needed | Examples from this effort | What the lead would have done without it |
|---|---|---|---|
| **The problem's purpose** | Owning it | The platform is the foundation for many native apps, not one client; the full client is the evidence; Android matters | Picked a framework for one app; recorded the client as not the goal |
| **Architecture, independent of language** | Deep, from years of practice, much of it written down beforehand | One owner for each fact (C14); commands shared by keys and clicks (N7); the composition root; closed systems of Queries, Commands, Events, Reactors; downward layers; the crate factory | Wired the app by hand; let an Event hide in a Query; grown infrastructure inside the toolkit with no map |
| **Product and interaction judgment** | Experienced, from use | A click acts on what is under it, a double click is the person's discipline; debounce between Send and Stop; accessibility scored, not gated, for this audience | Made the toolkit guess at intent; failed a framework on a gate the audience doesn't need |
| **Taste** | A practiced eye | Palettes true to their themes, yellow being yellow; the middle way for light palettes | Kept the reds turning pink, or a palette whose yellow and orange were one |
| **Process and leadership** | Deep, from years of leading work | Iterations that realize a whole concept (Kaizen); "you are to your subagents what I am to you"; agents question their brief | Rounds too small to judge, or too large to report on |
| **Risk, cost, and boundaries** | Knowing the organization | Licenses; local inference free unless it overflows; secrets by the fnox convention; what stays private | Refused to spend at all, or spent where it shouldn't |
| **The technology's vocabulary** | Conversational: enough to ask a good question | "IPC/RPC perhaps (I vaguely know what these are)"; "What about iOS?"; "What are the issues with Iced?" | Nothing: the lead supplied the detail, and the person decided from principle (a thin client needs no daemons) |
| **The language and its libraries** | None | "I don't need to understand Rust" | — |

What it suggests, to be tested: the person needs depth in purpose, architecture, judgment, taste, and leadership, and
only enough of the technology to ask; the deeper the written architecture, the more of the person's knowledge reaches
the agents without the person in the room.

The person works at three timescales:

1. **Now:** live steering, a sentence that ends a wrong path.
2. **Before:** principles written long before, in the architecture, which agents cite by name without the person there.
3. **Ahead:** where the work is meant to lead, which decides what today's work must keep possible. The Elemental
   Architecture's brief ends on it: libraries interconnect to build systems, systems interconnect to build
   organizations, and organizations' platforms federate through queries, commands, and events; owned, not licensed.
   The native platform is one piece of that: the clients and edge programs of an organization's data platform, at home
   and forward, where links are denied, disrupted, intermittent, or limited. [Horizons](horizons.md) holds what that
   asks of this work.

Only the person holds the third; the lead can keep it in view only if it is written down. The report asks of each
decision which timescale it served.

### The lead

What it must bring: translating a principle into a design in this language; holding the whole while agents hold parts;
saying plainly what it doesn't know and asking at the right moment; scoping briefs so each returns something judgeable;
honest records, failures included. Where it fell short here, each a finding: it guessed at intent when it should have
asked; it reported too briefly to be checked; it sized rounds badly until told.

### The agents

What each must be given: a purpose, not only a task; the paths to read; what ends the work; leave to question the brief.
What it brings: a fresh reading and narrow depth. What it can't bring: the reason the work exists, unless the brief
carries it.

### The machine

What it requires of the others: gates designed by someone who knows what can go wrong, and faults injected to prove
each gate sees it. It brings nothing it wasn't asked for.

### How the report tests this

Each of Jaime's messages is classed by the kind of knowledge it used and its depth, and by what the lead was doing
before it; the time each took Jaime is set beside what it changed. The same for the lead's own corrections of its agents.
The answer the report owes another effort: what kind of person, with what knowledge, can lead a factory like this, and
what they must have written down first.

## How the process changed

Each change, who made it, what prompted it, and what it did. A change that didn't help is kept, marked so.

| Date | Change | From | Prompted by | Effect |
|---|---|---|---|---|
| 2026-12-19 | The builder never approves its own work: a reviewer against the standard, a verifier by use | The lead's first CLAUDE.md | — | Every slice since has had faults found after its own tests passed |
| 2026-12-19 | Each milestone gets its own report artifact | Jaime | One report covering two milestones | Each milestone's evidence stands on its own |
| 2026-12-20 | Spending agents well: one outcome per brief, five items, a report within an hour, check once on done code, inject a fault per test | Jaime | Long rounds whose waste showed only over several | Briefs became shorter; reports arrived on time more often |
| 2026-12-20 | The lead is to its agents what Jaime is to the lead: purpose, not only tasks; agents question their brief | Jaime | — | Agents now push back, e.g. the verifier refusing a check no window could do |
| 2026-12-20 | Each iteration realizes a whole concept (the iterative development process, after Kaizen) | Jaime | Four palette rounds too small to judge, a 13-item round too large | The first concept, settings drive the theme: 3.5 h, judged as a whole, and it set the next concept |
| 2026-12-20 | Reviewers write findings to a file the builder works from; a second round looks only at what changed | The lead | Findings lost between agents' reports | The second round took about a minute of tool use |
| 2026-12-20 | Acceptance testing is a separate step after review | The lead | Tests that passed while the window couldn't do what they claimed | It found that no window kept settings, which no test could |
| 2026-12-20 | Briefs mark points that each leave the branch compiling | The lead | A builder 2.5 h into a 90-minute brief, unwilling to report broken code | To be judged with the app shell |
| 2026-12-20 | The phone samples join the local check | The lead | A pull request that broke both, seen only by CI | To be judged |
| 2026-12-20 | A layer map, and crates that graduate from the toolkit (the crate factory) | Jaime | Infrastructure growing inside the toolkit | [Layers](../docs/layers.md); the first graduate, `native-tokens` |
| 2026-12-20 | One composition root; modules of Queries, Commands, Events, Reactors | Jaime, from the architecture | The app shell's design | [0006](../docs/decisions/0006-app-shape.md), C15 |
| 2026-12-20 | Each host's own standards, open ones first | Jaime | The app shell's shutdown | [Hosts](../docs/hosts.md), N8 |
| 2026-12-20 | Review copies get their own build folder | The lead | Its own brief: a shared `target/` let an injected fault into the worktree's binary | — |
| 2026-12-21 | Parity with the web client first, proposals as M5 variants; each brief names the web component it matches | Jaime | Settings built a proposal (radio rows) ahead of parity, and missed the mono default | [0007](../docs/decisions/0007-parity-first.md) |
| 2026-12-21 | Before a brief goes, the lead checks it is one whole concept | The lead | Three oversized briefs; the third builder split it itself | — |
| 2026-12-21 | An injected fault in a timing-dependent test runs three times | The builder | A live test that passed once with its fault in place | — |
| 2026-12-21 | Idiom first (C16) | Jaime | A runner that sent a create twice, with idempotency keys never compared | C16; uploads compared with tus and Idempotency-Key in M3 |
| 2026-12-21 | A report says what each test holds, and a test is named for what it asserts | The lead | A commit and a test's name that claimed keyboard reach the test didn't hold | The journal's fifth concept |
| 2026-12-21 | A test of what a tool hears reads it as the tool does, not the raw value | The verifier | A place in a group heard one too high, held in place by its own test | — |
| 2026-12-21 | Probe first; a builder's own checklist; CI alongside review with auto-merge; carried items as issues; two slices at once; mutation testing and a fast check (being tried) | The lead, accepted by Jaime | Every step's first review found a must-fix of a recurring kind; builders ran 2 to 5.5 hours against hour-long briefs; the full check ran two or three times a step; CI began after review | CLAUDE.md, "Spending agents well"; issues 35 to 46 |
| 2026-12-21 | The factory serves the client: a change answers a cost seen in feature work, in its simplest form; the factory's share of time kept under about a fifth; no bike-shedding | Jaime | Half of the afternoon went to the factory's own tooling (PRs 48, 55, 58) against one feature concept (focus) | CLAUDE.md |
| 2026-12-21 | Validation by what changed: each test, check and script runs only when its inputs change, layer by layer; the cost of each step measured | Jaime | Every step ran the whole suite and every check, often two or three times | CLAUDE.md |
| 2026-12-21 | The lead evaluates pace continuously and adjusts the way of working in small steps | Jaime | — | CLAUDE.md |
| 2026-12-21 | Every operation has one owner that brokers it; each review looks for one without, and each builder asks the owner before adding state | Jaime | Keyboard focus held in the state, the toolkit and two screens | C14; the reviewer's and builders' profiles |
| 2026-12-21 | Every injected fault is confirmed applied by a diff | The reviewer | Its own round-one claim, about a fault a shim never applied | Its correction is in the journal |
| 2026-12-21 | A capture before the commit | The builder | A cut-off button at 390 seen only after every test passed | — |
| 2026-12-22 | One test binary per crate, `tests/it/main.rs`; a changed test file runs its module alone (issue 50) | The lead's brief, from the builder's probe | Parallel links of 36 + 46 test binaries: a `native-toolkit` change's test build took 80 to 140 s (`native/`) and 44 to 94 s (`mikoshi/`), 11 to 15 rust-lld at once, 4.4 to 5.9 GB more memory | 3 to 8 s and 6 to 7 s, at most 4 linkers, 0.5 to 1.7 GB (`.agent/scratch/build-deps.sh`, three runs each) |
| 2026-12-22 | `check:fast` runs the plan's table only when the plan is `all`; CI's policy job runs it always | The builder's probe, accepted by the lead | 14 s of every `check:fast`, 21 to 36 s in all, with no script changed | `check:fast --own` on a `screen.rs` change 36.0 to 21.2 s, on a `native-toolkit` change 21.0 to 7.1 s |
| 2026-12-22 | Heavy work has one owner, `bounded.sh`: one job at a time, within a time and a memory; a hook refuses a build given without it | Jaime | A mutant that sent empty pieces for ever took all 30 GB, and the system closed Jaime's open programs: the run was bounded in time and not in memory, and heavy work started from a dozen places | The same mutant, run again within 8 GB, ended alone after 13 s. The mend's own first two forms had four faults, all found by reviewers |
| 2026-12-22 | CLAUDE.md cut from 1,900 words to 770, what every agent needs; the lead's rules in [leading](leading.md). The standards say each rule in a sentence, with a bar for Proven, and their evidence is a page of its own | The lead, agreed with Jaime ([0009](../docs/decisions/0009-tighten-then-screens.md)) | Working rules written in up to four places that disagreed; no rule of 24 promoted in three days, since nothing said what would prove one | To be judged |
| 2026-12-22 | A try by use runs with writes refused by the client, unless its target says that it writes | The lead, from a builder's own report | Stale click positions opened Delete on a real demo context; it wasn't confirmed | `look`'s targets; `Access::ReadOnly` |
| 2026-12-22 | The lead reads each CI run's result when the next report comes, not only what is still running | The lead | Two tests failed on Windows alone, over two pushes and about an hour, before anyone looked | [Leading](leading.md) |
| 2026-12-22 | A round is closed by name before the merge: what comes after goes to an issue unless it loses a person's work or place | The lead | Three small rounds followed checkpoint 3's third, each for one or two findings | [Leading](leading.md) |
| 2026-12-23 | Every finding is sorted before the merge: a check, a rule, or a record; the second of a kind becomes a check. The hook refuses a push while a check runs on the same work | Jaime's question, how mistakes are kept from coming again | The lead pushed a commit its author was replacing, and asked Jaime again what 0010 had settled; claims stronger than the code came up in three reviews on one day | [Leading](leading.md), `scripts/at-rest.sh`, C19, C20. Claims stronger than the code get no check: whether a sentence says more than the code holds takes reading both, so the list and the reviewer hold it. Watch: do the reviews find fewer of a kind they found before? |
| 2026-12-23 | Each slice's journal entry is a file of its own | The lead, by the rule above: a second time | Approved branches that conflicted on GitHub over the journal's top alone, each a merge, a confirmation and a run of CI again | `context/journal/`; watch: does the next pair in flight merge untouched? |
| 2026-12-23 | A copy of the work is trusted by `mise` as the work is | The lead, from two agents' reports: a second time | In a copy `python3` refused to run, so a reviewer's planted fault and an engineer's capture never went in; each run was wasted, and the first passed as if the fault were unseen | `copy-work.sh` |
| 2026-12-23 | A series of heavy runs takes the lock for each; a wait has a limit, and ends on a job's exit or on a line that it alone prints; the lead looks for who waits on nothing, and has a reviewer build in a copy under the main folder | The lead, from the day's last four slices | Eleven faults planted in one hold of the lock kept a probe waiting 38 min; a wait that counted words never ended, over an hour | CLAUDE.md, [Leading](leading.md). No check: `bounded.sh` can't tell a series from a long run, nor see a wait outside it. Watch: the minutes waited that reports name |
| 2026-12-24 | A light lane beside the build lock: 4 GiB and two minutes, `bounded.sh --light` | Two engineers, who had waited some 71 of 100 minutes and 100 of 115, their own queued jobs among them | Of the day's 402 bounded runs 284 took less than 4 GiB and two minutes, and waited for 79 longer ones, which held the lock for 268 of 397 minutes (systemd's own record) | Kept: with one builder 26 heavy runs waited 50 s in all, and 55 light ones 4 s; with two the heavy lane still queued ([costs](costs.md)). The first two numbers weren't taken again. Each lane counts what the other may still take |
| 2026-12-24 | Tests are built at opt-level 1, by one line in each workspace | An engineer who needed a run in two minutes and not ten | Since 2026-12-20 the ways to run fewer tests grew (layers, `check:fast`, `plant`), and nobody had asked why a run took nine minutes. 1,814 tests: 512 s to 78 s. An edit with its crate's tests: 94 s to 32 s, and 117 s to 42 s. Building costs more: 99 s to 253 s from nothing | Kept. **Ask why a thing is slow before building ways around it.** CI's test step, pull request 180 to 190: Linux 1,327 s to 830 s, macOS 1,732 s to 1,037 s, Windows 2,057 s to 949 s (one run of each, by the step's own times on GitHub) |
| 2026-12-24 | The parity matrix has one owner, the lead | The fresh agent's question | 27 of 46 merges of main since 2026-12-22 had files resolved by hand, the matrix in 8 | On trial |
| 2026-12-24 | A frame is recorded by a hash of all that it was given and did, before and after a change that should change nothing | Checkpoint A | 493,000 frames in some 840 tests. It caught a change that no test did. It didn't see a fault that the review found by reading, since no test led there | Kept for B's moves: it sharpens what tests reach, and reaches nothing more |
| 2026-12-24 | Before a brief or a finding changes how the program answers a person, Jaime's decisions of it are looked for and named, to a reviewer too | The lead, from its own mistake | On 2026-12-23 a reviewer of the drafts proposed that no second press of a double click act on another control, and the lead ordered it for every button. Jaime had refused that on 2026-12-20. The builder found the record and a test that holds it, asked, and changed nothing |
| 2026-12-24 | Profiles follow what an agent knows (interaction, design, the client's screens), and one that builds a screen reports a gap beneath it instead of working around it; what all agents need stands once, in CLAUDE.md | Jaime's question, whether the teams still fit the architecture | One profile built foundations, components and screens alike, and the same two rules stood in three profiles | On trial from checkpoint C: the gaps that are reported, and the rounds |
| 2026-12-24 | Who reviewed a cut reviews its mends, before the crates move | The lead, checkpoint B | Five rounds on the interaction found a fault in each of the first four, two of them made by the round before | The rounds were short, 2 to 7 minutes each, since the reviewer knew the code. What a mend breaks is found by who asked for it |
| 2026-12-25 | Before a larger design is built, its author writes the old and the new side by side, with the smallest change beside them, and tries the riskiest piece; not building it is a good answer | The lead, for checkpoint C | An hour and a half ended a design that worked and wasn't shorter. The review found the count unfair to it and kept the outcome | [Journal](journal/2026-12-25-m3-page-once.md) |
| 2026-12-25 | A small program that isn't the client is written on the crates by who would build the next screen | The design review | It met six difficulties in the crates that three readers hadn't | `native-components/examples/notes`; the contract runs over it |
| 2026-12-25 | A cause is set against the runs that passed before it is told | The lead, from its own mistake | The simulator's lost typing was laid to a burst that eight passing runs had too | The review of the mend |
| 2026-12-20 | A page of horizons: concepts out of scope worth a follow-on, and a lookout for them | Jaime | Native systems work beyond a thin client | [Horizons](horizons.md) |
| 2026-12-28 | CI builds the pages right after lint and before the tests | The lead's question after a lost job | Two jobs failed by a broken link in a page after all their tests, at 12 and 25 minutes | The step takes 16 to 25 s, and the tests still run after it fails ([journal](journal/2026-12-28-m4-pdf-locked.md)) |
| 2026-12-29 | "A test that passes with nothing done" joins the faults that reviews look for | Two reviewers and two authors in one night | A test of Approve could pass with no key ever sending, two tries of a confinement were refused by the kernel and not by our list, and a test of a call's place allowed more than the fault it was for | It stands in CLAUDE.md. Each of the three was mended and seen to fail |
| 2026-12-29 | The lead looks for the owner before asking for a tool | The lead's mistake, found in the review of 405 | A second way to lint for other systems was built beside `targets.sh`, which had done it since 2026-12-26 | None yet: C14 holds for what a brief asks for too |
| 2026-12-29 | Three builders and not four | The lead, from the lanes' log | The rule said "fewer while the build lane's wait is longer than its runs", and the lead hadn't looked: of the night's 333 runs, 179 waited two to ten minutes, 44 of those to run for six seconds or less | `MOST` in `worktree.sh`. Replayed on that night, 316 minutes of waiting and not 887, by a model that leaves out a quarter of the asking. The lead reads the log again on 2026-12-30 |
| 2026-12-29 | A property puts any of its steps into one frame | The review of 419 | 990,000 orders had passed at 738a4ec9, each key in a frame of its own. Mixed, seed 1 found that Tab and Enter before one frame approved what was out of view, on main since 65d42aed (2026-12-25), and seed 38 the fault that the review had found | `native-interaction/tests/it/standing.rs`; what a property's steps can't make, it can't find |
| 2026-12-29 | A look at something real before a shape is settled, beside the fixture | The lead, on the sound's track | Made-up speech has no hiss, so a curve that lifted the hiss of a real recording to half the height of its voices had passed every look | Two public recordings, kept out of the repository; the made-up sounds of the tests get a constant hiss |
| 2026-12-29 | Where a planted fault takes a guard out and no test fails, a test is looked for before the guard goes | The review of `mail`'s state | A guard was taken out as dead, since nothing failed without it. A person who narrowed, went forward and widened would have the same list behind them twice, by reading | It was so, and the guard is back with a test of those steps |
| 2026-12-29 | A branch is pushed early, without a pull request, so that its tests can run on the other machine | An author, looking back | A change's tests stood in the lane here for over twenty minutes and took three there, two hours after they could have | CLAUDE.md says so |

## In Jaime's words

Kept outside the repository, in `.agent/reports/quotes.md`, since the repository is public; quoted in the report only
with Jaime's consent.

## What another effort would need

A first list, to be tested by the report: an architecture written down for the agents to cite; a standard with gates a
machine runs; a working copy of the real service to check against; a person who sets direction and principles and
leaves the building to the factory; records that survive the lead's own memory (this folder); and permission to fail,
with the failures kept.
