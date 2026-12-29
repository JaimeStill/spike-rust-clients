# spike-rust-clients standards

The code rules of this repository, and the candidates for the draft Rust standard. The check enforces some; a reviewer
judges the rest. What was found for and against each is in [evidence](docs/evidence.md).

## Principles

The code follows the [Elemental Architecture](https://github.com/standards-lab/architecture/blob/main/architecture.md) and these of its principles. Each line says where this repository
applies or narrows the page.

| Principle | Applied by |
|---|---|
| [Resolution matches purpose](https://github.com/standards-lab/architecture/blob/main/principles/resolution.md) | N6 |
| [Dependencies flow downward only](https://github.com/standards-lab/architecture/blob/main/principles/downward-dependencies.md) | C1, and the [layers](docs/layers.md) |
| [A minimal, deliberate dependency footprint](https://github.com/standards-lab/architecture/blob/main/principles/minimal-footprint.md) | The dependency rule below, and `deny.toml` |
| [Independent, artifact-keyed releases](https://github.com/standards-lab/architecture/blob/main/principles/independent-releases.md) | A crate that graduates ([layers](docs/layers.md)); none is released yet |
| [The composition root](https://github.com/standards-lab/architecture/blob/main/principles/composition-root.md) | C2, C8 |
| [Composition terms](https://github.com/standards-lab/architecture/blob/main/principles/composition-terms.md) | C2 |
| [Rolling currency](https://github.com/standards-lab/architecture/blob/main/principles/rolling-currency.md) | The version rule below |
| [Development-time secrets](https://github.com/standards-lab/architecture/blob/main/principles/development-secrets.md) | The stack's gateway keys, by the clone's fnox setup |
| [Validation-first layering](https://github.com/standards-lab/architecture/blob/main/principles/validation-first.md) | C3, C11 |
| [Context architecture](https://github.com/standards-lab/architecture/blob/main/principles/context-architecture.md) | `docs/` holds settled design, `context/` what is in flight |
| [A standalone tool beside the library](https://github.com/standards-lab/architecture/blob/main/principles/tool-beside-library.md) | `native-tokens`' palette check, in its `tools/` |
| [A service's client module](https://github.com/standards-lab/architecture/blob/main/principles/service-client-module.md) | From the caller's side: the service's module is Go, so `mikoshi-domain` holds its Rust reading, and C10 checks the test double against the service's code |
| [Five kinds of comment](https://github.com/standards-lab/architecture/blob/main/principles/comments.md) | The documentation rule below |
| [What people read stays apart from what agents use](https://github.com/standards-lab/architecture/blob/main/principles/agent-separation.md) | `.agent/`, `.state/`, and `MISE_ENV=agent` ([CLAUDE.md](CLAUDE.md)) |

These don't apply here:

- [Service tiers](https://github.com/standards-lab/architecture/blob/main/principles/service-tiers.md): no crate here presents an infrastructure technology as a service.
- [Repository topology](https://github.com/standards-lab/architecture/blob/main/principles/repository-topology.md): this is an experiment, not a member of a standard. M7 places the
  standard's repositories.
- [Data becomes immutable once an association uses it](https://github.com/standards-lab/architecture/blob/main/principles/association-immutability.md): the client stores nothing
  that another record associates with; the service enforces it.
- [Reading a model card](https://github.com/standards-lab/architecture/blob/main/principles/model-cards.md) and [tool-call reliability](https://github.com/standards-lab/architecture/blob/main/principles/tool-call-reliability.md): the client
  serves no model and makes no tool call.

## Proven elsewhere

`docproc`'s Rust tools already follow these.

- Edition 2024. The toolchain is pinned in `mise.toml`, and every version is current. An exact pin states its reason
  beside it.
- Clippy's warnings fail the check. `allow_attributes_without_reason` and `undocumented_unsafe_blocks` are denied.
- Release builds keep `overflow-checks`.
- Every crate and module opens with `//!` documentation, and every public item is documented. Every comment is one of
  the five kinds.
- One typed fault per boundary, turned into an outcome a person sees in exactly one place.
- A dependency joins only when it is maintained and freely licensed. A workaround for its gap is owned and tested here.

## The rules

A rule is one sentence that a reviewer can mark kept or broken. Its status:

- **Proven:** the check refuses what breaks it; or it has held in two crates over two slices, a named test or a planted
  fault shows it failing, and a review that looked for a way around it found none open.
- **Testing:** it holds so far, short of that.
- **Partly:** a known place breaks it, named here or in an issue. The slice that touches that place mends the code or the
  rule.
- **Failed:** kept here with the reason.

A rule keeps its number. A letter marks one of several that shared a number until 2026-12-22. C10 was written anew on
2026-12-28 ([0019](docs/decisions/0019-economical-tests.md)): its letters a to h keep their subjects, and i to l are new.

| # | Rule | Held by | Status |
|---|------|---------|--------|
| C1a | Each layer is a crate, and no crate depends on one above it, test edges included | `deny.toml`, `deps.sh` | Proven |
| C1b | The platform and each app are separate workspaces, and no platform crate names an app's | `deps.sh` | Proven |
| C1c | Versions and lints are declared once, in each workspace | Reviewer | Testing |
| C2 | Each app has one composition root, with no globals and no injection framework | Reviewer | Testing: one app so far |
| C3a | An entity can't hold an invalid state: distinct id types, enums for states, and private fields where they constrain each other | Tests | Testing: one crate so far |
| C3b | Outside data is parsed once, at the edge; a word this client doesn't know is kept, word and all, in an `Unknown` that only parsing makes | Tests | Partly: `stages.rs`' `Step::Unknown` drops the word, and anyone can make it |
| C3c | In a list, an entry that can't be read costs its own row, named by its id; a single read fails whole | Tests | Testing: one crate so far |
| C3d | An optional part that can't be read is marked unreadable, and its owner still reads | Tests | Testing |
| C4 | A domain service is one struct for each domain | Reviewer | Testing |
| C5 | A trait exists only where two implementations do, tests' included, and the crate that consumes it declares it | Reviewer | Kept but for one: `native-egui`'s `Shown`, for tests, has one, since a method on a type of `egui_kittest`'s needs a trait |
| C6 | A constructor takes at most four required inputs, then one options struct with `Default`; no builders | Reviewer | Partly: `shaped.rs` in `native-components` takes six |
| C7a | No `unwrap` or `expect` outside tests and their support modules | Clippy | Proven |
| C7b | A library's errors are typed, one enum for each boundary, with no catch-all | Reviewer | Testing |
| C8a | No crate brings an async executor other than Tokio | `deny.toml` | Proven |
| C8c | The async runtime is built in the composition root, and a future that needs it is documented to panic without it | Reviewer | Testing: one app so far |
| C8b | Every task and thread has an owner and a way to end it, and the UI thread never blocks | Tests | Testing |
| C9 | `unsafe` is denied, except in a function that calls the platform, with its `// SAFETY:` reason and an `#[expect]` | Clippy; that it calls the platform, a reviewer | Proven |
| C10a | Public behaviour is tested from `tests/`, in one binary for each crate, `tests/it/main.rs`; an in-module test is for a private algorithm | Reviewer | Partly: `frame.rs` in `native-egui`, `field.rs` in `native-headless` |
| C10b | A behaviour is proved once, in the lowest crate that can show it, at the smallest size that shows it. A layer above proves only its wiring; a rule of the toolkit is proved on a small program, and on a screen only for what the screen adds | Reviewer | Partly: the screens' contract walks the app's frame in each of 147 states, 125 of them at night ([0019](docs/decisions/0019-economical-tests.md)) |
| C10c | A test reads no clock, waits for no time, starts no real device, and writes only to a folder of its own. One that must is a system test, and runs at night. A time that only bounds a hang is at least ten times what is expected | Reviewer | Partly: `events.rs` in `native-http` sleeps; `item.rs` and `uploads.rs` in `mikoshi-screens` share the system's folder |
| C10d | A new or changed test is seen to fail once, by a planted fault; several go into one build. One that arranges an order, a fault or an answer asserts that it came | `plant` | Testing |
| C10e | A test double sends what the service sends, checked against the real service before each build that a person gets, and keeps what it received byte for byte | `mise run live` | Partly: it ran at checkpoints alone |
| C10f | A test of what a tool or a person perceives reads it as they do, and not by the code under test | Tests | Testing |
| C10g | What can come in any order is a property, drawn at random and shrunk when it fails, with each failure kept as a test; or it is gone through whole where it is small enough. No order is waited for, and a test that claims an order is given the answers out of it | `proptest`, by `support/walk.rs` in `mikoshi-state` | Partly: its four long walks. Short walks with dice of their own, `focus`, `unfinished` and `joining`, change when someone works on them |
| C10h | Each promise about cancelling or dropping has a test, and a claim about files, locks or paths is proved only on the systems where its test ran | Tests | Testing |
| C10i | Only what ships is tested. A backend that nobody uses keeps one program that shows the interface isn't the other's; its other tests go to the night before they go | Reviewer | Testing. The headless halves went at once, by [0019](docs/decisions/0019-economical-tests.md)'s second decision, since each had its twin on egui |
| C10j | A pull request runs what it touches: on Linux all of it, elsewhere the build, the lint and the crates that [0019](docs/decisions/0019-economical-tests.md) names. The newest `main` runs whole each night, with the stress tests: load, scale, endurance and speed, in release. (Here that ended on 2026-12-29, with the project.) A stress test that also proves a behaviour is split, and the behaviour stays before the merge at a small size. A time that a test holds, by `time_limit`, is proved on a person's machine before a build; CI allows twice that, so red there means that it grew | `ci.yml` | Testing: it ran so for one day |
| C10k | A test that fails now and then is mended or taken out within the week, by the lead where nobody else does. It is tried again to learn from it, never to pass | Reviewer | Testing |
| C10l | What can lose, send, delete or approve for a person is on [the list of critical bases](docs/critical-bases.md), with the tests that hold it, and is tested before the merge | Reviewer | Partly: the list names its gaps |
| C11 | Everything read from outside the process has a limit in bytes and in time, set where it is read, and a test that exceeds each | Tests | Proven for the network; Testing for files |
| C12 | An operation takes and returns plain data in the lowest crate that can hold it, and moves to a shared crate when a second caller needs it | Reviewer | Testing: a principle, hard to mark broken |
| C13a | What is kept on disk names its service and its format's version, and is written whole or not at all | Tests | Testing |
| C13b | Each kind of file says what removes it, and when | Reviewer | Partly: issue 41 |
| C13c | A lock on a file has a time limit | Reviewer | Testing: no test waits one out |
| C14a | Every fact and every operation has one owner; everything else asks it, and keeps no copy without a measurement that calls for one | Reviewer | Partly: issues 36, 37, 38 |
| C14b | Each crate's documentation says what it owns, what it derives, and from what | Reviewer | Partly: 9 of 19 crates |
| C15 | A module's interface is Queries, Commands, Events and Reactors, as plain data that names no transport | Reviewer | Partly: 7 of 19 crates list theirs |
| C16 | The established way to do a thing, an open standard first, is found before one is designed; what is added to it says why | Reviewer | Testing: a working rule more than a code rule |
| C17 | Code and scripts that start heavy work bound its memory as well as its time | `bounded.sh`, its hook | Testing |
| C18a | A file defines one core type, the operations it owns, and the smaller types that build it. A file that holds only operations of a type defined elsewhere is kept for those that touch fields shared under C18c, and its first line says whose they are | Reviewer | Testing: `native-core`'s `Request` was the first; `State`, `Screen` and the domain's `content/mod.rs` break it (issue 123) |
| C18b | A folder holds the types that together give one feature, and its `mod.rs` says which | Reviewer | Testing |
| C18c | Where only one file beside a type's own touches some of its fields, those fields are a type of their own, with private fields | Reviewer | Partly: issue 123 |
| C18d | An operation against the network, the disk, the system or a UI framework lives in that technology's layer, in a file named for the type it serves | Reviewer | Testing |
| C19 | A message from another program is believed only from the sender that was asked, and for the request that was made | Tests | Testing: the portal's answers |
| C20 | What reads another program's format has a test on what each program it is meant to take from writes, named by that program, and not on its specification alone | Tests | Testing: a dropped list, with Chromium's two forms |
| C21 | What holds a domain's rules is given facts and gives back what is to be done: it does no I/O, reads no clock, starts no loop, and names nothing of what drives it. What drives it does the work, and names nothing of the domain's inside | Reviewer; `deny.toml` between crates; `rules_names.py` for a window's rules | Testing: a window's rules, `native-interaction`, name no backend, clock or `Ui`, and give back values; `Memory::frame`, in `native-frame`, names no key, kind, role or rectangle, and nothing above the view reaches the rules |
| C22 | No caller is trusted to know an order. The best is that there is none; then one operation that owns it, its steps private; then the types, where each step takes the one before by value and gives the next; and last, a loud failure | The compiler, reviewer | Testing: the round of a window's frame, in `native-interaction`; the list of its parts' orders is in the journal of m3-frame. The rows of a list, by `show_rows` |

## Native clients

| # | Rule | Held by | Status |
|---|------|---------|--------|
| N1 | Only the backends depend on the UI framework | `deny.toml` | Proven for the dependency; egui's types still show in `native-egui`'s interface (issue 69) |
| N2a | View state is plain data in a crate with no UI framework, and is tested there | `deny.toml`, tests | Proven |
| N2b | A frame costs by what is visible, not by what there is | Stress tests | Testing: measured, and no test of the suite names it yet |
| N2c | A read asked again after a change is never answered by one sent before it, and a read that a send cancels is asked again whatever comes of the send | Tests | Testing |
| N3 | Every screen and state opens directly, in development builds, for captures and tests | Reviewer | Testing |
| N4 | Every control is reachable by keyboard, and named in the accessibility tree where the framework has one | `native-contract` | Testing: a text field is told by its control as all else is, `a_field_is_told_as_its_control_says` on both backends |
| N5 | One layout adapts from 320px to desktop widths | `native-contract` | Testing |
| N6a | Each concern has one vocabulary, owned by the lowest layer that needs it and let through those above | Reviewer | Testing |
| N6b | A library from outside is named in one module, and no type of it shows above that crate, except where a backend hands its framework what it asks for | `deny.toml`, reviewer | Partly: issues 37, 69 |
| N6c | Each layer hides the types of the one beneath | | Failed: egui is six layers in one, and hiding AccessKit's names spread them ([0008](docs/decisions/0008-foundation-corrections.md), decision 5) |
| N7a | Everything a person can do is a command, plain data, which clicks, keys, menus, screen readers and tests all send, and one place runs | `native-contract` | Partly: proven for what a control sends; a selecting drag and the wheel act in the widget, and no key or tool can send them |
| N7b | One router, knowing where focus is, decides which command a key means; a widget acts on keys only to edit text | `native-contract` | Proven |
| N7c | Two facts, each answered by one function, say whether a control can be used now: what it offers, or why not; and whether a dialog or drawer makes it inert. Drawing reads both, and what runs a command refuses by both | Tests | Testing |
| N7d | The client sends no change again by itself: what became of one is read, or said not to be known, and a person decides | Tests | Testing |
| N7e | A write that sets a value says what it expects to find, and never overwrites someone else's change | Tests | Testing |
| N7g | Where a write can't be repeated and the service gives it no id, the code says how its arrival is recognised, and what stays in doubt | Tests | Testing: `drafts` in `mikoshi-state` says it for a message; for a new session, that an empty one may have been made |
| N7f | A command that needs confirming fails with an error that carries what to confirm, and is sent again with it | Tests | Testing |
| N8 | A program behaves as its host expects, by open standards first, and by the host's published contract where none exists ([hosts](docs/hosts.md)) | Look targets | Testing: Linux alone so far |
| N9 | A layout takes what has to have a place, and the words of its texts, from the page. No screen writes a list of them by hand | `Contents::lay`, and Clippy refuses `Part::lay` in `mikoshi/` and `native-components` | Partly: the list is held, but for what `Contents::only` lets pass where none of a region's layouts takes it. That a text's words come from the page isn't: a call's title, what always adds, and "Nothing chosen yet." are still taken from the state |
| N10 | No two things on a page have one name | `native-contract` | Testing: a page's text and controls, in each state of the preview |
| N11 | What an accessibility tool is told of, it is told where that stands, but for what is only told (`Control::is_only_told`) | `native-contract` | Testing: that there is a place, and not that it is a sensible one, and only as each state of the preview opens. A list's rows, and what a component tells of its own, are let be |
| N12 | A list declares itself (`declare`), its name said once. The page and the frame name the same lists | `native-contract`, in each frame that a test watches | Testing. It lets be what a dialog covers, the list of a select, rows (`add_many`) whose list shows nowhere or that no region says it scrolls, and two lists of one name |
| N13 | What the focus goes to comes into view by the list that shows it (`List::show`, `Body`, a transcript's `Sheet`). No screen works out when | `native-view`'s `show_rows` and `show_one`, by their tests | Partly: whoever paints in one that scrolls as one still says where the control with the focus is, and `Body::lay` finds that itself |
| N14 | After a command, what shows is what would be laid out anew | `native-contract` | Testing: after each key that sends something, in each state of the preview. It misses what changes by a click, by a tool, or without a command; what isn't painted text, such as a fill, a color, or what a tool is told; what is out of view; and a text that moves by less than a pixel |
| N15 | Each click acts on what is under it, however soon it follows the one before. The second press of a double click does nothing in two cases: on the control that the first clicked, where that starts what goes on outside the app or by itself (`Control::starts`), or stops it (`Control::is_stop`), also where what the first started is over by then and the control is as it was (the lead, 2026-12-26: as narrow as this, so a third press acts, a second after the double click's time, and one after a press that did nothing); or on one that takes turns with what the first was on (one group of `Page::alternate`: Stop and Send, whichever way they turned; A24; and what starts a player with the bar that comes in its place, which `PlayerBar::declare` asks for), and where the first chose an option from a list, whatever stands beneath. By Jaime, 2026-12-20: "debounce any inputs for 120ms when transitioning between send and stop". So a press by pointer, finger or key on Send or Stop does nothing within 120 ms of the frame that shows one in the other's place, and so on one that by itself has come to mean something else, as Pause that is Play once the sound has ended. The same goes for any control that is or was a stop and means something else now, whoever turned it, the person or the program, with no page naming it: Download that became Stop saving, Cancel of an upload that became Clear. That hold lasts 120 ms and doesn't begin anew while the control goes on turning by itself, so a stop never goes dead; a press that gets through begins it anew. The contract refuses a row of a list that is a stop, since the toolkit sees none turn, and what is neither a button nor a link and says that it starts something, as a check box, whose second click turns it back. A change in one group holds no press on another. What acts for the person and can't be taken back, as an approval, takes a press once it has stood where it is for half a second, and looks disabled until then (`Control::is_final`; A28); a box of that kind that the person turned stands on, so they may turn it back at once. What is told over the page is what a press on it is for (A23), and a press on a call that is gone does nothing (A29). What is pressed stays where it is for as long as a second press can follow, and that is over once the person gets about by the keyboard, by Tab or any key but Escape, one that types a letter, and one held with Control, Alt or Meta: as by an arrow, Home, Enter, Space, Backspace or Delete. What the focus goes to shows at once then. A second finger ends the press of the first with no click at all: two fingers make what they hold larger or smaller | `native-interaction`'s `Pointer`, `Pressing`, `Alternates` and `Standing`; `native-contract`, for a list and for a row that is a stop | Testing: `rows::*`, `lists::*`, `select::*`, `same::*`, `standing::*`, `player::*` and `holding::tab_right_after_a_press_shows_where_it_goes` in `native-components`, on both backends, and the client's `session::*` and `told::*`. A double click is two presses within 0.3 s and 6 points, by the time of the frames that they come in. A tool's click names Send or Stop itself, so it is for that at once; Enter in the message and Escape are on neither, and aren't held by this |
| N16 | A click ends on the very control that it began on, a tool's act is for a control that it was told of, and a key presses the control that a frame has shown to have the focus, or that the person took it to themselves since. The control that a window opens on is no such one, but where the program or a dialog sent the focus there: nothing shows it, so the first Tab marks it and stays, or goes on from what it passes by, as a heading; and a key that would press it only marks it, while one that copies or selects does so. So it is where a click, or time, took a control away and the focus fell to one that a key would press: a tool then hears that it is on the window, until it is marked. Four are no such fall: to what takes turns with the control before (`Page::alternate`), as Pause after a click on Play, which the next key presses; to a field, whose caret shows; to what is only read, where a key presses nothing; and any after a key or a tool's act, which is marked and told at once. One of the same name is another in a new generation of its region, and where a press on it means something else (`Control::meaning`), as Pause that becomes Try again. What stays and comes to mean something else, as Download that becomes Stop saving, keeps the focus, and is as Play and Pause: the next key acts 120 ms after a frame has shown it, where it is or was a stop (`Control::is_stop`), which no page has to name; else as soon as one has. A key has no double click: a second Enter after that starts again what the first started, where it is over by then | `native-interaction` | Testing: `same::*`, `fallen::*` and `first::*` in `native-components`, on both backends, and in `native-contract`, in each state of the preview, the first key, the key after a click that took its control away, and what a tool hears. A row of a list that went and came back in one generation is taken for the same. So is a notice that was dismissed and is told again. The page says what a press means, and the rules can't know where it says too little: in the client `Command::meaning` answers for each command, with no default: two that differ in kind, or in what they are done to, differ, but where it says why they are one, as for what the person wrote themselves. A key presses what one frame has shown, however short that was; only Stop's key is held longer, for the draft (`Command::HoldDraft`) |
