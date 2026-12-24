# Costs and interventions

What the experiment spent, and each time a person had to step in. The report draws on it.

## Interventions

A row for each time a person answered, corrected, or unblocked the work after the go-ahead.

| Date | Milestone | What was needed | Why the agent couldn't |
|------|-----------|-----------------|------------------------|
| 2026-12-19 | M0 | Approval of the command that created the public repository and pushed to it | The session's permission check held it |
| 2026-12-19 | M1 | Agreement to allow MPL-2.0, and OFL-1.1 for fonts | It changed a decision Jaime had settled |
| 2026-12-19 | M1 | What the framework is for: a platform for many applications, under our control | The rubric weighed this one app, and the purpose beyond it is Jaime's to set |
| 2026-12-19 | M1 | Accessibility moved from a gate to a scored column | The rubric was stricter than the audience needs, and only Jaime could say so |
| 2026-12-19 | M1 | To weigh a client SDK of our own, and community crates in it | The lead had answered the question too briefly, and had priced it as if we would write most of it |
| 2026-12-19 | M1 | That the full client is the evidence for the strategy | The lead had recorded it as not the goal |
| 2026-12-20 | M2 | Accepting looser speed limits, measured on the whole screen | The limits were Jaime's, and the first measurement missed them |
| 2026-12-20 | M2 | Keys and clicks send the same commands, and operations are made reusable (N7, C12) | A convention for the whole platform, beyond what the slice asked |
| 2026-12-20 | M2 | State decoupled from what is drawn; each module states what it owns, derives, and keeps (C14) | An architectural direction, which is Jaime's to set |
| 2026-12-20 | M2 | How agents' work is scoped, and that the lead keeps improving it | The waste showed only over several rounds, and the rule is Jaime's |
| 2026-12-20 | M2 | Each click acts on what is under it; controls may declare a time to settle | The lead had made the toolkit guess at a person's intent |
| 2026-12-20 | M3 | Palettes true to their themes, each name in its hue; the middle way for light palettes; A13 | A matter of taste and of the themes' spirit, which is Jaime's |
| 2026-12-20 | M3 | Each iteration realizes a whole concept | The lead had made rounds too small to judge |
| 2026-12-20 | M3 | The crate factory and the layers; the composition root; modules of Queries, Commands, Events, and Reactors (C15); a thin client, with horizons for the rest | Directions for the whole platform, which are Jaime's |

## Milestones

Wall time is from commit timestamps. Tokens are recorded only when the session reports them.

| Milestone | Started | Ended | Agents run | Rework after review |
|-----------|---------|-------|------------|---------------------|
| M0 | 2026-12-19 | 2026-12-19 | 1, the handoff test | None reviewed; the handoff test's gaps were fixed |
| M1 | 2026-12-19 | 2026-12-19 | 20: 5 scouts, 6 builders, 4 verifiers, 4 reviewers, 1 for the progress report. About 4.4 million tokens, adding each agent's largest report; every report added together, resumed agents included, gives 7.3 million. The lead session isn't counted | Every sample that claimed to work had faults, found by use. Harness: ten faults, two of them escapes. 0002: sent back twice |
| M2 | 2026-12-19 | 2026-12-20 | About 20: builders, reviewers, and verifiers for each slice, two for the phones, and one for the progress report. About 4.7 million tokens, adding each agent's largest report; approximate. The lead session isn't counted. About 22 hours from pull request 10 to 19 | Every slice was sent back once by its review. 0002 was reopened by its own check and settled again. One round held 13 items and ran four hours, which led to the rules in CLAUDE.md. The phone checks lost six CI rounds of 10 to 18 minutes to their test scripts |

## Two checkpoints of M3 compared

Measured on 2026-12-23 from the agents' own logs: the tokens that the builder, the reviewer and the tester wrote. The
lead isn't counted, nor what each had to read.

| | Search (Q1 to Q8) | Add files (U1 to U6) |
|---|---|---|
| Begun, and done | 05:09, merged 11:38 | 16:33, accepted 20:55; merged by 21:25 |
| Hours a row | 0.81 | 0.73 to its acceptance, 0.81 to its merge |
| Tokens written: builder, reviewer, tester | 433k, 103k, 141k | 436k, 58k, 106k |
| Tokens a row | 85k | 100k |
| Verdicts of the review | 8 | 5 |
| Rounds of use | 4 | 2 |

Fewer rounds is the gain that shows. Hours a row didn't fall and tokens a row rose. It is one sample of each, of rows that
aren't alike, and the ground laid for Add files (0013's files, and four moves of structure) isn't in it.
