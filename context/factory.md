# The factory

The experiment's second finding, beside the client and the standard: a way of working, a software factory of agents led
by one session and steered by one person, that builds a platform from the bottom up. Jaime saw it, on 2026-12-20, as an
evolution in effectiveness, velocity, and enjoyment, and as a way that could be scaled out to other efforts: bottom-up,
agentic modernization of technological strategy, applied to real problems. The final report gives it a part of its own; this page gathers what that part needs, as it
happens, so that nothing depends on memory.

## What the report must show

Each with its source, so that each claim in the report is evidence and not recollection:

| Question | Measured by | Kept in |
|---|---|---|
| **Effectiveness:** what was built, and how good is it? | Parity rows passed by use; standards held in code; faults found, and by which check (review, check by use, CI, Jaime) | [parity](parity.md), [STANDARDS](../STANDARDS.md), the reviews in each worktree's `.agent/review/` (archived in `.agent/archive/`) |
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
- An agent caught what the machine missed: the check by use found that no window kept a person's settings, while every
  test passed.
- A reviewer caught what a builder missed: six must-changes in the first concept, among them a notice that came back
  after it was dismissed.
- The person caught what the lead missed: the toolkit refusing a person's fast clicks, rounds too small to judge, the CSS
  question being about runtime and not syntax.
- The lead caught what the person couldn't spend time on: hue rules measured against GitHub, Catppuccin, and Tailwind;
  every finding of every review, sorted into now and later.

## How the process changed

Each change, who made it, what prompted it, and what it did. A change that didn't help is kept, marked so.

| Date | Change | From | Prompted by | Effect |
|---|---|---|---|---|
| 2026-12-19 | The builder never approves its own work: a reviewer against the standard, a verifier by use | The lead's first CLAUDE.md | — | Every slice since has had faults found after its own tests passed |
| 2026-12-19 | Each milestone gets its own report artifact | Jaime | One report covering two milestones | Each milestone's evidence stands on its own |
| 2026-12-20 | Spending agents well: one outcome per brief, five items, a report within an hour, check once on done code, plant a fault per test | Jaime | Long rounds whose waste showed only over several | Briefs became shorter; reports arrived on time more often |
| 2026-12-20 | The lead is to its agents what Jaime is to the lead: purpose, not only tasks; agents question their brief | Jaime | — | Agents now push back, e.g. the verifier refusing a check no window could do |
| 2026-12-20 | Each iteration realizes a whole concept (the iterative development process, after Kaizen) | Jaime | Four palette rounds too small to judge, a 13-item round too large | The first concept, settings drive the theme: 3.5 h, judged as a whole, and it set the next concept |
| 2026-12-20 | Reviewers write findings to a file the builder works from; a second round looks only at what changed | The lead | Findings lost between agents' reports | The second round took about a minute of tool use |
| 2026-12-20 | The check by use is a separate step after review | The lead | Tests that passed while the window couldn't do what they claimed | It found that no window kept settings, which no test could |
| 2026-12-20 | Briefs mark points that each leave the branch compiling | The lead | A builder 2.5 h into a 90-minute brief, unwilling to report broken code | To be judged with the app shell |
| 2026-12-20 | The phone samples join the local check | The lead | A pull request that broke both, seen only by CI | To be judged |
| 2026-12-20 | A layer map, and crates that graduate from the toolkit (the crate factory) | Jaime | Infrastructure growing inside the toolkit | [Layers](layers.md); the first graduate, `native-tokens` |
| 2026-12-20 | One composition root; closed systems of Queries, Commands, Events, Reactors | Jaime, from the architecture | The app shell's design | [0006](decisions/0006-app-shape.md), C15 |
| 2026-12-20 | A page of horizons: concepts out of scope worth a follow-on, and a lookout for them | Jaime | Native systems work beyond a thin client | [Horizons](horizons.md) |

## In Jaime's words

Kept outside the repository, in `.agent/reports/quotes.md`, since the repository is public; quoted in the report only
with Jaime's consent.

## What another effort would need

A first list, to be tested by the report: an architecture written down for the agents to cite; a standard with gates a
machine runs; a working copy of the real service to check against; a person who sets direction and principles and
leaves the building to the factory; records that survive the lead's own memory (this folder); and permission to fail,
with the failures kept.
