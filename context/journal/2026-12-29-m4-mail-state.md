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
| Of a person in the list, what was open is one step ahead instead, before what was ahead already. Widening opens it again, unless they went back from it or elsewhere | `what_was_open_beside_the_list_is_open_again_as_the_window_widens` |
| A chat that was left beside its list has that list behind it in every other layout, `split` included | `a_chat_that_is_come_back_to_has_its_list_behind_it_in_every_other_layout` |
| "New chat" from the list of all chats leaves that list where it is, with the new chat at the right. It becomes the chat that its first message begins, in one step | `a_chat_begun_from_the_list_of_all_leaves_that_where_it_is` |
| The notice of what went wrong in a chat stays until the person goes into it | `what_went_wrong_in_a_chat_is_noticed_until_a_person_goes_into_it` |
| What a row said of a chat holds as long as that is open: a later call is told | `a_call_is_told_though_its_chat_was_passed_before_it_was_read` |
| What is opened by a link from elsewhere has its context's list beside it, as that was left | `what_is_opened_from_elsewhere_has_the_list_of_its_context` |
| Drafts and what is typed in the search stay as a person goes down the list, and the offer to take a rename back does too | `going_down_a_list_loses_nothing_that_was_written` |
| An event reads the one that it is about, and what is owed to the list stays owed to it | `a_list_and_what_is_open_from_it_are_each_read_by_themselves` |
| A change of the person's own reads only what it is about, by the same table as an event | `a_change_of_ones_own_reads_what_it_is_about` |
| Where what was open turns out to be gone, the list is read once more after a read of it that was on its way | `a_list_that_may_have_what_is_gone_is_read_again` |
| The list stays as what is open from it is deleted. A context's own goes with that context, and the list of all chats stays | `the_list_stays_as_what_is_open_from_it_is_deleted` |
| A request that comes in the chat that is open takes no focus, and no control in the list decides, sends or stops | `a_request_that_comes_while_a_person_goes_down_the_list_takes_no_focus` |
| Details stay beside each file in turn; the focus goes to the heading there is when what lay over one goes | `the_details_of_what_is_open_go_with_it` |

`every_state_keeps_what_is_written_in_every_layout` (in `beside.rs`) goes through the new layout too, and the walk in `focus.rs` checks after each step that a list never stands in both places and is never
missing.

## Decided here

- **The row's own words aren't told twice.** The list of all chats says of a chat that a call waits in it. Opening it from there doesn't tell that again. A context's list doesn't say it, so there it is told.
- **What stands over a context stands over the list:** its name, its actions, the tabs, and the offer to undo. A new chat's heading, field and Send stand at the right.
- **Two commands, `Look` and `GoInto`.** The state knows nothing of the rest of 250 ms before a row opens: the interface times it and then sends `Look`.

- **Passed and gone into.** `State::passes` alone tells them apart, by the step that `Look` opened. `see_chat` is the one place that takes away the notices of what a person sees in a chat, after all that
  happens, so whoever leaves a notice no longer asks where the person is. I looked for all that opening marks as seen: a failed answer, a message that came back, a message that the main agent took, and
  words whose chat is gone. Nothing of an item, a search or the signals is marked by opening.
- **`SeeOpened(step)`** tells that the focus came to what is open, by a click or by moving. One that comes late, with another step's number, does nothing.
- **A new chat beside the list of all chats is a place of its own,** `Location::NewChat`, so that a link from that list to a context's chats leads there, and an address that was kept brings back what was
  left. Its context is the one that the list is narrowed to, or else the selected one, as in `places`. The web client has no path for it. Only this layout leads to it (`State::begins_at`).
- **What a screen reader hears of a failure is as before.** A notice says nothing by itself: the words are told beside it, once. One that is set and cleared in the same step is drawn by no frame.

## Evidence

`mikoshi-state`: 643 of 643 tests pass, 17 are skipped (they need a service), in 54 s in the light lane; Clippy is clean with `--all-targets`. After that run one test grew, and its file ran again: 17 of 17.
Faults were planted in twelve builds, up to six in one. Each of the 17 tests in `listing.rs` failed in at least one, and so did the walk and the test in `beside.rs`. Where a build had several, which fault a test
failed by was read from the line it stopped at. Of the test about a request, only the part about Escape was seen to fail: no code asks for the focus there that a fault could be put in.

After the review's points: 652 of 652 pass and 17 are skipped; Clippy is clean. Each of the nine new tests failed in one of
six more builds with planted faults, each by the line that names it. One fault went unseen, a guard against a list that stands
behind twice, and I took the guard out. That was wrong: the review found the way that needs it (forward from the list in a narrow window, then widen), and the test of narrowing goes that way now. It failed without
the guard, which is back. The new chat's place and what is told once failed in two more builds. The suite after that: 652 of 652, in 47 s.

## Left

The review of 493ea1f1 accepted the state. Its points about the state are done and in the page above; these are left.

**For the screens, as musts:**
- `Kind::act` in `native-interface` answers Enter by a row's click before it looks at what the row does by Enter. It has to ask `acts` first, in the slice that draws the list, or Enter only looks.
- The part at the right changes under a pointer at rest as a person goes down the list. An Approve that comes there begins its half second then. That has its own test in `decisions/`, beside the one for a held key.
- The screens ask `went_with_list` which controls stand over the list, and don't list them again.
- They send `SeeOpened` with the state's step as the focus comes to what is open by a click or by moving. Without it a notice stays.

**Elsewhere:**
- **No other crate was compiled.** `Focus::List` and `Part::List` are new, so the matches in `mikoshi-screens` and `mikoshi-preview` don't compile until the screens name them. The branch goes in with those.
- While Details lie over the file, the list can't be used (`Covered`). `split` needs the same for its chat; its slice C changes the layer, and this follows it.
- A chat that is slow to read may say so while a person goes down the list.
- **A restart on a new chat** (`/contexts/<id>/chat/new`) in `standard`, in `places` or in a narrow window shows what to write in without the list, where no other
  way leads there. `Location::to_keep` could write `Sessions` of that context in its place.
