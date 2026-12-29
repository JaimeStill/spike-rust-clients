# Reports

Each milestone ends with a progress report for general readers, a Claude artifact of its own. What one holds is in
[milestones](milestones.md). This page is how a new session finds them and makes the next.

| Report | Link | Who can open it | Made |
|---|---|---|---|
| Autonomous Agent R&D, the article it all follows | [SEZTZSYVCmzq84WC5hXrjT](https://claude.ai/artifact/SEZTZSYVCmzq84WC5hXrjT) | Anyone | 2026-12-19 |
| Agent R&D: Milestone 0 | [Rm1CAZ85aQrPR9Fu2VhvjY](https://claude.ai/artifact/Rm1CAZ85aQrPR9Fu2VhvjY) | Jaime | 2026-12-20 |
| Agent R&D: Milestone 1 | [4cAXG1AZdLmTMdVxjFxfTg](https://claude.ai/artifact/4cAXG1AZdLmTMdVxjFxfTg) | Jaime | 2026-12-20 |
| Agent R&D: Milestone 2 | [YJAMwjKwyxK8rmhfd68K1Z](https://claude.ai/artifact/YJAMwjKwyxK8rmhfd68K1Z) | Jaime | 2026-12-20 |
| Agent R&D: Two Days In, a progress brief for a colleague | [7tSUbMjgEFJyjUAcCFbYam](https://claude.ai/artifact/7tSUbMjgEFJyjUAcCFbYam) | Jaime | 2026-12-21 |
| Agent R&D: Milestone 3 | [UrXPB5HBcLFXEL6wkiEVSJ](https://claude.ai/artifact/UrXPB5HBcLFXEL6wkiEVSJ) | Jaime | 2026-12-26 |
| Agent R&D: Milestone 4 | Not made | | When M4 ends |

"Who can open it" is as of 2026-12-20. Only Jaime changes that, so ask the artifact tools and don't trust this table.

## One-page designs

After Stone Librande's [One-Page Designs](https://www.stonetronix.com/gdc-2010/OnePageDesigns.ppt), which Jaime brought on 2026-12-28: one drawing that
carries the idea, with the words around it. The experiment is too much for one of them, so it gets **an overview, and a page for each of the five things that
it tests**. Jaime: "it would help us articulate each layer of focus as a complete idea rather than a side note in one design". They aren't the layers of
[layers](../docs/layers.md). The questions, the drawings, the times and the rules below are the lead's proposal, to which Jaime said yes the same day.

**The trial's verdict,** which is Jaime's: not given yet. On 2026-12-28, of the first version: "We'll revisit Way of Working at some point tomorrow
and clean it up. I think we can do better with cleaned up vocabulary and a tighter, more focused articulation of the concept. It's a solid start
though". It is reworked together with Jaime, and not before.

| Page | Its question | What its drawing shows | When | Where |
|---|---|---|---|---|
| Autonomous Agent R&D, the overview | What are we testing, and what came of it? | The five, one upon the other | Drafted on 2026-12-28. Made anew at M7, when it leads to the other five | [7aUFkB6wJFFLhpMgSuCPKy](https://claude.ai/artifact/7aUFkB6wJFFLhpMgSuCPKy) |
| Way of working | How much of a project can one person hand over to agents? | One real change, through everyone who handled it | The trial, on 2026-12-28. Made anew at M7 | [YHVM6rHHejQRx4ftaG46sb](https://claude.ai/artifact/YHVM6rHHejQRx4ftaG46sb) |
| Platform | Could we build other apps on the same foundation? | The crates and how they fit together, with Mikoshi and the notes app on them | M7, once the notes app of M5 has answered it | Not made |
| App | Can AI agents build a complete app? | Its main screen, with the design's choices around it | M7, once M4 has settled the design, M5 reviewed it and M6 brought the devices | Not made |
| Design principles: the architecture's, which the lab's web services follow, and not [the interface's](../docs/design-principles.md) | Do the principles we use on the web work for desktop apps? | A few of them, such as `downward-dependencies` and `composition-root` of the lab's architecture, each in a web service's code and in a crate of `native/` | M7, once M5 has reviewed the whole code | Not made |
| Rust standard | What rules should we follow when we write Rust? | One rule's way from a fault to proven in working code, with all the rules along it | M7, after the standard itself | Not made |

- **The trial decides whether the other four are made.** If Jaime finds that one layer doesn't hold as a complete idea, the layers stay parts of the overview. The
  overview is made anew in either case.
- **None is kept up between milestones,** since they "will read better when the spike is complete and we have the results in hand" (Jaime, of the
  overview). What a page says is true on the date it bears.
- **Each stands alone,** for someone who hasn't seen the others. One that can't fill a page without padding goes back into the overview.
- **Before Jaime sees one,** someone new to the project explains it back from its picture alone. What they had to look at twice is mended.
- **In M7 they come last,** after the milestone's report: the platform, the app, the principles and the standard, then the way of working again, and the overview at the end, from the pages beneath it.
  Then the format is written down for the Standards Lab, if Jaime wants it there.

**The idea beyond this experiment** (Jaime, 2026-12-28): a concept that is complex enough deserves more than its one page: designs of a higher
resolution, each on one layer of the whole. When a layer deserves one, by the lead's judgment and not yet tried: it has a question that someone would come for, and a drawing that isn't the
overview's drawn larger. It is a candidate for the Standards Lab, for experiments, architecture and project concepts alike.

Each is made by a script in `.agent/reports/`, `one-page/` and `way-of-working/`; the second has a `check.sh` that takes its picture and finds
what overflows. How they are to sound is step 5 of "Making the next one", below.

## Drawings

What Jaime chose from, before it was built ([leading](leading.md)). All were made on 2026-12-28, and Jaime can open them. The last
five and the one of the shortcuts show what was settled. The others still show what was offered, and what became of it is in the principles.

| Drawing | Link | What it became |
|---|---|---|
| How a list looks, in four styles | [2vHC9q3fc6oeje1mSaNFaN](https://claude.ai/artifact/2vHC9q3fc6oeje1mSaNFaN) | D4, D16 to D18 |
| Three layouts | [JtqK466AdTEJiKQ1y5eFgH](https://claude.ai/artifact/JtqK466AdTEJiKQ1y5eFgH) | D15; the choice is after use. `mail` departs from it in one thing, the lead's (2026-12-29): a context's files and chats keep their two tabs, where the drawing has the chats over the files in one list, since many chats would push the files out of sight |
| Actions at every width | [BYogWYB37M435wdkxgCywW](https://claude.ai/artifact/BYogWYB37M435wdkxgCywW) | D29 |
| Moving by keyboard | [9pWjZpxxMrMXYik21KqrRe](https://claude.ai/artifact/9pWjZpxxMrMXYik21KqrRe) | "By direction is definitely the right approach" (Jaime, 2026-12-28); to be written with the keys |
| Every keyboard shortcut | [Bef16BFFQGrqqfU6cwC7cD](https://claude.ai/artifact/Bef16BFFQGrqqfU6cwC7cD) | To be written with the keys |
| A file and its controls | [H3Mjm5r9ZYLcDWsVtw2CPH](https://claude.ai/artifact/H3Mjm5r9ZYLcDWsVtw2CPH) | D19, D20 |
| A chat, turn by turn | [5dSZeWkzjzqa1W45qrKt3S](https://claude.ai/artifact/5dSZeWkzjzqa1W45qrKt3S) | D21 to D23 |
| Progress, problems and empty places | [JNRrGEPXiLyw57DASQa46a](https://claude.ai/artifact/JNRrGEPXiLyw57DASQa46a) | D24 to D27 |
| Seeing a sound play | [BvDW1ncMuSRQHjnQ8JCyw1](https://claude.ai/artifact/BvDW1ncMuSRQHjnQ8JCyw1) | D28 |
| Finding a chat | [BbwD56S72zGcVYBycPiZTN](https://claude.ai/artifact/BbwD56S72zGcVYBycPiZTN) | D31 |

## Rules Jaime set

- One artifact for each milestone. Never combine two, and never replace an earlier one. A correction to a report goes
  in that same artifact, as a new version.
- The same style and format as the article and the reports before it, for general readers, in plain words.
- Each links to the one before it.
- From M2 on, each holds a map of the signal flow, and of what data each module owns, derives, and keeps (C14).
- Jaime is told of it with a notification and gets the link.

## Making the next one

1. Read the report before it with `read_artifact`, for the style and the structure. The artifact is the source of
   truth. Copies and the scripts that built them are in `.agent/reports/m0/`, `m1/`, and `m2/`, which Git
   ignores, so another machine won't have them. Start from the last report's page and not from its `build.py`, which
   reads an old session's transcript.
2. Build in `.agent/reports/mN/`: `index.html` with its pictures beside it as `.webp`. Pictures show demo data only.
3. Check each figure against the records: the journal, [costs](costs.md), the decisions, and `git log`.
4. Run the private patterns (`scripts/lint-private.sh`) over its text. It has to pass here too.
5. Read the first article before writing, and what is written beside it afterwards, for the voice alone: whole paragraphs that explain, and none of our records' shorthand. Someone who hasn't
   seen the project does this too, before Jaime does (Jaime, 2026-12-28, of M3's first version). Short texts need it most: the one page's first
   words were slogans, in matched pairs, each part closed with a neat line, and read "far too much like generative AI" (Jaime). What mended them was to
   answer each question as if a colleague had asked it aloud, and to name the thing itself, "one keyboard setting", in place of a phrase for it.
6. Look at it in a browser, wide and narrow, light and dark.
7. Create it with `publish_files`, titled `Agent R&D: Milestone N`, without a `slug`. Read the tool's guide first.
8. Add its row here in the same commit as the milestone's close.

For the signal flow, Jaime has made maps of this kind for other systems. `list_artifacts` finds them by "signal", and
their form is worth reading first. They are private, so nothing from them goes into this repository.

Each report from M3 on lists what was added to [horizons](horizons.md) in its milestone.
