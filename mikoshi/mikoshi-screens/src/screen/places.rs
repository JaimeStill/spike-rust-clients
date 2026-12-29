//! What the screen keeps of each place a person has been at: where it is scrolled to, what is open and selected in its
//! conversation, and what has the focus, so that a place comes back as it was left. The state's history says which
//! places those are ([`State::steps`](mikoshi_state::state::State::steps)), as a browser's says which pages it keeps
//! whole for Back; this follows it, and never goes anywhere itself.

use super::body::{BESIDE, DETAILS, ITEMS, LISTED, TEXT, VIEW};
use super::decisions::Cards;
use super::item::Heading;
use super::pdf::Typed;
use super::whole::Turned;
use super::{Id, Region, Screen};
use crate::Feed;
use crate::follow::Shown;
use mikoshi_domain::digest::Sha256;
use mikoshi_domain::id::{ItemId, SessionId, SubagentId};
use mikoshi_state::focus::InView;
use mikoshi_state::state::State;
use mikoshi_state::view::View;
use native_components::{Body, EntryList, Inside, Leaves, Names, PlayerBar, Transcript};
use native_markdown::Document;
use std::num::NonZeroU64;
use std::sync::Arc;

/// The conversation, which scrolls under this name.
const TALK: &str = "conversation";
/// The pages of a PDF, which scroll under this one.
const PAGES: &str = "pages";
/// What is told of a session that opened while a person types on.
const OPENED: &str = "The new session is open.";

/// What the entries of a view are.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Shows {
    /// A page of a context's items, by its number and size.
    Page(NonZeroU64, usize),
    /// What a search found, by the answer it came in.
    Answer(u64),
}

/// Whose side of which session.
type Side = (SessionId, Option<SubagentId>);

fn side_of(state: &State) -> Option<Side> {
    match state.view() {
        View::Session(view) => Some((view.session, view.agent)),
        _ => None,
    }
}

/// One step of the history as the screen shows it.
pub(super) struct Place {
    /// The step, by the state's number for it.
    step: u64,
    /// Whose side of which session it shows, where it shows one.
    pub(super) side: Option<Side>,
    pub(super) transcript: Transcript<Id>,
    /// The calls that wait at its end.
    pub(super) cards: Cards,
    /// Whether those show, and whether all of the session scrolls as one with them.
    pub(super) turned: Turned,
    /// What the transcript shows.
    pub(super) shown: Option<Shown>,
    /// The text of an item that it shows, where it shows one.
    pub(super) read: Option<Arc<Document>>,
    /// The pages of the PDF in an item, where it has one.
    pub(super) leaves: Leaves<Id, (ItemId, Sha256)>,
    /// The bar of the recording in an item, where one is open.
    pub(super) bar: PlayerBar,
    /// What was typed for the number of a page, until they go there.
    pub(super) typed: Option<Typed>,
    /// The main view where it scrolls as one.
    pub(super) scrolled: Body<Id>,
    /// The sessions of a context, or an item, which scroll by themselves.
    pub(super) listed: Body<Id>,
    /// The messages over the one to send.
    pub(super) beside: Body<Id>,
    /// What each tab of an item's details has, by [`Tab`](mikoshi_state::details::Tab).
    pub(super) details: [Body<Id>; 2],
    /// The last of those messages as the frame before showed it: another one after it has just come.
    pub(super) last_beside: Option<Id>,
    /// The items of a context, or the matches of a search.
    pub(super) items: EntryList<Id>,
    /// What its text was laid out by in the last frame, and where what scrolls began in the window.
    laid: Option<(LaidBy, f32)>,
    /// Whether an item's head scrolls with what is in it.
    pub(super) head: Heading,
    /// What the items are: others start at their top.
    shows: Option<Shows>,
    /// The control of the view that has the focus, or had it as the place was left; none while the focus is elsewhere,
    /// where Back leaves it.
    pub(super) focus: Option<Id>,
}

impl Place {
    /// The place of a step that was just made: at its top, or at a conversation's end.
    /// The place of an item has the item's content where a session has its conversation, called `content`.
    pub(super) fn new(state: &State) -> Self {
        let names = Names {
            whole: Id::Region(Region::Conversation),
            link: Id::Link,
            fold: Id::Fold,
            touch: Id::Grip,
            read: |id| match id {
                Id::Link(link) => Some(Inside::Link(*link)),
                Id::Fold(message) => Some(Inside::Fold(*message)),
                _ => None,
            },
        };
        Self {
            step: state.step(),
            side: side_of(state),
            transcript: match content_name(state) {
                Some(told) => Transcript::document(TEXT, names, told),
                None => Transcript::new(TALK, names),
            },
            cards: Cards::default(),
            turned: Turned::default(),
            shown: None,
            read: None,
            leaves: Leaves::new(PAGES, Id::Region(Region::Pages)),
            bar: PlayerBar::default(),
            typed: None,
            scrolled: Body::new(VIEW),
            listed: Body::new(LISTED),
            beside: Body::new(BESIDE),
            details: DETAILS.map(Body::new),
            head: Heading::default(),
            last_beside: None,
            items: EntryList::new(ITEMS),
            laid: None,
            shows: None,
            focus: None,
        }
    }
}

