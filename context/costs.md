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
| M3 | 2026-12-20 | 2026-12-26 | About 200 agents' logs, most of them of standing agents that were resumed. At least 25 million tokens written by them and 2.7 million by the lead, by their logs; what was read isn't counted, so these don't compare with the rows above | Every slice went to a reviewer, and every checkpoint to a tester, who found faults in each. The foundation was rebuilt between checkpoints 7 and 8 |

## Three checkpoints of M3 compared

Measured from the agents' own logs, the first two on 2026-12-23 and the third on 2026-12-24: the tokens that the
builders, the reviewers and the tester wrote. The lead isn't counted, nor what each had to read.

| | Search (Q1 to Q8) | Add files (U1 to U6) | Work with the agent (15 rows) |
|---|---|---|---|
| Begun, and done | 05:09, merged 11:38 | 16:33, accepted 20:55; merged by 21:25 | 21:27, accepted 12:30 the next day, at its fifth look |
| Hours a row | 0.81 | 0.73 to its acceptance, 0.81 to its merge | 1.0 to its acceptance |
| Tokens written: builders, reviewers, tester | 433k, 103k, 141k | 436k, 58k, 106k | 1,608k, 365k, 170k |
| Tokens a row | 85k | 100k | 143k |
| Verdicts of the review | 8 | 5 | not counted |
| Rounds of use | 4 | 2 | 5 |

From Search to Add files, fewer rounds was the gain that showed. The third is the dearest so far:

- **530k went to mends and to a control built twice:** three slices after the first use, the choice of agent among them,
  which was a group of radio buttons first and then a select. That is a third of what the builders wrote.
- Approvals had the deepest review, which is what they are for.
- From 06:00 up to four agents built at once behind one build lock, some of them on other work, and most of their reports
  name the wait. [Leading](leading.md) says one or two; the lead broke its own rule.

It is one sample of each, of rows that aren't alike. The ground laid for Add files (0013's files, and four moves of
structure) isn't in it, nor the drafts' own type, 259k, before the third. What the foundation's checkpoints change is to
be read against this table.

## The foundation's checkpoints

| | A, the toolkit's memory is closed | B, the crates | The design review | C, a page said once |
|---|---|---|---|---|
| From the first brief to the last acceptance | 12:24 to 17:20, about 5 hours | 17:18 to 23:51, about 6.5 hours | 23:56 to 02:10, to the last merge, about 2 hours | 01:34 to 05:58, about 4.5 hours |
| Tokens written: builders, reviewers | 427k, 121k | 826k, 217k | 218k, 154k | 389k, 123k |
| Builders at once | 1, then 2 | 2, then 1 | 2 | 1 |
| Rounds of review | 3 and 4, for its two branches | 3 for the layout, 5 for the interaction; the surface's weren't counted | 2 for the code, 4 for the scripts, of which 2 for the simulator's typing | 1 of the plan, then 2 for each of its three parts |
| Faults that a review found and no test did | 2: a regression by which Enter could press what nobody had seen, and a key that reached a field that came after it | 5 that a person could meet: one id on two waiting calls showed a card without a choice, and ended a debug build; a control that a layout forgot would vanish without a word in a release; Tab's order and the drawn one differed in a narrow window; a focused card pulled back who scrolled away while the conversation grew, a regression of the same evening; what came while a person scrolled was never shown. And three ways to use a crate wrongly in silence, now refused by types | 1 in a test's own helper; none that a person could meet | 3 on the approvals: a press meant for one call chose for another that had its id, which the service as it is never sends; two calls of one name could both be chosen on, and the service then refused the send; and, by a test that the review asked for, Send sent a choice that had come back unseen |
| What a person would notice | Lists and a panel that Tab came to out of view, a name that lay over text; a key that reached a field that came after it | 40 waiting calls take 2 ms a frame and took 14; a wheel and Tab in one frame no longer hide where Tab went | Nothing | A tool is told where a failure's alert stands; a 1 MiB approval takes 0.40 ms a frame and took 0.59; two waiting calls of one name say why nothing can be sent |

**The moves moved nothing on the screen:** `mise run look:places -- ef46ec9`, at a66db42, found all 1,200 windows the same.

