//! What the screen keeps of each place a person has been at: where it is scrolled to, what is open and selected in its
//! conversation, and what has the focus, so that a place comes back as it was left. The state's history says which
//! places those are ([`State::steps`](mikoshi_state::state::State::steps)), as a browser's says which pages it keeps
//! whole for Back; this follows it, and never goes anywhere itself.

use super::body::{BESIDE, Body, Held, ITEMS, LISTED, TEXT, VIEW};
use super::decisions::Cards;
use super::{Id, Region, Screen};
use crate::Feed;
use crate::follow::Shown;
use mikoshi_state::focus::InView;
use mikoshi_state::state::State;
use mikoshi_state::view::View;
use native_components::{EntryList, Inside, Names, Transcript};
use native_markdown::Document;
use std::num::NonZeroU64;
use std::sync::Arc;

/// The conversation, which scrolls under this name.
pub(super) const TALK: &str = "conversation";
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

/// One step of the history as the screen shows it.
pub(super) struct Place {
    /// The step, by the state's number for it.
    step: u64,
    pub(super) transcript: Transcript<Id>,
    /// The calls that wait at its end, and what of them is kept in view.
    pub(super) cards: Cards,
    pub(super) held: Held,
    /// What the transcript shows.
    pub(super) shown: Option<Shown>,
    /// The text of an item that it shows, where it shows one.
    pub(super) read: Option<Arc<Document>>,
    /// The main view where it scrolls as one.
    pub(super) scrolled: Body,
    /// The sessions of a context, or an item, which scroll by themselves.
    pub(super) listed: Body,
    /// The messages over the one to send.
    pub(super) beside: Body,
    /// The last of those as the frame before showed it: another one after it has just come.
    pub(super) last_beside: Option<Id>,
    /// The items of a context, or the matches of a search.
    pub(super) items: EntryList<Id>,
    /// What the items are: others start at their top.
    shows: Option<Shows>,
    /// The control of the view that has the focus, or had it as the place was left; none while the focus is elsewhere,
    /// where Back leaves it.
    pub(super) focus: Option<Id>,
}

impl Place {
    /// The place of a step that was just made: at its top, or at a conversation's end.
    /// The place of an item has the item's content where a session has its conversation, called `content`.
    pub(super) fn new(step: u64, content: Option<String>) -> Self {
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
            step,
            transcript: match content {
                Some(told) => Transcript::document(TEXT, names, told),
                None => Transcript::new(TALK, names),
            },
            cards: Cards::default(),
            held: Held::default(),
            shown: None,
            read: None,
            scrolled: Body::new(VIEW),
            listed: Body::new(LISTED),
            beside: Body::new(BESIDE),
            last_beside: None,
            items: EntryList::new(ITEMS),
            shows: None,
            focus: None,
        }
    }
}

impl Place {
    /// Notes what the items are that show.
    pub(super) fn turn_to(&mut self, shows: Option<Shows>) {
        if self.shows != shows {
            self.items = EntryList::new(ITEMS);
            self.shows = shows;
        }
    }
}

/// What the content of the item that shows is called.
pub(super) fn content_name(state: &State) -> Option<String> {
    matches!(state.view(), View::Item(_)).then(|| "Content".to_owned())
}

/// Whether a control is the main view's, which is another at each step.
fn is_in_view(id: &Id) -> bool {
    match id {
        Id::View(_) | Id::Link(_) | Id::Fold(_) => true,
        Id::Region(region) => {
            matches!(
                region,
                Region::View
                    | Region::Conversation
                    | Region::Listed
                    | Region::Beside
                    | Region::Decisions
            )
        }
        _ => false,
    }
}

impl<F: Feed> Screen<F> {
    /// Shows the place of the state's step: the one that was kept, whose focus the toolkit is asked to give back, or a
    /// new one.
    pub(super) fn follow_step(&mut self) {
        let state = self.feed.state();
        let step = state.step();
        if step == self.here.step {
            return;
        }
        let kept = self.places.iter().position(|place| place.step == step);
        let next = match kept {
            Some(at) => self.places.swap_remove(at),
            None => Place::new(step, content_name(state)),
        };
        // One left while the focus was elsewhere, as a click in the tree does, kept none. Where the focus is in the view
        // that goes, it can't stay where it is either: it goes to the heading, and leaves the place where it was scrolled.
        let is_leaving = kept.is_some() && self.here.focus.is_some();
        let heading = is_leaving.then_some(Id::View(InView::Top));
        // The first message makes a session, which shows once it is made, and a person types on in the message field
        // meanwhile. It is the same field to them: with the focus elsewhere, their next letters would be shortcuts.
        let message = Id::View(InView::Message);
        let is_typing = kept.is_none()
            && matches!(state.view(), View::Session(_))
            && self.here.focus.as_ref() == Some(&message);
        let message = is_typing.then_some(message);
        if is_typing {
            // The heading would say it, and the focus doesn't go there.
            self.said.add(OPENED);
        }
        self.returned = next.focus.clone().or(heading).or(message);
        let left = std::mem::replace(&mut self.here, next);
        self.places.push(left);
        // Those of a history that has gone another way, or that are further than the state keeps whole.
        let steps: Vec<u64> = state.steps().collect();
        self.places.retain(|place| steps.contains(&place.step));
    }

    /// Notes where the focus is, for coming back to the place that shows.
    pub(super) fn note_focus(&mut self, id: &Id) {
        self.here.focus = is_in_view(id).then(|| id.clone());
    }
}
