# Improvements for Mikoshi

What building this client taught us about the web client and the services behind it, kept for whoever works on them.
Jaime asked for it on 2026-12-22. `capstone-mikoshi` is read-only here, so each entry is a proposal. All were found
against `ce3a365`; check the current code before acting on one.

**Adding one:** the lead adds an entry when a slice, a review or a check by use finds it, with where it is and how it is
known: *read* in the code, *seen* in use, or both. An entry isn't removed: when Mikoshi changes, say in it what changed
and at which commit. What this client does differently on purpose is in
[issue 110](https://github.com/JaimeStill/spike-rust-clients/issues/110), not here.

**Written up in full elsewhere,** and given here by a line at most, where it has a cost for a person or a client:

- [The web client's interface, assessed](../docs/interface.md): screen by screen, what works and what doesn't, with
  proposals for the web-elemental standard at its end.
- [Writes that are safe to send again](../docs/proposals/safe-writes.md): the keys and versions that would let any
  client repeat a write without harm.

## The services

| # | What | Why it matters | Proposed | Known by |
|---|---|---|---|---|
| S1 | A message carries no id from its sender | A client whose send got no answer can't ask whether it arrived. It can only look for the same words, and a wrong guess loses a message or sends it twice. Reviews of our client's chat kept finding faults that come from this | Point 2 of the safe-writes proposal: take an id from the client and treat a repeat as the same message. Beyond it, give the id back in the queue, in `message_started`, and in the turn | Read, `docs/chat.md`; tests of ours |
| S2 | Creating a session takes no key | If the answer is lost, sending again leaves an empty session behind | Point 1 of the safe-writes proposal | Read |
| S3 | A queued message doesn't say which agent it is for | With sub-agents, a client can't tell whose message is waiting. The web client knows it only for what was sent from the same page, so a reload loses it | Give `to` in the queue's entries. The service stores it already (`chat_queued_message.child_session_id`), so it is a column in two reads, `waiting_messages.sql` and `queued_message.sql`, and a field of `QueuedMessage` (`domain/chat/entities.go:146`) | Read |
| S4 | An answer sometimes cites in full-width brackets, `【h8】`, though the system prompt asks for `[h3]` (`internal/config/agent.go:28`) | Neither the service (`citeMarks`, `domain/chat/answer.go:198`) nor the web client (`MARKS`, `web/src/domains/chat.ts:359`) reads it, so no citation is recorded and nothing is a link | Normalize the brackets in the service, both as the text is stored and as it is streamed. Stored alone, the citation is recorded and the answer on the page still has no link until it is read again | Seen, one real answer in our client, 2026-12-22; read |
| S5 | A list has no version | A client can't be told "nothing changed", so one event brings a whole page again for one changed row | A digest or `ETag` for lists, as an item's content has. Measure first | Read |
| S6 | A search hit's score says its place, not its strength | `score` is a fusion of ranks (`domain/search/fusion.go`), so the best hit of a nonsense query scores as high as that of a good one, and 20 matches come back for either ([assessment](../docs/interface.md)) | Give what lies behind the ranks, or a floor below which nothing is returned; the web client, which shows no score today, can then say how strong a match is | Seen; read |
| S7 | A session's record doesn't say when it expires | An unsaved session is deleted once idle for `age`, 720 h unless configured otherwise. Idle counts from `active_at`, which only a message, a turn of the answer and an unsave move, not a read or a saved answer; no client can tell a person that from the record. The web client says "30 days" in the Save button's hint, a copy (`web/src/views/chat.ts:177`) that is wrong wherever `age` is set differently | Give the date in the record, and let clients show that | Read |
| S8 | A search lists a file once for each passage that matches | A long file fills the list: one stood four times among 23 matches | Group the hits by item, with its passages beneath | Jaime's use, 2026-12-23; `docs/search.md`: a hit is one distinct chunk text |
| S9 | A tool rule can be added twice, and on a target that was deleted | Two equal rules have to be removed one by one, and a rule on nothing stays in the list (issue 162) | Refuse both | Tried, `live::a_rule_is_added_and_removed_by_the_dialog_and_the_service_takes_what_it_is_sent` |
| S10 | Saving an answer as an analysis takes no key, and makes another analysis each time | A client whose save got no answer has to look for it: by the digest of the answer's text among all items, and then by the origin of each. Nothing says of a turn that it was saved, so after a restart a client offers to save it again | Point 1 of the safe-writes proposal; and give each turn of a session's record the analyses made of it | Tried, four saves of one turn made four, 2026-12-23; `live::an_answer_whose_save_is_not_heard_of_is_found_and_saved_once` |
| S11 | The name of an answer saved under none, `answer-<seq>.md`, is the service's own rule and in no contract a client reads (`domain/chat/service.go:294`) | A client that shows the name before the save writes the rule again (`Session::usual_name`, beside the 30 days of S7), and is wrong once it changes | Give the name each turn would get in the session's record, or state it in the API's description | Read; the name it gave, seen |

## The web client

| # | What | Why it matters | Proposed | Known by |
|---|---|---|---|---|
| W1 | A message the service refuses can be lost | What a person wrote is gone, and only the reason shows. Text comes back only for a message sent while an answer runs, and only to an empty composer. Sent while nothing runs, it is lost, and so is a new session's first message where the session was made and the message then refused (`web/src/views/chat.ts:434`) | Give the text back whenever the service didn't take it (`web/src/answers.ts:79`, `web/src/sdk/session-streams.ts:85`). The header of `web/src/views/chat.ts` (line 51) says that it already does | Seen in the check of our checkpoint 2; read |
| W2 | A sub-agent's waiting calls get their prefix twice | The service sends the ids prefixed (`domain/chat/bound.go:412`), and the client prefixes them again (`web/src/sdk/answer.ts:494`). It does no harm today: those rows are shown disabled, and decisions are made from ids that are right. It misleads whoever builds on it; our client had copied it | Use the id as it comes, and mend the two fixtures that hold the wrong form: `web/test/unit/answer.test.ts:471` and `web/test/browser/support/api.ts:2123` | Read |
| W3 | `[ h3 ]`, with spaces inside, is a citation to the service and plain text to the client | A recorded citation has no link | One pattern for both: `MARKS` (`web/src/domains/chat.ts:359`) allows no space there and `citeMarks` does | Seen, one real answer of 2026-12-22 read in both clients; read |
| W4 | "More sessions" loses the keyboard's focus | The button is disabled while the page is read, so the next Tab starts from the top | Keep it focusable and say that it is reading (`web/src/views/chat.ts:395`) | Seen; read |
| W5 | Focus is lost after a search, and after creating or deleting a context | The next Tab starts from the top | Move the focus to the new view's heading ([assessment](../docs/interface.md)). After a first message too, as our check of checkpoint 2 found | Seen |
| W6 | Placeholder text for developers is in the Citations dialog and under every item | A person reads that "the lineage task" or "the standing-analyses task" fills the place they are looking at | Leave it out until the feature is there (`web/src/placeholder.ts`, used at `web/src/views/chat.ts:539` and `web/src/views/item.ts:214`) | Seen |
| W7 | An item's content is read whole as its view opens, whatever its size | A video of 108 MB comes into the page's memory before anything plays, and a long text is laid out in one piece | Play and page from the content route by its URL, and show the start of a long text (`web/src/views/item.ts:270`, with `viewOf` of the element library, which knows only text or a blob) | Read |
| W8 | A list of items waits for the path of every context that its marks name | One slow read holds back the whole page, and one that fails leaves no word that a mark is missing (`web/src/views/context.ts:111`) | Show the items at once and add each mark as it comes | Read |
| W9 | Going back to a list opens its first page, at the default size | The page a person was on is kept nowhere (`web/src/views/context.ts:76`) | Keep the page and its size in the address, as the search keeps its words | Read |
| W10 | The tree reads page after page to reveal a context, without a limit, and doesn't scroll to it | A context far down a large parent costs every page above it, and the person may still not see it (`web/src/context-tree.ts:96`) | A limit, then "More"; and bring the row into view | Read |
| W11 | A placeholder is too faint to read well | `--fg-3` on a field is about 3:1 in the light theme, under the 4.5:1 of WCAG 1.4.3 (`elements.css:358` in web-foundation) | `--fg-2` | Read |
| W12 | A name of only spaces is accepted, by the client and the service | The context reads as a gap in the tree, and Delete asks about it as if about its parent | Refuse it as an empty one | Used |
| W13 | Delete keeps the name it opened with when someone else renames or moves the context | A person confirms by a name that is no longer so. The service guards the count of descendants alone | Follow the news in the dialog; let a delete carry the version it was shown | Used |
