# spike-rust-clients standards

The judgement calls a reviewer applies, beyond what `mise run check` enforces. Principles are cited
from the [architecture](https://github.com/standards-lab/architecture) repository.

A candidate becomes a rule of the draft standard only with linked code here that shows it held
repeatedly. One that fails stays listed, with the reason.

## Proven elsewhere

`docproc`'s Rust tools already follow these.

- Edition 2024. The toolchain is pinned in `mise.toml`, and every version is current. An exact
  pin states its reason beside it.
- Clippy's warnings fail the check. `allow_attributes_without_reason` and
  `undocumented_unsafe_blocks` are denied.
- Release builds keep `overflow-checks`.
- Every crate and module opens with `//!` documentation, and every public item is documented. A
  comment is one of the five kinds `architecture/principles/comments.md` names; any other goes.
- One typed fault per boundary, turned into an outcome a person sees in exactly one place.
- A dependency joins only when it is maintained and freely licensed. A workaround for its gap is
  owned and tested here.

## Candidates

| # | Candidate | Status | Evidence |
|---|-----------|--------|----------|
| C1 | Each layer is a crate, so Cargo refuses an upward import. Versions and lints are declared once, in the workspace | Testing | |
| C2 | One composition root builds everything and passes plain values down: no globals, no injection framework | Testing | |
| C3 | An entity can't hold an invalid state: distinct id types, enums for states, outside data parsed once at the edge. A type whose fields constrain each other keeps them private. A word this client doesn't know is kept in an `Unknown` that only parsing can make, and each predicate says what it answers for one. An optional part it can't read is marked unreadable, and its owner still reads. In a list, an entry that breaks a promise costs its own row, named by its id; a single read fails whole | Testing | [`entry.rs`](crates/mikoshi-domain/src/entry.rs) reads each entry on its own, [`word.rs`](crates/mikoshi-domain/src/word.rs) holds unknown words, and `Context` in [`contexts.rs`](crates/mikoshi-domain/src/contexts.rs) is made by one fallible constructor. A review found that one bad entry had failed its page and every page after it. Tests: `a_child_that_breaks_a_promise_costs_its_own_row_and_says_why`, `an_origin_that_cannot_be_read_leaves_its_item_readable`, `what_a_newer_service_adds_does_not_hide_the_rest_of_the_list`, `a_context_is_only_made_whole` |
| C4 | A domain service is one struct per domain, its queries and commands kept distinct | Testing | |
| C5 | A trait only where two real implementations exist, declared by the crate that consumes it | Testing | |
| C6 | A constructor takes at most four required inputs, then one options struct with `Default`; no builders | Testing | |
| C7 | One error enum per library crate; no catch-all error type in a library; no `unwrap` or `expect` outside tests and their support modules | Testing | [`error.rs`](crates/native-sdk/src/error.rs) is `native-sdk`'s only one. `clippy.toml` allows `unwrap` in test code alone, and sees a support module as that once it is declared `#[cfg(test)] mod support;` |
| C8 | The composition root owns the async runtime; every task has an owner and a way to cancel it; the UI thread never blocks. A future that needs the runtime is documented to panic without it, and `deny.toml` bans every other executor | Testing | [`runtime.rs`](crates/native-sdk/src/runtime.rs): `Task` cancels on drop and says how its work ended, and dropping `Runtime` doesn't wait. `Client` documents the panic, which the compiler doesn't catch |
| C9 | `unsafe` is denied workspace-wide, and allowed in a platform shell alone, with its `// SAFETY:` reason | Testing | |
| C10 | Public behavior is tested from `tests/`; an in-module test only for a private algorithm. A test waits on an event, not a clock; a duration in a test is a bound at least ten times what is expected; each promise about cancelling or dropping has a test. A test double keeps what it received byte for byte. A test of order makes the answers arrive out of order. An exhaustive test names its rules, and each rule is seen to fail once, and again when the test is moved to another seam. A test double sends what the service sends, checked against the service's code and not another client's. A guard against a panic or a lost task has a seam where a test can break it. A claim about files, locks, or paths is proven only on the systems where its test ran | Testing | [`tests/`](crates/native-sdk/tests/) of `native-sdk`. Writing the test for cancelled reads found that a silent stream never timed out for a reader that cancels after each poll. Two kinds wait on a clock: one that proves nothing more was sent, which can pass falsely, and one whose subject is a length of time. The domain's [test server](crates/mikoshi-domain/tests/support/mod.rs) had lowercased what it received, which hid the case of a path, and the test of order was answered in order. It now answers last to first: `items_are_read_together_and_given_in_the_order_they_were_asked_for`. How many run at once is proven with no clock, by polling by hand: [`gather.rs`](crates/native-sdk/tests/gather.rs). A sweep of 647,360 key presses had missed the drawer, and 1,500 random drags passed with the highlight hidden |
| C11 | Everything read from outside the process has a stated limit in bytes and in time, set where it is read, and a test that exceeds each | Testing | `Options` in [`client.rs`](crates/native-sdk/src/client.rs) holds them, each with its reason. Without them a review read a 400 MiB error page whole. Tests: `an_answer_is_read_up_to_its_limit`, `an_endless_refusal_is_cut_and_still_a_refusal`, `an_event_over_the_limit_fails_after_the_ones_before_it`, `a_slow_answer_times_out_before_its_headers_and_inside_its_body`, `silence_is_counted_across_cancelled_reads` |
| C12 | The operation is the unit of reuse, not the screen. It takes and returns plain data, sits in the lowest crate that can hold it, and knows nothing of who called it, so a view, a key, a test, a command line, or another app can use it unchanged. What is particular to Mikoshi stays out of the crates meant for every client. Code moves to a shared crate when a second caller needs it, not on a guess. A join of two domains' answers lives with the domains once two callers need it. Code that completes what a shared crate already holds goes there when written | Testing | Asked for by Jaime, 2026-12-19, as a constant aim. `PageRequest` completes `Page`, so it is in [`page.rs`](crates/native-sdk/src/page.rs) of `native-sdk`. `Items::names` and `Answer::matches` join search hits to item names, which the [`explore`](crates/mikoshi-domain/examples/explore.rs) example had done by hand and the search view needs too |
| C13 | What is kept on disk says which service and which version of its format it belongs to. It is written whole or not at all, a lock has a time limit, and each kind of file says what removes it, and when | Testing | The fifth core slice kept unfinished uploads with no service named, so the next service a person opened would have been sent their file |

## Native clients

These are candidates too, settled by the framework decision and the slices after it.

| # | Candidate | Status | Evidence |
|---|-----------|--------|----------|
| N1 | Only the component and app crates name the UI framework | Testing | |
| N2 | View state is plain data in a crate with no UI framework, and is tested there. What a frame asks of it costs by what is visible. A read asked again after a change is never answered by one sent before it, and a read that a send cancels is asked again whatever comes of the send | Testing | [`mikoshi-state`](crates/mikoshi-state/src/state/). 40 visible rows of 5,000 cost 9.6 ms a frame before this rule, and 0.02 after |
| N3 | Every screen and state opens directly, in development builds, for captures and tests | Testing | |
| N4 | Every control is reachable by keyboard and named in the accessibility tree, where the framework has one | Testing | |
| N5 | One layout adapts from 390px to desktop widths | Testing | |
| N6 | Each layer of the client SDK is one crate. No type of the crate beneath it appears in its public interface, re-exports included, except those it lists, each with what a replacement would change. The widget model is let through to components by design. Each layer has tests in its own types, with random or exhaustive inputs, that a replacement must pass | Testing | `bakeoff/own`: two swaps each stayed in one source file; the tree let its crate through; tests passed on a swap that drew italics wrong. **Fails for egui**, which is window, drawing, text, focus, and accessibility in one ([0002](context/decisions/0002-foundation.md)), so it governs our own modules. `native-sdk` names its HTTP library in one file and its runtime in another, and tests its event parser at every pair of splits |
| N7 | Everything a person can do is a command: plain data, in a crate with no UI framework. Clicks, keys, touch, menus, screen readers, and tests all send the same one, and one place runs it. One router, knowing where focus is, decides which command a key means. One function answers whether a control can be used now, what covers it included, and drawing, clicks, keys, and palettes all read it. Widgets never act on keys themselves, except for editing text. Each command says whether sending it twice is safe, and the runner repeats only those. A write that sets a value says what it expects to find, and is not sent again, or undone, over someone else's change. An event from the server is an answer and never a command. Where a write can't be repeated and the service gives it no id, the code says how its arrival is recognised, and what stays in doubt. A command that needs a person's confirmation fails with a typed error carrying what to confirm, and is sent again with it | Testing | Proposed by Jaime, 2026-12-19. The web client does part of it: its buttons name a target and a command in HTML. [`Operation::is_repeatable`](crates/mikoshi-domain/src/operation.rs) answers for each of the domain's writes, `Operation::was_done` reads the refusal of a delete sent again, and `Contexts::delete` fails with `Error::Unconfirmed`, which carries the count to send back. [`mikoshi-state`](crates/mikoshi-state/src/) holds the commands, the router, and the runner. Its review found what covers a control decided in one of three places, so a click could pass a dialog that a key could not |
