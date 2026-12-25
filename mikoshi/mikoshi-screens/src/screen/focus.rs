//! What the toolkit, which owns the focus, needs to keep it, and what a control does as the focus lands on it.

use super::names::{field_of, name};
use super::{Command, Id, Region, Screen};
use crate::Feed;
use mikoshi_state::command::{Command as Asked, Field};
use mikoshi_state::focus::{Focus, InDialog, InFilter, InHeader, InNotices, InPane, InView};
use mikoshi_state::tree::TreeId;
use mikoshi_state::view::View;
use native_interface::node_id;
use native_view::Page;

/// Where the focus goes from a control once it is gone or covered, in order. A row goes to its tree's current
/// one, and from the pane that is closed to the button that closed it; what acts on an answer to the message
/// being written, which comes next; what decides on a call to the calls, else to the conversation they were in; what reads all of a text to the text; what starts an ingest again to its stages, and those to the button that opens them; what is
/// done with a message that wasn't sent to that message, else to all of them; a notice to the list, else to the bell; and everything else to the heading of the
/// dialog or the view it was in.
fn fallbacks(id: &Id) -> Vec<Id> {
    let mut hints = match id {
        Id::Pane(InPane::Row(_)) => {
            vec![Id::Region(Region::Contexts), Id::Header(InHeader::Contexts)]
        }
        Id::Pane(_) => vec![Id::Header(InHeader::Contexts)],
        Id::Dialog(InDialog::Row(_)) => vec![Id::Region(Region::Targets)],
        Id::View(InView::Send | InView::Stop) => vec![Id::View(InView::Message)],
        // A second Enter is to do nothing: not to choose on another call, nor to send what is written in the message.
        Id::View(
            InView::Verdict(_)
            | InView::Always(_)
            | InView::Note(_)
            | InView::Undecided
            | InView::Decide,
        )
        | Id::Region(Region::Decisions) => vec![
            Id::Region(Region::Decisions),
            Id::Region(Region::Conversation),
        ],
        // A second press on the same key is to do nothing: not on what is done with the message beside this one, nor on
        // the one that is being written.
        Id::View(InView::Unsent(id, _)) => {
            vec![Id::Region(Region::Unsent(*id)), Id::Region(Region::Beside)]
        }
        // What was done with a file's row leaves the rest of the list to go on with.
        Id::Dialog(InDialog::Pause(id)) => vec![
            Id::Dialog(InDialog::Cancel(*id)),
            Id::Dialog(InDialog::Choose),
        ],
        Id::Dialog(
            InDialog::Cancel(_)
            | InDialog::Uploaded(_)
            | InDialog::LeaveOut(_)
            | InDialog::LeaveAllOut
            | InDialog::ClearRefused
            | InDialog::MoreFiles
            | InDialog::MoreUploads
            | InDialog::Confirm,
        ) => vec![Id::Dialog(InDialog::Choose)],
        // In its place, once an answer is saved, or what it was saved as is gone.
        Id::Dialog(InDialog::AnswerName(seq)) => vec![Id::Dialog(InDialog::Answer(*seq))],
        Id::Dialog(InDialog::SavedAs(seq)) => vec![Id::Dialog(InDialog::AnswerName(*seq))],
        // Once all of the text is there, which was asked for by it.
        Id::View(InView::Fetch | InView::FetchBelow) => vec![Id::Region(Region::Conversation)],
        // As the ingest starts again, how it goes opens there. A second press on the same key is to do nothing: not to hide it.
        Id::View(InView::Retry) => vec![Id::Region(Region::Stages), Id::View(InView::Stages)],
        // They close by themselves as it completes, and the button that opens them stays.
        Id::Region(Region::Stages) => vec![Id::View(InView::Stages)],
        // To itself first, which is another once it does the other of the two.
        Id::View(InView::Stages) => vec![id.clone()],
        // To itself first, which is another once what it takes away says something else.
        Id::Notice(_) => vec![
            id.clone(),
            Id::Region(Region::Notices),
            Id::Header(InHeader::Notices),
        ],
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

/// Which field of the open dialog the person fills in, and which they have left.
///
/// What a field then says takes room, so it waits while the pointer's button is down: a press on something else is what
/// left the field, and that must still be under the pointer as it ends.
#[derive(Default)]
pub(super) struct Filling {
    at: Option<Field>,
    left: Option<Field>,
    is_pressing: bool,
}

impl Filling {
    /// Takes whether the pointer's button is down.
    pub(super) fn press(&mut self, is_pressing: bool) {
        self.is_pressing = is_pressing;
    }

    /// Takes where the focus has gone, and says whether that left a field.
    fn go_to(&mut self, field: Option<Field>) -> bool {
        let before = std::mem::replace(&mut self.at, field);
        let left = before.filter(|before| field != Some(*before));
        self.left = left.or(self.left);
        left.is_some()
    }

    /// The field that was left, once, when nothing is pressed.
    fn take_left(&mut self) -> Option<Field> {
        self.left.take_if(|_| !self.is_pressing)
    }
}

impl<F: Feed> Screen<F> {
    /// Has the field that was left say what is wrong with it, once nothing is pressed.
    pub(super) fn say_of_left(&mut self) {
        if let Some(left) = self.filling.take_left() {
            // The dialog may have closed since, or hold still while it sends: then there is nothing to say of it.
            let _ = self.feed.run(Asked::Leave(left));
            self.settle();
        }
    }

    /// Declares what the toolkit, which owns the focus, needs to keep it: the layers that open over the page and
    /// what each focuses first; that the view's controls are new ones at each visit, a dialog's in each dialog, and
    /// what takes a notice away once that says something else, as what opens and closes the stages;
    /// where the focus goes from a control that is gone; and what a control does as the focus lands on it.
    pub(super) fn declare_focus<'a>(&'a self, page: &mut Page<'a, Id, Command>) {
        let state = self.feed.state();
        page.generation(Id::Region(Region::View), state.visits());
        page.generation(Id::Region(Region::Dialog), state.dialogs());
        if let View::Item(view) = state.view() {
            // They open and close by themselves too, and a press on Hide isn't for the Show that took its place.
            page.generation(Id::View(InView::Stages), view.shows_stages().into());
        }
        if state.shows_notices() {
            for (key, notice) in state.notices().iter() {
                // What a notice says now isn't taken away by a press for what it said before, which nobody has read. Its
                // link leads where it did, so that is the same one.
                let dismiss = Id::Notice(InNotices::Dismiss(key.clone()));
                page.generation(dismiss, node_id(&notice.text).0);
            }
        }
        if state.has_drawer() && state.shows_contexts() {
            let tree = Id::Region(Region::Contexts);
            page.layer(Id::Region(Region::Pane), 0, Some(tree));
        }
        let first = state.first_control().and_then(|first| name(&first));
        if state.dialog().is_some() {
            // Each dialog is a layer of its own, even where it takes another's place.
            page.layer(Id::Region(Region::Dialog), state.dialogs(), first);
        } else if state.shows_notices() {
            // The list stays the same layer while notices come and go, and each of those that stay keeps its controls.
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
        let [stop, message] = [InView::Stop, InView::Message].map(Id::View);
        if self.here.focus.as_ref() == Some(&stop)
            && *id == message
            && self
                .feed
                .state()
                .control(&Focus::View(InView::Stop))
                .is_none()
        {
            // It fell there as the answer ended, and an Enter that is on its way was for Stop: it isn't to send the draft.
            let _ = self.feed.run(Asked::HoldDraft);
            self.settle();
        }
        let has_left = self.filling.go_to(filled_in(id));
        self.say_of_left();
        self.note_focus(id);
        if let Id::Event(number) = id {
            self.events.note(*number);
        }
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
        row.is_some() || has_left || field_of(id).is_some()
    }
}