**The light lane, on trial through B.** Before it, two engineers waited about 71 of 100 and 100 of 115 minutes. In B's
last task, 50 minutes long with one builder at work, 26 heavy runs waited 50 s in all and 55 light ones 4 s, by its engineer's own notes. With two
at once the heavy lane still queued: one engineer reckoned 20 to 30 minutes in two hours. Timing runs did the most harm,
over an hour of both lanes for one question, so a brief now caps them.

## Checkpoint 8, "Watch it work"

Eight rows: the stages of an item (I7 to I9) and the signal flow (F1 to F5), the first two screens on the foundation's
crates. Measured from the agents' logs as above, on 2026-12-25.

| | The stages (I7 to I9) | The signal flow (F1 to F5) | Both |
|---|---|---|---|
| From the brief to the merge | 07:14 to 11:58 | 12:01 to 19:03 | 1.5 hours a row |
| Tokens written: builders, reviewers, tester | 165k, 52k, 33k | 617k, 95k, 97k; of these 187k and 40k are the groundwork of the day before | 132k a row; 104k without the groundwork |
| Verdicts of the review | 2, then the lead read the last mend | 3 | |
| Rounds of use | 1 | 3: F2 and F5 failed, then F5, then none | |

**Did the foundation pay? Not in tokens or hours a row, so far.** With its groundwork a row cost 132k, near Work with the
agent (143k) and above Search (85k) and Add files (100k). With the three slices named below, which the two screens gave rise
to, it was about 213k, the dearest of all. The hours leave out the groundwork, about three the day before. The rows aren't alike, and
the wait for the build lanes, 5 to 10 minutes a run by the engineers' reports, was longer than in any checkpoint before.

**Where it showed is who found the faults.** Of the 35 that were counted while the signal flow was built, 26 were stopped by
the compiler, Clippy or the contract, most of them slips that no person would have met, 4 were seen by eye, 3 met by the slice's own
tests, 1 by an older test and 1 by the measure of frames. After that the review found 4 that had to be mended and the tester 2 that failed a row, both
about what moves while events arrive. No check of ours saw that kind; `arriving` and `holding` try it now.

**What the two screens found beneath them is worth more than their rows:** a page that moved what a person read (225), a
control that changed its meaning under a press (226), a change of a person's own that was told wrongly, "it wasn't renamed"
of a rename that went through (232), and "Nothing was changed" where that wasn't known (231). Each has one owner now.
These cost 642k, which the table leaves out: 126k for 225, whose review is in the stages' figure, 280k for
226 with its review, and 236k for the builder of 231 and 232 together, whose review isn't in it.

**Lines without tests:** the signal flow takes 733 (`signals.rs` 271, `events.rs` 462), more than any older screen of like
reach (`search.rs` 424, `rules.rs` 484, `uploads.rs` 559); the stages take 243, fewer than any of those. So the crates haven't made a
screen shorter by themselves.

**What it is judged by** (Jaime, 2026-12-25, on these numbers): that it scales, can be maintained, and lets further applications be built
in one consistent manner is well worth the little that it gave at once. Nothing measured here shows those three yet. What
would: a second application on the same crates, and what a change costs in a few months.

## Checkpoint 9, "Finish"

Ten rows: PDF (I4), sound and video (I5), every dialog's focus (S7), and what holds on every screen (X1 to X7). From checkpoint
8's merge, 2026-12-25 19:04, to its own, the next day at 20:42. Counted on 2026-12-26 from the agents' logs, every token written
between two merges, mends and groundwork among it; checkpoint 8 is counted anew by the same rule, so that the two compare. The
tables above count what was named for a row alone, and don't compare with this one.

| | Watch it work | Finish |
|---|---|---|
| From merge to merge | 12 hours | 26 hours |
| Tokens written: builders, reviewers, testers | 1,863k, 274k, 181k | 5,011k, 720k, 669k |
| Together, and a row | 2,317k; 290k | 6,401k; 640k |

**It is the dearest by far, and most of it wasn't for its rows.** Some 44 pull requests came in while it ran. About a third
were for its own rows. The others were mends that use had asked for (approvals, where the focus shows, Undo, a double click,
what stays after a failed read) and the factory (the build machine, smaller builds, the locks). A row costs what it turns up,
and this checkpoint had the last look at every screen.

**What the lead would do otherwise:** say beforehand which finds go in before a milestone's end and which are issues. Each of
these was worth mending, and nobody weighed them together.
