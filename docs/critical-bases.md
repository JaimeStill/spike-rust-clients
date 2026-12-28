# What must never fail

The app's critical bases, in the order of what a failure costs a person. Each names where it is held and what isn't held yet. A pull request that touches
one is tested for it before the merge, never only at night (C10k in [the standards](../STANDARDS.md)). From the audit of 2026-12-28; **not examined** says that the
audit didn't look, and is a gap until someone has.

| | Base | Held by | Not held yet |
|---|---|---|---|
| 1 | Nothing is approved or denied that the person didn't decide | `mikoshi-state`: `decisions.rs`, `deciding.rs`; `native-components`: `standing.rs`; `mikoshi-screens`: `decisions/` | The half second as a property of `Standing` alone. The walk's own measure of it has no test (issue 327) |
| 2 | What a person writes or changes is neither lost nor sent twice | `mikoshi-state`: `kept.rs`, `chat.rs`, `saved.rs` | The orders in which an answer and the next act can meet, gone through and not waited for: a create once went twice, in 12 of 300 rounds under load |
| 3 | Nothing is deleted that wasn't asked for and shown | `mikoshi-state`: `removing.rs`, `deleting_chats.rs` | Contexts and items without an open question (issue 358) |
| 4 | A file arrives whole, once, and is the one that was chosen | `native-http`: `upload.rs`, `files.rs`; `mikoshi-state`: `uploads.rs` | 15 changes in `native-http/src/file.rs` that no test notices (issue 76). Against the real service only a text file of 5 KB was tried |
| 5 | Work goes to the service it is meant for, and nothing is written in read-only mode | `native-http`: `read_only.rs`; `mikoshi-app`: `access.rs` | Not examined |
| 6 | Our stand-in answers as the real service does | `mise run live`, by hand | Runs only now and then. All other tests rest on the stand-in |
| 7 | Nobody else's change is overwritten, and what is in doubt is said to be | `mikoshi-state`: `answers.rs`, `failing.rs`, `fresh.rs` | Not examined |
| 8 | A press acts on what the person pressed | `native-components`: `adrift.rs`, `under.rs`, `once.rs` and the contract | A click held back by egui right after a key may wait (issue 80) |
| 9 | A hostile or oversized file or answer can't harm the app | `native-sound` and `native-pdf`: `hostile.rs`; `native-http`: `client.rs` | Not examined |
| 10 | Everything can be reached and is named, by keyboard and for a screen reader | The contract | Nothing known |
