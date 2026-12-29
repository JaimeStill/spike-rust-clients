# M4: the state of the layout `mail` (branch `m4-mail-state`)

Contexts, a list, and what is open from it, side by side: the third layout in the drawing "Three layouts" ([reports](../reports.md)). This is its state alone. No screen draws it yet, and no
layout says `Areas::List`, so nothing changes in the client.

## What it does

While nothing from a list is open, the list is the view, as in every layout. Once something is, that is the view, and the list stands beside it (`State::list`). It is the list of a context's items, of
its chats, of a search's matches, or of all chats. `list_beside.rs` owns it, and whoever acts on a list asks `State::listing`, wherever it stands.

| Rule | Decided by, in `listing.rs` |
|---|---|
| A click on a row opens it beside the list and leaves the focus there; Enter goes into it. Other layouts have links, as before | `each_row_of_every_list_opens_beside_it_and_the_list_stays_as_it_is` |
| What is left before it was read is dropped, and a file being saved to disk goes on | `what_is_left_before_it_was_read_is_dropped` |
| The list and what is open from it are one step: Back leaves the list. A link in a file is a step of its own | `the_list_with_what_is_open_from_it_is_one_step` |
| A row that is open isn't read again | `a_row_that_is_open_is_gone_into_and_not_read_again`, `a_match_beside_its_search_is_known_by_it` |
| As the window narrows and widens, the list is the step behind and is taken back; no step is doubled or lost, those in Forward included | `as_the_window_narrows_and_widens_the_list_is_a_step_behind_and_is_taken_back`, `a_way_that_was_gone_in_one_layout_leads_back_in_the_other` |
| What is opened by a link from elsewhere has its context's list beside it, as that was left | `what_is_opened_from_elsewhere_has_the_list_of_its_context` |
| Drafts and what is typed in the search stay as a person goes down the list, and the offer to take a rename back does too | `going_down_a_list_loses_nothing_that_was_written` |
| An event reads the one that it is about, and what is owed to the list stays owed to it | `a_list_and_what_is_open_from_it_are_each_read_by_themselves` |
| The list stays as what is open from it is deleted, and goes with its context | `the_list_stays_as_what_is_open_from_it_is_deleted` |
| A request that comes in the chat that is open takes no focus, and no control in the list decides, sends or stops | `a_request_that_comes_while_a_person_goes_down_the_list_takes_no_focus` |
| Details stay beside each file in turn; the focus goes to the heading there is when what lay over one goes | `the_details_of_what_is_open_go_with_it` |

`every_state_keeps_what_is_written_in_every_layout` (in `beside.rs`) goes through the new layout too, and the walk in `focus.rs` checks after each step that a list never stands in both places and is never
missing.

## Decided here

- **The row's own words aren't told twice.** The list of all chats says of a chat that a call waits in it. Opening it from there doesn't tell that again. A context's list doesn't say it, so there it is told.
- **What stands over a context stands over the list:** its name, its actions, the tabs, and the offer to undo. A new chat's heading, field and Send stand at the right.
- **Two commands, `Look` and `GoInto`.** The state knows nothing of the rest of 250 ms before a row opens: the interface times it and then sends `Look`.

## Evidence

`mikoshi-state`: 643 of 643 tests pass, 17 are skipped (they need a service), in 54 s in the light lane; Clippy is clean with `--all-targets`. After that run one test grew, and its file ran again: 17 of 17.
Faults were planted in twelve builds, up to six in one. Each of the 17 tests in `listing.rs` failed in at least one, and so did the walk and the test in `beside.rs`. Where a build had several, which fault a test
failed by was read from the line it stopped at. Of the test about a request, only the part about Escape was seen to fail: no code asks for the focus there that a fault could be put in.

## Left

The review of 493ea1f1 accepted the state and left these. What is done of them moves up into the page.

**For the screens, as musts:**
- `Kind::act` in `native-interface` answers Enter by a row's click before it looks at what the row does by Enter. It has to ask `acts` first, in the slice that draws the list, or Enter only looks.
- The part at the right changes under a pointer at rest as a person goes down the list. An Approve that comes there begins its half second then. That has its own test in `decisions/`, beside the one for a held key.
- The screens ask `went_with_list` which controls stand over the list, and don't list them again.

**In the state:**
1. A person in the list who narrows the window loses what was open. Widening has to bring it back.
2. From `mail` to `split`, coming back to a chat's step drops its list (`come_back`).
3. `find_nowhere` reads the list again beside `touch`, which owns that.
4. `is_said_to_wait` can stay set where a chat was passed before it was read, and then a later call isn't spoken.
5. A person's own deletion of another row reads the open item again too, and so do two others.
6. The notice of a failure stays until the person goes into the chat. "Passed" and "gone into" have one place that tells them apart.
7. "New chat" from the list of all chats leaves that list where it is.

**Elsewhere:**
- **No other crate was compiled.** `Focus::List` and `Part::List` are new, so the matches in `mikoshi-screens` and `mikoshi-preview` don't compile until the screens name them. The branch goes in with those.
- While Details lie over the file, the list can't be used (`Covered`). `split` needs the same for its chat; its slice C changes the layer, and this follows it.
- A chat that is slow to read may say so while a person goes down the list.
