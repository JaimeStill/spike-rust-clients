//! What the state's controls are called here, and what this screen sends for them.

use super::{Command, Id, InNotice, Screen};
use crate::Feed;
use crate::tree::Contexts;
use mikoshi_state::command::{Command as Asked, Field};
use mikoshi_state::focus::{Focus, InDialog, InFilter, InHeader, InNotices, InPane, InView, Offer};
use mikoshi_state::state::State;

pub(super) fn name(state: &State, focus: &Focus) -> Option<Id> {
    Some(match focus {
        Focus::Header(control) => Id::Header(*control),
        Focus::Pane(control) => Id::Pane(*control),
        Focus::View(control) => Id::View(control.clone()),
        Focus::Dialog(control) => Id::Dialog(control.clone()),
        Focus::Notices(control) => {
            let (InNotices::Follow(key) | InNotices::Dismiss(key)) = control;
            let at = state.notices().iter().position(|(it, _)| it == key)?;
            let part = match control {
                InNotices::Follow(_) => InNotice::Follow,
                InNotices::Dismiss(_) => InNotice::Dismiss,
            };
            Id::Notice(at, part)
        }
        Focus::Elsewhere => return None,
    })
}

/// Which of the state's texts a field holds.
pub(super) fn field_of(id: &Id) -> Option<Field> {
    Some(match id {
        Id::Header(InHeader::Search) => Field::Search,
        Id::View(InView::PageNumber) => Field::Page,
        Id::View(InView::Message) => Field::Message,
        Id::View(InView::Note(call)) => Field::Note(*call),
        Id::Dialog(InDialog::Name) => Field::Name,
        Id::Dialog(InDialog::Filter(InFilter::Value(index))) => Field::Condition(*index),
        _ => return None,
    })
}

/// The contexts of `state` as the side pane's tree, named as this screen names its rows.
pub fn rows(state: &State) -> Option<Contexts<'_, Id, Command>> {
    let name = |key| Id::Pane(InPane::Row(key));
    let key = |id: &Id| match id {
        Id::Pane(InPane::Row(key)) => Some(*key),
        _ => None,
    };
    Contexts::new(state, (name, key), offered)
}

/// Whether a control of the view stands below the conversation.
pub(super) fn is_below(id: &Id) -> bool {
    matches!(id, Id::View(InView::Message | InView::Send | InView::Stop))
}

pub(super) fn offered(offer: Offer) -> Command {
    Command::Mikoshi(Box::new(offer))
}

pub(super) fn asked(command: Asked) -> Command {
    offered(Ok(command))
}

impl<F: Feed> Screen<F> {
    /// The controls of a region that stand there now, in order, but for rows.
    pub(super) fn ids(&self, is_it: impl Fn(&Id) -> bool) -> Vec<Id> {
        let order = self.feed.state().order().into_iter();
        let ids = order.filter_map(|focus| name(self.feed.state(), &focus));
        ids.filter(|id| !matches!(id, Id::Pane(InPane::Row(_))) && is_it(id))
            .collect()
    }
}
