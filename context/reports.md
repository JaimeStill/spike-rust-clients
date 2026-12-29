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

The one-page design of the experiment, named as the article is, is a **draft**: [Autonomous Agent R&D](https://claude.ai/artifact/7aUFkB6wJFFLhpMgSuCPKy), made on 2026-12-28 after Stone
Librande's [One-Page Designs](https://www.stonetronix.com/gdc-2010/OnePageDesigns.ppt). Its drawing is the five things that the experiment tests, one upon the other: the way of working, the design principles, the Rust standard, the platform and
the app, with a question and an answer beside each. They aren't the layers of [layers](../docs/layers.md). It isn't
kept up from one milestone to the next: it is made anew from M7's results (Jaime: "it will read better when the spike is complete and we
have the results in hand"). Then someone new to the project tries to explain it back after a minute with the page, and if they can, the
format is written down for the Standards Lab.

"Who can open it" is as of 2026-12-20. Only Jaime changes that, so ask the artifact tools and don't trust this table.

## Drawings

What Jaime chose from, before it was built ([leading](leading.md)). All were made on 2026-12-28, and Jaime can open them. The last
five and the one of the shortcuts show what was settled. The others still show what was offered, and what became of it is in the principles.

| Drawing | Link | What it became |
|---|---|---|
| How a list looks, in four styles | [2vHC9q3fc6oeje1mSaNFaN](https://claude.ai/artifact/2vHC9q3fc6oeje1mSaNFaN) | D4, D16 to D18 |
| Three layouts | [JtqK466AdTEJiKQ1y5eFgH](https://claude.ai/artifact/JtqK466AdTEJiKQ1y5eFgH) | D15; the choice is after use |
| Actions at every width | [BYogWYB37M435wdkxgCywW](https://claude.ai/artifact/BYogWYB37M435wdkxgCywW) | D29 |
| Moving by keyboard | [9pWjZpxxMrMXYik21KqrRe](https://claude.ai/artifact/9pWjZpxxMrMXYik21KqrRe) | To be written with the keys |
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