/// What breaks the lines of a part of the window: how wide it is, how large text is, and the fonts there are.
pub(super) type LaidBy = (f32, f32, u64);

impl Place {
    /// Takes in what the text is laid out by, and where in the view the part of it begins that scrolls, before that is shown.
    ///
    /// What a person reads stays where it is in the window, whatever stands over it: how a download went comes and goes there, and so
    /// does what leads to a call. Where lines break elsewhere, all that stands over it does too, and it goes with the view. This is the
    /// one place that says which, for a file and for a session.
    pub(super) fn lay(&mut self, by: LaidBy, top: f32) {
        let was = self.laid.replace((by, top));
        if was.is_some_and(|it| it.0 == by && it.1 != top) {
            self.transcript.outstay();
            self.leaves.outstay();
            self.listed.outstay();
        }
    }

    /// Notes what the items are that show.
    pub(super) fn turn_to(&mut self, shows: Option<Shows>) {
        if self.shows != shows {
            self.items = EntryList::new(ITEMS);
            self.shows = shows;
        }
    }
}

/// What the content of the item that shows is called.
fn content_name(state: &State) -> Option<String> {
    matches!(state.view(), View::Item(_)).then(|| "Content".to_owned())
}

/// Whether a control is the main view's, which is another at each step.
fn is_in_view(id: &Id) -> bool {
    match id {
        Id::View(_)
        | Id::Link(_)
        | Id::Fold(_)
        | Id::Player(_)
        | Id::PageNumber
        | Id::More
        | Id::Larger
        | Id::Smaller => true,
        Id::Region(region) => {
            matches!(
                region,
                Region::View
                    | Region::Conversation
                    | Region::Pages
                    | Region::Listed
                    | Region::Beside
                    | Region::Decisions
                    | Region::Ask(_)
                    | Region::Unwhole
            )
        }
        _ => false,
    }
}

impl<F: Feed> Screen<F> {
    /// Shows the place of the state's step: the one that was kept, whose focus the toolkit is asked to give back, or a
    /// new one. A person who goes from one agent of a session to another and back, by whichever way, finds each where they
    /// left it, so there a side is one place, whatever step it is at: a browser's page would be, that shows one after the
    /// other.
    pub(super) fn follow_step(&mut self) {
        let state = self.feed.state();
        let step = state.step();
        if step == self.here.step {
            return;
        }
        let side = side_of(state);
        let kept = self.places.iter().position(|place| place.step == step);
        let is_it = |place: &Place| side.is_some() && place.side == side;
        // The last that was left of them.
        let at = kept.or_else(|| self.places.iter().rposition(is_it));
        let mut next = match at {
            Some(at) => self.places.remove(at),
            None => Place::new(state),
        };
        next.step = step;
        next.turned = Turned::default();
        // Who goes through the agents by keyboard stays at the choice of them.
        let agent = Id::View(InView::Agent);
        let is_beside = side
            .zip(self.here.side)
            .is_some_and(|(to, from)| to.0 == from.0);
        let is_choosing = kept.is_none() && is_beside && self.here.focus.as_ref() == Some(&agent);
        if kept.is_none() && !is_choosing {
            next.cards.arrive();
        }
        // One left while the focus was elsewhere, as a click in the tree does, kept none. Where the focus is in the view
        // that goes, it can't stay where it is either: it goes to the heading, and leaves the place where it was scrolled.
        let is_leaving = kept.is_some() && self.here.focus.is_some();
        let heading = is_leaving.then_some(Id::View(InView::Top));
        // The first message makes a session, which shows once it is made, and a person types on in the message field
        // meanwhile. It is the same field to them: with the focus elsewhere, their next letters would be shortcuts.
        let message = Id::View(InView::Message);
        let is_typing = at.is_none()
            && matches!(state.view(), View::Session(_))
            && self.here.focus.as_ref() == Some(&message);
        let message = is_typing.then_some(message);
        if is_typing {
            // The heading would say it, and the focus doesn't go there.
            self.said.add(OPENED);
        }
        self.returned = if kept.is_some() {
            next.focus.clone().or(heading)
        } else {
            is_choosing.then_some(agent).or(message)
        };
        let left = std::mem::replace(&mut self.here, next);
        self.places.push(left);
        // Those of a history that has gone another way, or that are further than the state keeps whole.
        let steps: Vec<u64> = state.steps().collect();
        // Of the session that shows, every side that was seen stays, which its agents bound.
        let is_of_it = |place: &Place| {
            let both = place.side.zip(side);
            both.is_some_and(|(own, shown)| own.0 == shown.0)
        };
        self.places
            .retain(|place| steps.contains(&place.step) || is_of_it(place));
    }

    /// Notes where the focus is, for coming back to the place that shows.
    pub(super) fn note_focus(&mut self, id: &Id) {
        self.here.focus = is_in_view(id).then(|| id.clone());
    }
}
