//! The chat that is open beside the view, where the window's layout has room for one: with a place of its own in the
//! history, its own reads, and its own words. At most one chat is open: beside the view, or as the view.

use mikoshi_domain::id::ContextId;

use super::State;
use crate::focus::{Focus, InView};
use crate::location::Location;
use crate::view::{SessionView, View};

/// A chat that is open beside the view. Its context is its own: the one that is selected may be another.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Beside {
    pub(super) context: ContextId,
    pub(super) view: SessionView,
    /// Whether a person went to it last, and not to the view: it is what shows where there is room for one of the two.
    pub(super) is_last: bool,
}

impl Beside {
    pub(super) fn location(&self) -> Location {
        let SessionView { session, agent } = self.view;
        Location::Session {
            context: self.context,
            session,
            agent,
        }
    }
}

impl State {
    /// The place of the chat that shows beside the view.
    pub fn beside(&self) -> Option<Location> {
        self.beside_shown().map(|it| it.location())
    }

    pub(super) fn beside_shown(&self) -> Option<Beside> {
        self.beside.filter(|it| self.has_beside || it.is_last)
    }

    /// Whether the view shows, or the chat has all the room there is.
    pub(crate) fn shows_view(&self) -> bool {
        self.has_beside || self.beside.is_none_or(|it| !it.is_last)
    }

    /// The one chat that shows, wherever it stands, and its context: whoever asks which chat a person sees asks here.
    pub(crate) fn talk(&self) -> Option<(ContextId, SessionView)> {
        if let Some(beside) = self.beside_shown() {
            return Some((beside.context, beside.view));
        }
        match self.view {
            View::Session(view) => Some((self.selected, view)),
            _ => None,
        }
    }

    /// A control of the chat or the composer that shows, where that stands.
    pub(super) fn in_chat(&self, control: InView) -> Focus {
        match self.beside_shown() {
            Some(_) => Focus::Beside(control),
            None => Focus::View(control),
        }
    }

    /// Whether `location` opens beside the view and not in its place.
    pub(super) fn opens_beside(&self, location: &Location) -> bool {
        self.has_beside && matches!(location, Location::Session { .. })
    }

    /// Goes to a chat beside the view, as a new step of the history. The view stays as it is,
    /// and the focus goes to the chat, which the person asked for.
    pub(super) fn lead_beside(&mut self, location: Location) {
        if self.beside() != Some(location.clone()) {
            self.leave_step();
        }
        let Location::Session {
            context,
            session,
            agent,
        } = location
        else {
            return;
        };
        self.show_beside(Some(Beside {
            context,
            view: SessionView { session, agent },
            is_last: true,
        }));
        self.request_focus(Focus::Beside(InView::Top));
    }

    /// Shows this chat beside the view. One that shows there already is left alone.
    pub(super) fn show_beside(&mut self, to: Option<Beside>) {
        let place = |it: Option<Beside>| it.map(|it| it.location());
        if place(self.beside) == place(to) {
            self.beside = to;
            return;
        }
        self.leave_doubt();
        self.beside = to;
        self.drafts.forget_discarded();
        self.open_chat();
    }

    /// Has a chat stand beside the view from now on, or in its place. It says that nothing else is open: what shows of a
    /// chat stays with the person, and nothing of it is let go of.
    pub(super) fn fit_beside(&mut self, has_beside: bool) {
        if has_beside == self.has_beside {
            return;
        }
        if has_beside {
            self.has_beside = true;
            if let View::Session(view) = self.view {
                self.beside = Some(Beside {
                    context: self.selected,
                    view,
                    is_last: true,
                });
                self.view = View::at(Location::Context(self.selected));
                self.visits += 1;
                self.step = self.visits;
            } else {
                self.open_chat();
            }
        } else {
            if self.beside.is_some_and(|it| !it.is_last) {
                self.leave_doubt();
            }
            self.has_beside = false;
        }
    }
}
