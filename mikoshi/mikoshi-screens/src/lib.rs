//! The Mikoshi client's own screens: what a person sees of the service, on the toolkit's contract and the
//! components, over any [`Feed`] of `mikoshi-state`.
//!
//! It stands in layer 7 ([layers](../../../context/layers.md)) beside `native-components`: it names no backend and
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
//! - **Queries:** [`Screen::theme`], [`Screen::transcript`], and what the toolkit asks of a frame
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
//! - **What happened** is an Event of the state's, which [`Feed::settle`] hands on: a change done, an upload
//!   ended. It is told to an accessibility tool by a polite status that nothing draws, each in a node of its own,
//!   and what is told before a page holds it is joined onto it, so two in one frame are both heard. What of it
//!   lasts is a notice, counted on the bell and listed under it, where each is followed or dismissed.
//! - **What holds** is a Query of the state's, asked each frame: the service can't be reached (the listening
//!   has lost it, or never connected and the first reads failed for want of an answer), or this client may only
//!   read. A read that fails while the listening holds is that view's own trouble, with why and Try again. It stands as a banner at the top of the main pane, at every width, so that a narrow window shows
//!   it with its drawer closed, until it no longer holds. A service out of reach is an alert, told at once; read
//!   only is a status, told when a person is free. Each is told when it comes, and its name doesn't change while
//!   it holds, so it is told once; the detail is its description.
//! - **Why a control can't be used** is its own refusal, told as its description and drawn disabled; and the last
//!   refusal of something asked for is an alert at the bottom, until something else is asked for, a node of its
//!   own each time, so the same refusal twice is heard twice. What is told is marked as heard when the next frame
//!   begins, never by a page, which is a Query the toolkit asks for before each key.
//!
//! Known, for later (review of m3-telling):
//!
//! - L5: [`Feed::settle`] is composed three times (here, the demo, a test's feed): reports, then the state's news.
//!   A feed that forgets the news loses every Event silently; the state could hand both out in one call.
//! - L7: the last thing told stays in the tree, so a tool that attaches later is told it again as it comes.
//! - A notice's controls are named by its place in the list (`Id::Notice`), so after a dismissal the next takes
//!   the node of the one before; it holds because each name is read against the state anew (L9).
//!
//! # What it lets through of the crates beneath (N6)
//!
//! - `mikoshi-state`'s `State`, `App`, `Command`, `Refusal`, `Focus`, `Offer`, and `Offered`, in [`Feed`] and in
//!   the screen's ids: the screen is the state's, so a replacement of the state changes the screen with it.
//! - `native-components`' `Themes`, which [`Screen::new`] takes, and with the `testing` feature `Theme` and
//!   `Transcript`: a replacement of the components changes what an app hands the screen.
//! - `native-markdown`'s `Command`, in [`Command::Conversation`](screen::Command::Conversation), which the
//!   conversation runs: scrolling is one.
//! - `native-toolkit`'s contract, which [`Screen`] implements as its `App`, and its `Key` in
//!   [`tree::Contexts::press`]: the backend-free layer every screen is drawn through.

mod follow;
pub mod screen;
pub mod tree;

pub use screen::Screen;

use mikoshi_state::command::{Command, Refusal};
use mikoshi_state::focus::Focus;
use mikoshi_state::settings::Offered;
use mikoshi_state::state::State;

/// What a screen is filled from: the state, and whatever answers what it asks for. The desktop app's is the
/// state's `App` on a service; the demonstration's, made-up answers given at once. The screen is the same over
/// either, which is why this is a trait (C5): the two are real.
///
/// Known: seven of its methods forward one to one to `App`'s; only who answers a request differs, and that seam is
/// the service's, in the state. Decide when items or search first add a method here (review of m3-screens, 6).
pub trait Feed {
    /// Everything the screen shows.
    fn state(&self) -> &State;
    /// Runs a person's command, or says why it can't be done.
    fn run(&mut self, command: Command) -> Result<(), Refusal>;
    /// Offers the sets the catalog has now.
    fn offer_sets(&mut self, offered: Offered);
    /// Tells of what is wrong with the look, or that nothing is now.
    fn tell_of_look(&mut self, told: Option<String>);
    /// Says whether the window is wide enough for the contexts beside the view.
    fn set_wide(&mut self, is_wide: bool);
    /// Says where the focus is now.
    fn focus_is(&mut self, at: Focus);
    /// Where the state wants the focus to go, once.
    fn take_focus(&mut self) -> Option<Focus>;
    /// Takes in what has been answered, and returns what happened that a person is to hear of: the state's Events,
    /// such as a change done or an upload ended, oldest first. Each frame asks, over every feed, so that the screen
    /// runs one way.
    fn settle(&mut self) -> Vec<String>;
}

impl Feed for mikoshi_state::app::App {
    fn state(&self) -> &State {
        Self::state(self)
    }

    fn run(&mut self, command: Command) -> Result<(), Refusal> {
        Self::run(self, command)
    }

    fn offer_sets(&mut self, offered: Offered) {
        Self::offer_sets(self, offered);
    }

    fn tell_of_look(&mut self, told: Option<String>) {
        Self::tell_of_look(self, told);
    }

    fn set_wide(&mut self, is_wide: bool) {
        Self::set_wide(self, is_wide);
    }

    fn focus_is(&mut self, at: Focus) {
        Self::focus_is(self, at);
    }

    fn take_focus(&mut self) -> Option<Focus> {
        Self::take_focus(self)
    }

    fn settle(&mut self) -> Vec<String> {
        let reports = Self::settle(self).into_iter().map(|it| it.to_string());
        reports.chain(self.take_news()).collect()
    }
}
