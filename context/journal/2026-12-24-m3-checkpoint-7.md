# 2026-12-24: checkpoint 7 by use

**A tester who built none of it used it beside the web client,** with real answers of the workstation's own model, on
this experiment's Mikoshi: 87a7365 from 04:32 to 05:07, and e692086, with the mends, from 07:04 to 07:20. No call was
ever approved that they hadn't chosen, in any run: by keyboard and by pointer, with the connection cut before and after
the decisions arrived, with the web client deciding while choices stood here. Three more looks, at the select, are
[below](#the-select-used-three-times). The scripts and captures are in that worktree's `.state/verify/`; their contexts
and items were deleted by their ids.

| First look, 87a7365 | What failed, which every test and review had passed | Second look, e692086 |
|---|---|---|
| H12 | "Always allow" could be ticked out of view at 390 with the largest text; Enter in a note was swallowed; trouble was told twice | Passes |
| N2 | After an answer to decisions was lost, the next call that waits wasn't told | Passes |
| H14 | Each saved answer left a link over the conversation; five of them filled a narrow view | Passes |
| H9 | The status of the chosen sub-agent out of view at the largest text | Fails still, for a long name; the select mends it |
| the rest | Pass, with smaller faults | Pass |

The causes and mends are in [asking](2026-12-24-m3-asking-used.md) and [kept](2026-12-24-m3-kept-used.md). The second look
found one more: Space chose nothing in a group of radio buttons in which nothing was chosen.

**How each was sorted** ([leading](../leading.md)):

- **A check:** a test of what is in view asks for the whole control, by `support::in_view_of`; the old one took 60 points of
  it as all. No two parts of a view lie over each other, held over several views and sizes.
- **A rule, in leading:** a builder tries a screen with many of whatever can grow. Nobody had saved five answers.
- **A rule, in leading:** where the web client has a control that we lack, that is a question for the lead and not a
  reason for another control. The choice of agent was a group of radio buttons only because we had no select; Jaime asked
  why (2026-12-24). It took room from the conversation, from which three faults of the first look came.
- **A rule, in leading:** each part is used by a tester as soon as it runs on the service, not all of them at the end.
- **A record:** a sub-agent that was stopped is "running" again after a restart, since the service says so; a message to it
  waits and is never answered (S16 of [mikoshi](../mikoshi.md)).

**Not seen:** two calls of one agent in one turn, since the model makes one at a time; a sub-agent that failed; a real
extraction's origin; a rule refused by the service itself; a screen reader, since only the accessibility tree was read.

## The select, used three times

| Look | What failed | Then |
|---|---|---|
| Third, b9ca644 | The closed line said how the agent stands and not which one it is, at 390 with regular text. Every second choice by keyboard threw the focus to the page's heading | The name stands alone, cut in its middle, and how it stands is beside or beneath. A landing compares the control's generation, not its name alone |
| Fourth, 35e27d2 | Nothing. The focus stayed through 24 choices by keyboard; an open list followed an agent that changed and one that came | Passes |

**The lead's own mistakes here:** it judged the select by a picture at 1280 and called it right, though the builder had
said that the name was lost at 390. And to save room it had the quotation marks taken from a sub-agent's name, which let
a model name one "The main agent" and have it read as ours, where a person decides on its calls. The review found it by
reading, and the tester by having a real model do it. **A rule, in leading:** what tells a person whose words they read is
never dropped to save room.

The fifth look, at d727726, found the marks whole at every size, and "The main agent" told from ours. Closed at 390 with
the largest text, two names alike in their first seven and last three characters would still look the same; the open list
has them whole. It also found that a program started at the very moment the old one closes opens nothing (issue 183).
