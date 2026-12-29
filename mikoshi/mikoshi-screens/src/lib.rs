//! The Mikoshi client's own screens: what a person sees of the service, on the toolkit's contract and the
//!
//! components, over any [`Feed`] of `mikoshi-state`.
//!
//! It stands in layer 8 ([layers](../../../docs/layers.md)), above `native-components`: it names no backend and
//! no app, so the desktop app, the demonstration, and later the phones compose the same screen. What is Mikoshi's
//! own stays here and out of the components, which every client shares (C12).
//!
//! # What it owns, derives, and keeps (C14)
//!
//! It owns no fact. Everything a person can use comes from the state, through the feed: what there is and in which
//! order, what each control says and sends, what covers what, and where the focus goes. It derives the theme of
//! each frame from the settings and the sets, and keeps it, the conversation as laid out, and the last refusal
//! until something else is asked for.
//!
//! # Its interface (C15)
//!
//! - **Queries:** `Screen::theme`, `Screen::transcript`, and what the toolkit asks of a frame
//!   (`page`, `show`).
//! - **Commands:** the screen's [`Command`](screen::Command)s, which the window runs as keys and clicks send them,
//!   and [`Screen::ask`], which runs one of the state's.
//! - **Events:** none of its own; the themes' Look Events are passed on to the state as they come.
//! - **Reactors:** none; the app's Reactors send it Commands.
//!
//! # How it tells a person (C15, C16)
//!
//! It follows the web's idiom for status messages (ARIA live regions, WCAG 2.2's 4.1.3) and its banners, and
//! the web client's own choice of no toasts (interface proposal 5):
//!
//! - **What happened** is an Event of the state's, which [`Feed::events`] hands on: a change done, an upload
//!   ended. It is told to an accessibility tool by a polite status that nothing draws, each in a node of its own,
//!   and what is told before a page holds it is joined onto it, so two in one frame are both heard. It ends after ten seconds,
//!   since it needn't be so any more, and a page that is read still held it. What of it
//!   lasts is a notice, counted on the bell and listed under it, where each is followed or dismissed.
//! - **What was done to the context that shows**, a rename or a move, stands as a line where the banners do, with Undo, until
//!   the person goes elsewhere. No time takes it away. What it says changes in its place, which has room for each thing that
//!   it may come to say, so that nothing under it moves: that it was taken back, or that someone else changed the context.
//!   It is told as what happened is, so the line is no status of its own. Undo's key is heard while there is the line, and
//!   where that is scrolled out of view it leads there first.
//! - **What holds** is a Query of the state's, asked each frame: the service can't be reached (the listening
//!   has lost it, or never connected and the first reads failed for want of an answer), or this client may only
//!   read. A read that fails while the listening holds is that view's own trouble, with why and Try again. It stands as a banner at the top of the main pane, at every width, so that a narrow window shows
//!   it with its drawer closed, until it no longer holds. A service out of reach is an alert, told at once; read
//!   only is a status, told when a person is free. Each is told when it comes, and its name doesn't change while
//!   it holds, so it is told once; the detail is its description.
//! - **Why a control can't be used** is its own refusal, told as its description and drawn disabled. A field can be used
//!   while it can be typed in, whatever Enter would do there: why that can't be done is its button's to say. The last
//!   refusal of something asked for is an alert that lies over nothing a person can press, where there is such a place, until
//!   Escape, the next press, or until something else is asked for, a node of its own each time, so the same refusal twice is heard twice. What is told is marked as heard when the next frame
//!   begins, never by a page, which is a Query the toolkit asks for before each key.
//!
//! # Where the parts stand
//!
//! A person chooses a layout in the settings, from a short list. [`arrangement`] is the one table of which part stands where in each,
//! as wide as the window is. The screen draws by it, and tells the state what follows from it (`Command::SetWide`, `SetAreas`); the
//! state then says what each part holds. A layout moves whole parts: a view is written once for all, with
//! the same rows, actions and keys. What a layout has another way to can go from a view. In "Places" these are the tabs Context and
//! Chat, for the strip leads there, and with them the list of one context's own chats, for all are in one list.
//!
//! # To add a view
//!
//! In this order, each step with its test. The signal flow (`screen/signals.rs`) is one to read beside it, whole. The older
//! views work out each place by hand: don't start from how they are shown.
//!
//! 1. **The state** (`mikoshi-state`) says what there is: a `Location` for the way there, a `View` for what is read, an
//!    `InView` for each control by name, with its `Command`, its label, its place in the order and why it is refused
//!    (`focus/view.rs`).
//! 2. **The page** declares it: an arm in `declare_view` (`screen/view.rs`), a `Region` for each text to read, and
//!    what those say (`screen/page.rs`). The state's order is Tab's.
//! 3. **The view** shows it: a module of its own under `screen/`, called from `view` in `screen/view.rs`. All that the page
//!    declares is placed, by a layout that names its parts, in a [`Body`](native_components::Body) that scrolls:
//!    [`Body::lay`](native_components::Body::lay) paints the texts, brings what has the focus into view, and ends a debug build
//!    over what was left out. `native-components/examples/notes` is one to start from. Rows by the hundred are a list's, on
//!    `native-view`'s page. What is one line whatever it says is painted by [`line`](native_components::line).
//!    A dialog that holds such a list, as the events' (`screen/events.rs`), shows it in place of the dialog's own body.
//!    What grows with time goes by [`Feed::now`], and the state says until when all of it stays as it is: the view asks for a
//!    frame then, and for none otherwise.
//! 4. **Its tests** stand in `tests/it/`, over `support`: a service that answers, `open_at`, `go_to` and `press`, `says`. One goes
//!    by Tab alone to what sends or deletes.
//! 5. **The preview** gets a state for each way that it can look (`mikoshi-preview`: `Open` in `client.rs`, and a line in
//!    `contract.rs`), by which the contract is kept and it is captured. This isn't optional: that what a tool hears has a place
//!    (N11) and that no old words stand after a command (N14) are asked of the preview's states alone, and that the page
//!    and the frame name the same lists (N12) only of what some test shows.
//!
//! # To add a piece within a view
//!
//! As the stages stand within an item's view (`screen/stages.rs`), which is itself laid the older way:
//!
//! 1. **What is said** stands in one list of parts, made by one function from the state. The page is declared from it, by
//!    `Page::open` for the piece and `Page::text` for what a tool is to read as one text, and nothing else holds an order.
//! 2. **It is called** from the view's `declare_..` where it comes in the reading order: `before` cuts the state's controls there.
//! 3. **Its place** is found by [`Contents::of`](native_components::Contents::of) the piece: walk its ids, give each its
//!    words by [`said`](native_components::said), and lay the parts by `laid`. `Placed::take_in` puts it into the view, which
//!    goes on beneath its `bottom`; its words go among the `pieces` before that, since `take_in` leaves `said` out.
//! 4. **What opens and closes by itself** holds nothing that takes the focus, or says where that goes. What a person's own
//!    press takes away leaves its place to nothing that can be pressed.
//! 5. **What changes often** isn't live. The view's one status tells what matters of it, in words that change only then.
//! 6. Its tests, and a state of the preview for each way that it can look, as for a view.
//!
//! # What it lets through of the crates beneath (N6)
//!
//! - `mikoshi-state`'s `State`, `Event`, `App`, `Command`, `Refusal`, `Focus`, and `Offer`, in [`Feed`] and in
//!   the screen's ids: the screen is the state's, so a replacement of the state changes the screen with it.
//! - `native-catalog`'s `Themes`, which [`Screen::new`] takes, and with the `testing` feature `Theme` and
//!   `Transcript`: a replacement of the components changes what an app hands the screen.
//! - `native-markdown`'s `Command`, in [`Command::Conversation`](screen::Command::Conversation), which the
//!   conversation runs: scrolling is one.
//! - `native-frame`'s `App`, which [`Screen`] implements, `native-view`'s `Ui` and `Page` in that, and `native-interface`'s
//!   `Key` in [`tree::Contexts::press`]: what every screen is drawn through, whatever the backend.

