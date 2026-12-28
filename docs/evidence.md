# Evidence for the standards

Each candidate of [STANDARDS](../STANDARDS.md) as it was first worded, and what was found for and against it. The report
quotes from here. A finding is added when it is made; the rule's present wording and status are in STANDARDS alone.

## C1

**First worded:** Each layer is a crate, so the check refuses an upward dependency, test edges included. The platform and each app are separate workspaces, so no platform crate can name an app crate from its workspace's table; the check refuses one named by a path. Versions and lints are declared once, in each workspace.

Each workspace's `deny.toml` names, for each of our crates, which crates may depend on it ([layers](layers.md)), and which may depend on egui, eframe, hyper, tokio and AccessKit; `scripts/check/deps.sh` runs them, again without dev-dependencies, and holds `native-interface` to nothing, `native-surface` to it, accesskit with its consumer and what reads a web address, and the toolkit to the two. Six upward edges planted in step 2's review each failed it ([0008](decisions/0008-foundation-corrections.md), decision 1)

## C2

**First worded:** Each app has one [composition root](https://github.com/standards-lab/architecture/blob/main/principles/composition-root.md), in the [composition terms](https://github.com/standards-lab/architecture/blob/main/principles/composition-terms.md), with no globals and no injection framework.

No evidence was recorded before 2026-12-22.

## C3

**First worded:** An entity can't hold an invalid state: distinct id types, enums for states, outside data parsed once at the edge. A type whose fields constrain each other keeps them private. A word this client doesn't know is kept in an `Unknown` that only parsing can make, and each predicate says what it answers for one. An optional part it can't read is marked unreadable, and its owner still reads. In a list, an entry that breaks a promise costs its own row, named by its id; a single read fails whole.

[`entry.rs`](../mikoshi/mikoshi-domain/src/entry.rs) reads each entry on its own, [`word.rs`](../mikoshi/mikoshi-domain/src/word.rs) holds unknown words, and `Context` in [`contexts.rs`](../mikoshi/mikoshi-domain/src/contexts.rs) is made by one fallible constructor. A review found that one bad entry had failed its page and every page after it. Tests: `a_child_that_breaks_a_promise_costs_its_own_row_and_says_why`, `an_origin_that_cannot_be_read_leaves_its_item_readable`, `what_a_newer_service_adds_does_not_hide_the_rest_of_the_list`, `a_context_is_only_made_whole`

## C4

**First worded:** A domain service is one struct per domain, its queries and commands kept distinct.

No evidence was recorded before 2026-12-22.

## C5

**First worded:** A trait only where two real implementations exist, declared by the crate that consumes it.

No evidence was recorded before 2026-12-22.

## C6

**First worded:** A constructor takes at most four required inputs, then one options struct with `Default`; no builders.

No evidence was recorded before 2026-12-22.

## C7

**First worded:** One error enum per library crate; no catch-all error type in a library; no `unwrap` or `expect` outside tests and their support modules.

[`error.rs`](../native/native-core/src/error.rs) is the only one of `native-core`, which `native-http` uses too. `clippy.toml` allows `unwrap` in test code alone, and sees a support module as that once it is declared `#[cfg(test)] mod support;`

## C8

**First worded:** The async runtime is built in the composition root; every task has an owner and a way to cancel it; the UI thread never blocks. A future that needs the runtime is documented to panic without it, and `deny.toml` bans every other executor.

[`runtime.rs`](../native/native-http/src/runtime.rs): `Task` cancels on drop and says how its work ended, and dropping `Runtime` doesn't wait. `Client` documents the panic, which the compiler doesn't catch

## C9

**First worded:** `unsafe` is denied workspace-wide, and allowed in a platform shell alone, with its `// SAFETY:` reason.

A backend counts as a platform shell: `native-egui`'s [`activation.rs`](../native/native-egui/src/activation.rs) reaches winit's Wayland connection by two calls, each with its reason, under one `#[expect]` on the function; the entrypoint's one clears the activation token in a five-line function

## C10

Written anew on 2026-12-28; the measurements behind it are in [0019](decisions/0019-economical-tests.md). What follows is from before.

**First worded:** Public behavior is tested from `tests/`, in one binary for each crate, `tests/it/main.rs`, with each concern a module of it, so that a change pays for one link per crate; an in-module test only for a private algorithm. A test waits on an event, not a clock; a duration in a test is a bound at least ten times what is expected; each promise about cancelling or dropping has a test. A test double keeps what it received byte for byte. A test of order makes the answers arrive out of order. An exhaustive test names its rules, and fault injection shows each rule failing once, and again when the test is moved to another seam. A test double sends what the service sends, checked against the service's code and not another client's. A guard against a panic or a lost task has a seam where a test can break it. A claim about files, locks, or paths is proven only on the systems where its test ran. A test is one of two kinds: the suite proves a behaviour once, at the smallest size that shows it, and runs in every check; a stress test, of load, scale or endurance, lives in a `stress` module, which nextest's `stress` profile alone runs, by `mise run stress` and CI on a push to main, and before a slice that changes scale merges. A stress test that also proves a behaviour is split: the behaviour stays in the suite at a small size.

[`tests/`](../native/native-http/tests/it/) of `native-http`. Writing the test for cancelled reads found that a silent stream never timed out for a reader that cancels after each poll. Two kinds wait on a clock: one that proves nothing more was sent, which can pass falsely, and one whose subject is a length of time. The domain's [test server](../mikoshi/mikoshi-domain/tests/it/support/mod.rs) had lowercased what it received, which hid the case of a path, and the test of order was answered in order. It now answers last to first: `items_are_read_together_and_given_in_the_order_they_were_asked_for`. How many run at once is proven with no clock, by polling by hand: [`gather.rs`](../native/native-http/tests/it/gather.rs). A sweep of 647,360 key presses had missed the drawer, and 1,500 random drags passed with the highlight hidden. The [drags](../native/native-components/tests/it/copying.rs) split in two: 50 in the suite and 500 under `stress`. One binary per crate (issue 50): the test build of a `native-toolkit` change and its dependents fell from 80 to 140 s in `native/` and 44 to 94 s in `mikoshi/`, with 11 to 15 linkers at once and 4.4 to 5.9 GB more memory in use, to 3 to 8 s and 6 to 7 s, with at most 4 linkers and 0.5 to 1.7 GB

## C11

**First worded:** Everything read from outside the process has a stated limit in bytes and in time, set where it is read, and a test that exceeds each.

`Options` in [`client.rs`](../native/native-http/src/client.rs) holds them, each with its reason. Without them a review read a 400 MiB error page whole. Tests: `an_answer_is_read_up_to_its_limit`, `an_endless_refusal_is_cut_and_still_a_refusal`, `an_event_over_the_limit_fails_after_the_ones_before_it`, `a_slow_answer_times_out_before_its_headers_and_inside_its_body`, `silence_is_counted_across_cancelled_reads`

## C12

**First worded:** The operation is the unit of reuse, not the screen. It takes and returns plain data, sits in the lowest crate that can hold it, and knows nothing of who called it, so a view, a key, a test, a command line, or another app can use it unchanged. What is particular to Mikoshi stays out of the crates meant for every client. Code moves to a shared crate when a second caller needs it, not on a guess. A join of two domains' answers lives with the domains once two callers need it. Code that completes what a shared crate already holds goes there when written.

Asked for by Jaime, 2026-12-19, as a constant aim. `PageRequest` completes `Page`, so it is in [`page.rs`](../native/native-core/src/page.rs) of `native-core`. `Items::names` and `Answer::matches` join search hits to item names, which the [`explore`](../mikoshi/mikoshi-domain/examples/explore.rs) example had done by hand and the search view needs too

## C13

**First worded:** What is kept on disk says which service and which version of its format it belongs to. It is written whole or not at all, a lock has a time limit, and each kind of file says what removes it, and when.

The fifth core slice kept unfinished uploads with no service named, so the next service a person opened would have been sent their file

## C14

**First worded:** Every fact has one owner, and everything else derives it. Every operation has one mechanism that is its source of truth: it owns all the state the operation needs and brokers it to its consumers, which ask it and are told, and keep no copy of their own; when more than one layer is concerned with an operation, that layer's owner is missing (Jaime, 2026-12-21, on keyboard focus held in three layers). Each module states, in its crate's or module's own documentation, what data it owns, what it derives and from which modules, and what it keeps of that. What is derived is read-only to all but its maker. It is kept only where a measurement shows that working it out again costs too much, and then it names what makes it out of date. Data passes between layers by reference or shared pointer, and a copy has a reason.

Jaime, 2026-12-20. Faults that broke it: three places that each decided which controls a dialog makes inert, a focus ring read from a flag and not from what is painted, and a control's refusal overwritten by the modal's. Known costs to measure against: opening a dialog tells an accessibility tool of a conversation that didn't change, up to 54 ms

## C15

**First worded:** Each module (a crate, a module, a process) keeps its procedures and types inside. Its interface is made of the architecture's [Queries, Commands, Events, and Reactors](https://github.com/standards-lab/architecture/blob/main/architecture.md#the-elements), as plain data that names no transport, and each Command says whether it is idempotent. What a part hands the frame loop each frame is its outbox, `fn events(&mut self) -> Vec<Event>`, in every crate. A crate's documentation lists its four.

Jaime, 2026-12-20, extending the operation kinds from a domain to every module ([0006](decisions/0006-app-shape.md)); the outbox by [0008](decisions/0008-foundation-corrections.md), decision 3. Found first: `Themes::theme` answered a notice once inside the theme, an Event inside a Query, so a second call gave another answer

## C16

**First worded:** Before an operation is designed, or when one keeps failing, the idiomatic strategy for it is found first: the open standard or the established way (resumable uploads, idempotency keys for writes, conditional requests, the host's lifecycle), and the design is built out from it; an innovation or optimization says what it adds to that idiom and why the idiom alone wasn't enough.

Jaime, 2026-12-21. Found after the fact: the runner sent a create that isn't idempotent twice; HTTP's idempotency keys are the idiom for that. Uploads follow the IETF's resumable upload draft (`native-http`'s `upload.rs`)

## C17

**First worded:** Code and scripts that start heavy work bound its memory as well as its time.

2026-12-22: a mutant of `native-http`'s `transport.rs` made an upload send empty pieces for ever. The run had a time limit
and no memory limit, and took all 30 GB. Run again within 8 GB, it ended alone after 13 s. The first mend bounded one
process group and not the whole run, which a review found.

## C18

**First worded:** A data structure owns its core operations, and its operations against each technology sit in a standard, predictable place.

Jaime, 2026-12-22, confirmed on issue 123, from how the Go standard's files are cut by role. First used on `Request` (m3-request):
it was put together by hand in seven places of `native-http`, by three files that each wrote their own headers. As one type
with an operation for each request it grew no option for a caller, and each operation that writes a resource takes its key. Split into four on
2026-12-23, since a reviewer couldn't mark the whole: C18c counts files where the first wording spoke of fields shared by nature.

## C19

**First worded:** A message from another program is believed only from the sender that was asked, and for the request that was made.

2026-12-23: the file dialog's answer was checked by the path of its request and not by who sent it, so any program on the
session's bus could have given the client files that the person never picked. Its author's 21 planted faults didn't show
it, since the tests' stand-in sent no sender at all; a review found it. The tests forge the answer and the portal's end now.

## C20

**First worded:** What reads another program's format has a test on what each program it is meant to take from writes, named by that program, and not on its specification alone.

2026-12-23: a list whose last line isn't ended was refused as cut short, as RFC 2483 has it. Chromium's source ends
none, so a download dragged from Chrome was refused. The mend's
tests hold Chromium's two forms, and a real Chrome's download arrives (`look:files -- chrome`). It isn't C10e, which is about
our stand-in for one service and that service's code.

## N1

**First worded:** Only the backends name the UI framework: components and apps reach it through the toolkit contract ([layers](layers.md), rows 6 and 7).

`deny.toml`'s `bans` let only `native-egui` depend on `eframe`. `native-components`' tests still drive egui's window, until step 5 of [0008](decisions/0008-foundation-corrections.md)

## N2

**First worded:** View state is plain data in a crate with no UI framework, and is tested there. What a frame asks of it costs by what is visible. A read asked again after a change is never answered by one sent before it, and a read that a send cancels is asked again whatever comes of the send.

[`mikoshi-state`](../mikoshi/mikoshi-state/src/state/). 40 visible rows of 5,000 cost 9.6 ms a frame before this rule, and 0.02 after

## N3

**First worded:** Every screen and state opens directly, in development builds, for captures and tests.

No evidence was recorded before 2026-12-22.

## N4

**First worded:** Every control is reachable by keyboard and named in the accessibility tree, where the framework has one.

No evidence was recorded before 2026-12-22.

## N5

**First worded:** One layout adapts from 390px to desktop widths.

No evidence was recorded before 2026-12-22.

## N6

**First worded:** Each layer of the client SDK is one crate, and each concern has one vocabulary, owned by the lowest layer that needs it and let through the layers above by design: `native-controls`' keys, controls, and WAI-ARIA's roles, states, and properties for what an accessibility tool reads, counted from 1. A library from outside is named in one module of the crate that adapts to it, and no type of it appears in a public interface above that crate, except where a backend hands its framework what the framework's own interface asks for. Each layer has tests in its own types, with random or exhaustive inputs, that a replacement must pass.

[`bakeoff/own`](https://github.com/JaimeStill/spike-rust-clients/tree/bakeoff-samples/bakeoff/own): two swaps each stayed in one source file; the tree let its crate through; tests passed on a swap that drew italics wrong. It had asked each layer to hide the one beneath, which **failed for egui**, window, drawing, text, focus, and accessibility in one ([0002](decisions/0002-foundation.md)), and for AccessKit, whose types the toolkit let through, so that the components and the screens spelled roles in AccessKit's names and five functions named `tell` built the tree ([issue 37](https://github.com/JaimeStill/spike-rust-clients/issues/37)). Reversed by [0008](decisions/0008-foundation-corrections.md), decision 5: the toolkit's [`adapter`](../native/native-toolkit/src/adapter.rs) is its one module that names AccessKit, and `Backend::update` takes its `Update`; a field's node is begun by the same module from what its control says, and a backend adds the letters in it, in AccessKit's names. `native-http` names its HTTP library in one file and its runtime in another; `native-core`, which has neither, tests its event parser at every pair of splits

## N7

**First worded:** Everything a person can do is a command: plain data, in a crate with no UI framework. Clicks, keys, touch, menus, screen readers, and tests all send the same one, and one place runs it. One router, knowing where focus is, decides which command a key means. Two facts say whether a control can be used now: what it offers, or why not, and whether an open dialog or drawer makes it inert. Each is answered by one function, drawing reads both, and the one that runs a command refuses one on an inert control whoever asks. Widgets never act on keys themselves, except for editing text. Each command says whether it is idempotent, and the runner retries only those. A write that sets a value says what it expects to find, and is not sent again, or undone, over someone else's change. A server's push is a Reactor: it acts only by sending commands (C15). Where a write can't be repeated and the service gives it no id, the code says how its arrival is recognised, and what stays in doubt. A command that needs a person's confirmation fails with a typed error carrying what to confirm, and is sent again with it.

Proposed by Jaime, 2026-12-19. The web client does part of it: its buttons name a target and a command in HTML. Each command said at first whether it was idempotent, and the runner sent those again that were. It sends none again since 2026-12-23: a rename or a move that sets the same value twice still undoes what another client did in between ([`Service::change`](../mikoshi/mikoshi-state/src/service.rs)). [`Operation::was_done`](../mikoshi/mikoshi-domain/src/operation.rs) reads the refusal of a delete that a person sent again, and `Contexts::delete` fails with `Error::Unconfirmed`, which carries the count to send back. [`mikoshi-state`](../mikoshi/mikoshi-state/src/) holds the commands, the router, and the runner. Its review found which controls a modal makes inert decided in one of three places, so a click could pass a dialog that a key could not. Once one answer held both facts, an inert control no longer said why it had been refused, and the client kept a copy to show it, so [`State::control`](../mikoshi/mikoshi-state/src/focus/mod.rs) and `State::covers` now answer apart

## N8

**First worded:** A program behaves as its host expects, by default, from the platform's lower layers: open standards first (POSIX signals, XDG and freedesktop, HTTP), and the host's published contract where none exists, for each concern [hosts](hosts.md) lists.

Jaime, 2026-12-20, after the Go services' open web protocols. First held: SIGTERM, SIGINT, and SIGHUP shut `mikoshi-app` down through its coordinator, with the settings written (look target `app-signal`). First missed: on Wayland a second launch can't raise the window without an xdg-activation token. Then held: the launch passes on its `XDG_ACTIVATION_TOKEN` and the running instance activates its surface with it (`native-egui`'s `activation.rs`, since winit 0.30 can't); from the event loop, not a frame, which a window on another workspace never gets. On sway set to focus on activation the window takes the focus, in view and from another workspace, and without a token it is only marked urgent: look target `app-raise` ([`.agent/scripts/look-raise.sh`](../.agent/scripts/look-raise.sh)) fails on the first miss, and failed on the frame-bound raise; test `a_launch_that_hands_over_passes_its_activation_token_to_the_running_copy`

## C21

**First worded:** The core decides, and its driver does the work. What holds a domain's rules is given facts, and gives back what is to be done.

Jaime, 2026-12-24, on the frame's first drawing at checkpoint A, which named no key, no kind of control and no place: "This is the
heart of the reason we layer our architecture the way we do and should be a central principle for our architecture." The
established form is [sans-I/O](https://sans-io.readthedocs.io/how-to-sans-io.html), as in
[quinn-proto](https://docs.rs/quinn-proto), which holds QUIC's rules, with no networking code and no reading of the
system's time. What is added to it here: it goes for any domain, not a network protocol alone, and it binds both sides, so
that the driver doesn't name the inside of what it drives. The first test is `Toolkit::frame` over
`interaction`, in `native-toolkit`, which are `native-frame` and `native-interaction` now.

## C22

**First worded:** Steps that must come in an order are in the types, so that the wrong order can't be written.

Jaime, 2026-12-24: "This should also be standardized for elements that rely on a specific construction sequence." The
established form is [typestate](https://docs.rust-embedded.org/book/static-guarantees/typestate-programming.html). Found
first by the review of the toolkit's closed types the same day: their fields were private, and the frame still called
them in eleven orders that only it knew ([journal](../context/journal/2026-12-24-m3-closed.md)). "Safety that rests on the order of calls" had
been on CLAUDE.md's list of faults that reviews keep finding, so it is a second of a kind. Its limits: where the state is
known only as the program runs, it is an enum (C3a); steps that may come in any order get no types for it.
