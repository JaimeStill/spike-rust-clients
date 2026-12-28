# Design principles

What we have learned about designing the interface, so that the next screen, and the next app, starts from it. Each principle comes
from something that went wrong or worked in use, and says how we would notice if it were broken.

**When one is added:** at every review by Jaime, and whenever a screen is changed because it didn't feel right. Whoever makes the change
writes the principle in the same pull request, or says why the fault teaches nothing beyond itself. What belongs to this app alone
goes in [its own page](interface.md). M5 tests each principle against the whole app, and M7 takes those that held into the standard.

**Status:** *New* is a principle that the app doesn't follow yet. *Followed* names the change that made it so. *Held* names the check that
fails when it's broken.

## The app as a whole

| # | Principle | What taught it | How we would notice | Status |
|---|---|---|---|---|
| D1 | **One screen is never judged alone.** A screen is held against the others in the app before it is held against anything else | M3 compared each screen with the web client's, and never with its neighbors. The result was several ways to do one thing | Each review looks at all the screens that hold the same kind of thing, side by side | New |
| D2 | **The same action looks the same and stands in the same place everywhere** | Download was a button under a PDF, a link above a picture, and a button within a video | One component draws an item's actions, and no viewer draws one of them itself | New |
| D3 | **The space around a thing is for that thing's own controls** | A video's frame held Download and "Open a copy", and beneath it stood "Show the stages", while its own controls took half the width of the picture | What stands in or against a viewer's frame acts on what it shows, such as pages, zoom or play, and has the frame's width to use | New |
| D4 | **A list is one component with one row style,** whatever it lists. What is selected or focused is marked from edge to edge | The tree, the items and the search results differed in font, frame and spacing, and the tree's selection stopped short of its edge | A row is laid out and filled by `Row` in `native-components` alone, and a capture shows the lists side by side | Followed: `m4-parts`, for contexts, items, search results, chats, uploads, tool rules and answers. Events follow with an item's Details |
| D5 | **Say a thing once.** Where one part of the window shows it, another doesn't repeat it | The current context stood in the tree, above the tree, and above the content | On each screen, count the places that show the same fact | Followed for the context, by `a_context_is_named_once_over_what_it_holds`: beside the open tree the content doesn't name it again, and where the tree is put away it does. *Items*, *Search* and *Chat* no longer stand over what they name. The path over the tree still repeats the row that is filled in it, until the actions of a context move into its bar |
| D6 | **Show the exception, not the rule.** A mark that nearly every row carries tells nobody anything | "explicit" stood on nearly every context, and "completed" on every item (the lead's own finding, in Jaime's captures) | A mark that most rows carry is left out, and a tool can still be told of it | Followed: "explicit", "completed" and "in content" are gone from view |
| D7 | **What people come to do is a place of its own.** It isn't a tab inside something else | Chat was a tab within a context, so a person had to remember where a conversation was held | Each main task has a place that is reached by one press from anywhere, and that shows all of its kind without a context being chosen first | New |
| D15 | **One structure, and a few layouts made with care.** A person may choose a layout from a short list. It decides which parts of the window stand open and where, and nothing else. Nobody arranges the parts by hand, and the first layout is good for a person who never chooses | Jaime saw a benefit in each of three layouts, and wanted choice without losing "a consistent structure and identity". The limits are the lead's, and Jaime concurred (2026-12-28) | One walk over every layout finds the same rows, actions, keys, header and way of approving in each. A new screen is written once for all of them | New |
| D16 | **Choosing a thing moves nothing.** What is chosen or focused is told by what lies behind it and around it, never by letters of another weight or size | A chosen context was bold, so its name could need a second line and push every row beneath it. We spent days on keeping the rows still, and the bold told nothing that the fill didn't | A test chooses each row of a tree at several widths and compares where every word stands | Held: `choosing_a_row_moves_nothing_and_fills_it_from_edge_to_edge` |
| D17 | **A region has one left edge, and all its words begin on it.** What is drawn behind them may go past it, to the edge of the region | In one view the path, the heading, the count and the rows began at places up to 4 pixels apart, since each kept its own room for a ring around it. A ring within a row needs none | Captures; no check yet | Followed in lists and the lines over them |

## Keys and the pointer

| # | Principle | What taught it | How we would notice | Status |
|---|---|---|---|---|
| D8 | **Keys belong to the kind of control, not to the screen.** Every list, tree, row of tabs, toolbar and document is used with the same keys wherever it stands | The settings felt right because they had their own keys, H, J, K and L among them. No other screen had them | The keys of a kind are declared once, and a test walks every screen with them | New |
| D9 | **A key that is shown works, as a person presses it.** A test of a shortcut presses the key itself, through the window | The hints name Alt with an arrow. Jaime found it dead, and later working. Our screens' tests skipped the key and called what it does | Each shortcut that is shown is pressed by a test as a real key. That alone wouldn't have caught this fault, whose cause isn't known yet: the backend had such a test | New |
| D10 | **Hiding something lasts until the person asks again.** A new act, such as coming back with the pointer, asks again | Escape hid a hint, and hovering didn't bring it back while the control had the focus | A test hides a hint by Escape, leaves with the pointer, and comes back | New |
| D11 | **The app's name leads home** | A click on it did nothing | A test clicks it from an item and from a chat, and arrives at the root | New |

## What is told about work

| # | Principle | What taught it | How we would notice | Status |
|---|---|---|---|---|
| D12 | **What is known of a thing stands with that thing,** and stays when the work is over | Signals and Events were a place of their own that was empty unless something was being processed, and hard to read when much was | An item's history is found from the item, on any day | New |
| D13 | **A result outranks the story of how it came about.** Where a record says that something is finished, nothing shown beside it says that it's still going on | A file processed nine days before showed "In progress" for ever: the service had let go of half of its events | A test gives an item that is complete each possible part of its events, and no stage is unfinished | Held, for an ingest and its stages: `stages::whichever_events_are_left_of_an_ingest_that_is_over_no_stage_waits_or_goes_on` in `mikoshi-domain`; and a read from before a retry doesn't end it again: `content::a_read_that_was_on_its_way_as_a_retry_was_heard_does_not_end_the_ingest_again` in `mikoshi-state` |
| D14 | **When something is no longer known, say so.** Don't show the part that is left as if it were all | The same file | The same test looks for the words | Held, for how many batches there were: `stages::whatever_is_left_the_batches_are_never_told_as_fewer_than_there_were` in `mikoshi-domain`; for the stages' other details, said once over them: `stages::what_is_no_longer_kept_of_an_ingest_that_is_over_is_said_so` in `mikoshi-screens`; and for where an approval's target lies, while its way is read or can't be: `decisions::where_a_target_lies_is_known_only_while_its_way_is` in `mikoshi-state`. Not for a call that names no target (issue 325) |
