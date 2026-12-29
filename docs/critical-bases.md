# What must never fail

The app's critical bases, in the order of what a failure costs a person. Each names where it is held and what isn't held yet, from the audit of
2026-12-28 and its review. **What is named here runs before the merge, on each system where its code differs,** and never only at night (C10l in
[the standards](../STANDARDS.md)). Two longer runs of the same tests are the night's alone: the `stress` modules of `deciding.rs` and of `native-sound`'s
`hostile.rs`, more of what their suites already try.

**All of it rests on one condition: our stand-in answers as the real service does.** `mise run live` shows that, by hand, and so it runs before each build
that a person gets. It is the weakest place of all here, since no other test would see the two part.

| | Base | Held by | Not held yet |
|---|---|---|---|
| 1 | Nothing is approved or denied that the person didn't decide | `mikoshi-state`: `decisions.rs`, `deciding.rs`; `native-components`: `standing.rs`; `mikoshi-screens`: `decisions/` | The half second as a property of `Standing` alone. The walk's own measure of it has no test (issue 327) |
| 2 | What a person writes or changes is neither lost nor sent twice | `mikoshi-state`: `kept.rs`, `chat.rs`, `saved.rs`, `orders.rs`, `app.rs` | `orders.rs` goes through the orders of one create's answer, the reads' and the next act, whether the create is made, refused, or gets no answer; in 56 of its 384 a second create goes out, and in half of those the same again. Where it was made and nobody heard, and the person sends the same again, the service still holds one, since it takes no second of a name. It leaves out the order among the reads, the next act's own answers, other pairs of writes, and an answer that never comes while its connection stays open. `app.rs` still sleeps, for reads that rest |
| 3 | Nothing is deleted that wasn't asked for and shown | `mikoshi-state`: `removing.rs`, `deleting_chats.rs` | Contexts and items without an open question (issue 358) |
| 4 | A file arrives whole, once, and is the one that was chosen | `native-http`: `upload.rs`, `files.rs`; `mikoshi-state`: `uploads.rs` | What becomes of a read error of the disk's own, which no test can make; four changes in `file.rs`'s part for Windows, where `cargo mutants` hasn't run. Against the real service only a text file of 5 KB was tried |
| 5 | Work goes to the service it is meant for, and nothing is written in read-only mode | `mikoshi-app`: `access.rs`; `native-http`: `read_only.rs`; `mikoshi-state`: `telling.rs`, `places.rs` | No test joins the first two: that the app hands the answer of `access_to` to the one client that every request goes through |
| 6 | A secret in an address is refused, and never shown | `native-http`: `client.rs`; `native-core`: `request.rs` | What a log or a crash would hold wasn't read |
| 7 | Nobody else's change is overwritten, and what is in doubt is said to be | `mikoshi-state`: `removing.rs`, `deleting_chats.rs`, `failing.rs`, `fresh.rs`, `orders.rs` | Deletes look first. Whether a rename, a move or a rule looks first, or overwrites, wasn't read |
| 8 | A press acts on what the person pressed | `native-components`: `adrift.rs`, `under.rs`, `once.rs`, `contract.rs` | A click held back by egui right after a key may wait (issue 80) |
| 9 | A hostile or oversized file or answer can't harm the app, nor hide what it says | `native-pdf` and `native-sound`: `hostile.rs`; `native-http`: `client.rs`, `events.rs`; `mikoshi-domain`: `legible.rs` | Pictures and video have no such tests |
| 10 | Everything can be reached and is named, by keyboard and for a screen reader | `native-components`: `contract.rs`, with the keys of each system; the contract on the screens, on Linux | On Windows and the Mac the screens' own names and stops are the night's. So are, on every system and until the walk takes only what a state adds, the acts on the screens' controls for all but twenty-two chosen states: that a key sends once, a click is its key, nothing covered is reached, and a lost release ends. `drawn` and `low` hold for every state that each stop is reached and named |
