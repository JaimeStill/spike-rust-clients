# Improvements for Mikoshi

What building this client taught us about the web client and the services behind it, kept for whoever works on them.
Jaime asked for it on 2026-12-22. `capstone-mikoshi` is read-only here, so each entry is a proposal. All were found against
`ce3a365`; check the current code before acting on one.

**Adding one:** the lead adds an entry when a slice, a review or a check by use finds it, with where it is and how it is
known: *read* in the code, *seen* in use, or both. An entry isn't removed: when Mikoshi changes, say in it what changed
and at which commit. What this client does differently on purpose is in
[issue 110](https://github.com/JaimeStill/spike-rust-clients/issues/110), not here.

**Already written up, and not repeated here:**

- [The web client's interface, assessed](../docs/interface.md): screen by screen, what works and what doesn't, with
  proposals for the web-elemental standard at its end.
- [Writes that are safe to send again](../docs/proposals/safe-writes.md): the keys and versions that would let any
  client repeat a write without harm.

## The services

| # | What | Why it matters | Proposed | Known by |
|---|---|---|---|---|
| S1 | A message carries no id from its sender | A client whose send got no answer can't ask whether it arrived. It can only look for the same words, and a wrong guess loses a message or sends it twice. Reviews of our client's chat kept finding faults that come from this | Point 2 of the safe-writes proposal: take an id from the client and treat a repeat as the same message. Beyond it, give the id back in the queue, in `message_started`, and in the turn | Read, `docs/chat.md`; tests of ours |
| S2 | Creating a session takes no key | If the answer is lost, sending again leaves an empty session behind | Point 1 of the safe-writes proposal | Read |
| S3 | A queued message doesn't say which agent it is for | With sub-agents, a client can't tell whose message is waiting, nor show it on the right side | Give `to` in the queue's entries | Read, `domain/chat/entities.go` `QueuedMessage` |
| S4 | An answer sometimes cites in full-width brackets, `【h8】` | Neither the service nor the web client reads it as a citation, so the answer has no links and no citations are recorded | Accept both forms where marks are read (`citeMarks`, `domain/chat/answer.go:198`), or normalize the text as it is stored; and say the form in the system prompt | Seen, one real answer of 2026-12-22; read |
| S5 | A list has no version | A client can't be told "nothing changed", so one event brings a whole page again for one changed row | A digest or `ETag` for lists, as files have. Measure first | Read |
| S6 | A search result has no strength | A nonsense query gives 20 confident matches ([assessment](../docs/interface.md)) | Send a score, if the ranking has one that means something | Seen |
| S7 | An unsaved session is deleted after 30 days idle (`age`, 720 h) | It is documented, but nothing tells the person, and whatever they had typed there can't be reached | Give the date in the session's record, so that a client can say it | Read, `docs/chat.md` |

## The web client

| # | What | Why it matters | Proposed | Known by |
|---|---|---|---|---|
| W1 | A refused or cut message can be lost | What a person wrote is gone | Give the text back whenever the service didn't take it. Today it comes back only for a message sent while an answer runs, and only if the composer is empty (`web/src/answers.ts:79`, `web/src/views/chat.ts`, `send`) | Seen; read |
| W2 | A sub-agent's waiting calls get their prefix twice | The service sends the ids prefixed already (`domain/chat/bound.go:404`), and the client adds the prefix again (`web/src/sdk/answer.ts:494`), so a decision may name a call that doesn't exist | Use the id as it comes. Our client had copied the fault | Read; not tried |
| W3 | `[ h3 ]`, with spaces inside, is a citation to the service and plain text to the client | A recorded citation has no link | One pattern for both: `MARKS` (`web/src/domains/chat.ts:359`) allows no space there and `citeMarks` does | Read |
| W4 | "More sessions" loses the keyboard's focus | The button is disabled while the page is read, so the next Tab starts from the top | Keep it focusable and say that it is reading (`web/src/views/chat.ts:395`) | Seen; read |
| W5 | Focus is lost after a first message, a search, and creating or deleting a context | The same, in more places | Move the focus to the new view's heading ([assessment](../docs/interface.md)) | Seen |
| W6 | Placeholder text for developers is on the Citations dialog and every item | A person reads "The lineage task fills it" | Leave it out until the feature is there | Seen |
