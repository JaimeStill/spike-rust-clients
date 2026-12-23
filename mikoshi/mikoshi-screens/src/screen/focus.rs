//! What the toolkit, which owns the focus, needs to keep it, and what a control does as the focus lands on it.

use super::names::{field_of, name};
use super::{Command, Id, Region, Screen};
use crate::Feed;
use mikoshi_state::command::{Command as Asked, Field};
use mikoshi_state::focus::{InDialog, InFilter, InHeader, InPane, InView};
use mikoshi_state::tree::TreeId;
use native_toolkit::Page;

/// Where the focus goes from a control once it is gone or covered, in order. A row goes to its tree's current
/// one, and from the pane that is closed to the button that closed it; what acts on a call or an answer to the message
/// being written, which comes next; what reads all of a text to the text; a notice to the list, else to the bell; and everything else to the heading of the
/// dialog or the view it was in.
fn fallbacks(id: &Id) -> Vec<Id> {
    let mut hints = match id {
        Id::Pane(InPane::Row(_)) => {
            vec![Id::Region(Region::Contexts), Id::Header(InHeader::Contexts)]
        }
        Id::Pane(_) => vec![Id::Header(InHeader::Contexts)],
        Id::Dialog(InDialog::Row(_)) => vec![Id::Region(Region::Targets)],
        Id::View(
            InView::Send
            | InView::Stop
            | InView::Verdict(_)
            | InView::Always(_)
            | InView::Note(_)
            | InView::Decide,
        ) => vec![Id::View(InView::Message)],
        // Once all of the text is there, which was asked for by it.
        Id::View(InView::Fetch | InView::FetchBelow) => vec![Id::Region(Region::Conversation)],
        Id::Notice(..) => vec![Id::Region(Region::Notices), Id::Header(InHeader::Notices)],
        _ => Vec::new(),
    };
    hints.push(match id {
        Id::Dialog(_) => Id::Dialog(InDialog::Top),
        _ => Id::View(InView::Top),
    });
    hints
}

/// The field of a dialog that a control fills in: a condition's words are its value as much as what is typed.
fn filled_in(id: &Id) -> Option<Field> {
    match id {
        Id::Dialog(InDialog::Filter(InFilter::Word(index, _))) => Some(Field::Condition(*index)),
        Id::Dialog(_) => field_of(id),
        _ => None,
    }
}

impl<F: Feed> Screen<F> {
    /// Declares what the toolkit, which owns the focus, needs to keep it: the layers that open over the page and
    /// what each focuses first; that the view's controls are new ones at each visit, a dialog's in each dialog, and
    /// the notices' whenever they change, as the web makes them anew; where the focus goes from a control that is
    /// gone; and what a control does as the focus lands on it.
    pub(super) fn declare_focus<'a>(&'a self, page: &mut Page<'a, Id, Command>) {
        let state = self.feed.state();
        page.generation(Id::Region(Region::View), state.visits());
        page.generation(Id::Region(Region::Dialog), state.dialogs());
        page.generation(Id::Region(Region::Notices), state.notices().version());
        if state.has_drawer() && state.shows_contexts() {
            let tree = Id::Region(Region::Contexts);
            page.layer(Id::Region(Region::Pane), 0, Some(tree));
        }
        let first = state.first_control().and_then(|first| name(state, &first));
        if state.dialog().is_some() {
            // Each dialog is a layer of its own, even where it takes another's place.
            page.layer(Id::Region(Region::Dialog), state.dialogs(), first);
        } else if state.shows_notices() {
            // The list stays the same layer while notices come and go, though its controls are new ones then.
            page.layer(Id::Region(Region::Notices), 0, first);
        }
        page.fallback = Some(fallbacks);
        page.on_focus = Some(|id| Some(Command::Focused(id.clone())));
    }

    /// What a control does as the focus lands on it. Returns whether something looks otherwise for it.
    pub(super) fn focused(&mut self, id: &Id) -> bool {
        let number = Id::View(InView::PageNumber);
        if self.here.focus.as_ref() == Some(&number) && *id != number {
            // What was typed there holds once it is left, as in the web client. Where there is nothing to show, nothing
            // is told: the person asked for something else.
            let _ = self.feed.run(Asked::ShowTypedPage);
            self.settle();
        }
        let field = filled_in(id);
        let left = self.filling.take().filter(|left| field != Some(*left));
        if let Some(left) = left {
            // The dialog may have closed since, or hold still while it sends: then there is nothing to say of it.
            let _ = self.feed.run(Asked::Leave(left));
            self.settle();
        }
        self.filling = field;
        self.note_focus(id);
        let row = match id {
            Id::Pane(InPane::Row(key)) => Some((TreeId::Side, *key)),
            Id::Dialog(InDialog::Row(key)) => Some((TreeId::Target, *key)),
            _ => None,
        };
        if let Some((tree, key)) = row {
            // It is the tree's current row now; nothing is refused, so nothing is told.
            let _ = self.feed.run(Asked::GoToRow(tree, key));
            self.settle();
        }
        if field_of(id).is_some() {
            // Text is selected there now, and nowhere else.
            self.here.transcript.deselect();
        }
        row.is_some() || left.is_some() || field_of(id).is_some()
    }
}