pub mod arrangement;
mod entry;
mod follow;
pub mod screen;
pub mod tree;

pub use screen::Screen;

use mikoshi_domain::time::Timestamp;
use mikoshi_state::command::{Command, Refusal};
use mikoshi_state::state::{Event, State};
use native_components::tokens::Scheme;

/// What a screen is filled from: the state, and whatever answers what it asks for. The desktop app's is the
/// state's `App` on a service; the demonstration's, made-up answers given at once. The screen is the same over
/// either, which is why this is a trait (C5): the two are real.
pub trait Feed {
    /// Everything the screen shows.
    fn state(&self) -> &State;
    /// Runs a command: a person's, or what the window and the catalog tell. Or says why it can't be done.
    fn run(&mut self, command: Command) -> Result<(), Refusal>;
    /// Takes in what has been answered.
    fn settle(&mut self);
    /// What happened since this was last asked, oldest first, each once: the state's outbox.
    fn events(&mut self) -> Vec<Event>;
    /// What time it is, for what grows as time goes by. The screen asks once a frame, so that all of a frame is of one moment.
    fn now(&self) -> Timestamp;
}

impl Feed for mikoshi_state::app::App {
    fn state(&self) -> &State {
        Self::state(self)
    }

    fn run(&mut self, command: Command) -> Result<(), Refusal> {
        Self::run(self, command)
    }

    fn settle(&mut self) {
        Self::settle(self);
    }

    fn events(&mut self) -> Vec<Event> {
        Self::events(self)
    }

    fn now(&self) -> Timestamp {
        Timestamp::now()
    }
}

/// The scheme of a name, as the look harness gives one in `LOOK_THEME` to stand in for what the system prefers; none
/// where it gives none.
pub fn scheme_named(name: Option<&str>) -> Result<Option<Scheme>, String> {
    match name {
        None => Ok(None),
        Some("light") => Ok(Some(Scheme::Light)),
        Some("dark") => Ok(Some(Scheme::Dark)),
        Some(name) => Err(format!("no theme '{name}'")),
    }
}
