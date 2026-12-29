//! What the toolkit, which owns the focus, needs to keep it, and what a control does as the focus lands on it.

use super::actions::{instead_of, is_action};
use super::header;
use super::names::{field_of, name};
use super::{Command, Id, Region, Screen};
use crate::Feed;
use mikoshi_state::area::Area;
use mikoshi_state::command::{Command as Asked, Field};
use mikoshi_state::focus::{InDetails, InDialog, InFilter, InHeader, InPane, InView};
use mikoshi_state::tree::TreeId;
use native_components::InPlayer;
use native_view::{Page, Pressing};
use std::time::Duration;

/// Where the focus goes from a control once it is gone or covered, in order. A row goes to its tree's current
/// one, and from the pane that is closed to the button that closed it; what acts on an answer to the message
/// being written, which comes next; what decides on a call to the calls, else to the conversation they were in; what reads all of
/// a text to the text; what starts an ingest again to its stages, and those to the button that opens them; what is done with a
/// message that wasn't sent to that message, else to all of them; a notice to the list, else to the bell; and everything else
/// to the heading of the dialog or the view it was in.
fn fallbacks(id: &Id) -> Vec<Id> {
    let mut hints = match id {
        Id::Pane(InPane::Row(_)) => {
            vec![Id::Region(Region::Contexts), Id::Header(InHeader::Contexts)]
        }
        // The list of chats goes from beside the view into it as the window gets narrow, and back as it gets wide.
        Id::Pane(InPane::Chat(id)) => vec![
            Id::View(InView::Session(*id)),
            Id::Pane(InPane::NewChat),
            Id::Area(Area::Chats),
        ],
        Id::Pane(InPane::MoreChats) => vec![
            Id::View(InView::Older),
            Id::Pane(InPane::NewChat),
            Id::View(InView::NewChat),
            Id::Area(Area::Chats),
        ],
        Id::View(InView::Older) => vec![Id::Pane(InPane::MoreChats)],
        Id::Pane(InPane::FindChat | InPane::ClearChats | InPane::LookInAll) => {
            vec![Id::Pane(InPane::FindChat), Id::View(InView::FindChat)]
        }
        Id::View(InView::FindChat | InView::ClearChats | InView::LookInAll) => {
            vec![Id::View(InView::FindChat), Id::Pane(InPane::FindChat)]
        }
        Id::Pane(InPane::ChatsWithin | InPane::ChatsOfAll) => {
            vec![Id::Pane(InPane::ChatsWithin), Id::View(InView::ChatsWithin)]
        }
        Id::View(InView::ChatsWithin | InView::ChatsOfAll) => {
            vec![Id::View(InView::ChatsWithin), Id::Pane(InPane::ChatsWithin)]
        }
        Id::Pane(InPane::NewChat) => vec![
            Id::View(InView::NewChat),
            Id::Pane(InPane::NewChat),
            Id::Area(Area::Chats),
        ],
        Id::View(InView::Session(id)) => vec![
            Id::Pane(InPane::Chat(*id)),
            Id::Pane(InPane::NewChat),
            Id::View(InView::NewChat),
        ],
        Id::View(InView::NewChat) => vec![Id::Pane(InPane::NewChat)],
        Id::Area(_) => vec![Id::Header(InHeader::Home)],
        Id::Pane(_) => vec![Id::Header(InHeader::Contexts)],
        Id::Dialog(InDialog::Row(_)) => vec![Id::Region(Region::Targets)],
        Id::View(InView::Send | InView::Stop) => vec![Id::View(InView::Message)],
        // The room for the reason stands where the button was that makes it.
        Id::View(InView::AddNote(call)) => vec![
            Id::View(InView::Note(*call)),
            Id::Region(Region::Decisions),
            Id::Region(Region::Conversation),
        ],
        // A second Enter is to do nothing: not to choose on another call, nor to send what is written in the message.
        Id::View(
            InView::Always(_)
            | InView::Note(_)
            | InView::Approve(_)
            | InView::Deny(_)
            | InView::Undecided,
        )
        | Id::Region(Region::Decisions | Region::Ask(_) | Region::NextCall) => vec![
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
        id if is_action(id) => instead_of(id),
        Id::Header(_) | Id::HeaderMenu | Id::ShowSearch | Id::EndSearch => header::instead_of(id),
        // The bar has its place once the recording is here.
        Id::View(InView::Play) => vec![Id::Player(InPlayer::Play)],
        // How loud it is goes where the window has no room for it.
        Id::Player(_) => vec![Id::Player(InPlayer::Play), Id::View(InView::Play)],
        // The page is drawn again.
        Id::View(InView::TryPage) => vec![Id::Region(Region::Pages)],
        // As the ingest starts again, the line beside it says so. A second press on the same key is to do nothing.
        Id::View(InView::Why | InView::Retry) => {
            vec![Id::Region(Region::Unwhole), Id::View(InView::Details)]
        }
        // It goes as the ingest is complete, and the button that has more of it stays.
        Id::Region(Region::Unwhole) => vec![Id::View(InView::Details)],
        // They close as the window gives them more room or less, and as a person closes them.
        Id::Details(_) | Id::Region(Region::Panel) => vec![Id::View(InView::Details)],
        Id::Notice(_) => vec![Id::Region(Region::Notices), Id::Header(InHeader::Notices)],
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
/// What a field then says takes room, so it waits for the end of a [press](Pressing): one on something else is what left the
/// field, and that must still be under the pointer.
#[derive(Default)]
pub(super) struct Filling {
    at: Option<Field>,
    left: Option<Field>,
}

impl Filling {
    /// Takes where the focus has gone, and says whether that left a field.
    fn go_to(&mut self, field: Option<Field>) -> bool {
        let before = std::mem::replace(&mut self.at, field);
        let left = before.filter(|before| field != Some(*before));
        self.left = left.or(self.left);
        left.is_some()
    }

    /// The field that was left, once, when nothing is pressed.
    fn take_left(&mut self, pressing: Pressing) -> Option<Field> {
        self.left.take_if(|_| !pressing.is_on())
    }

    /// In how long that is to be asked again.
    pub(super) fn says_in(&self, pressing: Pressing) -> Option<Duration> {
        self.left.and_then(|_| pressing.left())
    }
}

impl<F: Feed> Screen<F> {
    /// Has the field that was left say what is wrong with it, once nothing is pressed.
    pub(super) fn say_of_left(&mut self) {
        if let Some(left) = self.filling.take_left(self.pressing) {
            // The dialog may have closed since, or hold still while it sends: then there is nothing to say of it.
            let _ = self.feed.run(Asked::Leave(left));
            self.settle();
        }
    }

    /// Declares what the toolkit, which owns the focus, needs to keep it: the layers that open over the page and
    /// what each focuses first; that the view's controls are new ones at each visit, and a dialog's in each dialog;
    /// where the focus goes from a control that is gone; and what a control does as the focus lands on it.
    pub(super) fn declare_focus<'a>(&'a self, page: &mut Page<'a, Id, Command>) {
        let state = self.feed.state();
        page.generation(Id::Region(Region::View), state.visits());
        page.generation(Id::Region(Region::Dialog), state.dialogs());
        if state.has_details_over() {
            let tabs = Id::Details(InDetails::Tabs);
            page.layer(Id::Region(Region::Details), 0, Some(tabs));
        } else if state.shows_details() {
            // Whoever came by the line that says what is wrong with the file goes back to that.
            page.give_back(Id::Region(Region::Details));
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
        page.alternate([Id::View(InView::Send), Id::View(InView::Stop)]);
        // The ground beside the drawer comes over the button that opens it, where the second press of a double click lands.
        page.alternate([Id::View(InView::Details), Id::Region(Region::Ground)]);
        page.fallback = Some(fallbacks);
        page.on_focus = Some(|id, from| Some(Command::Focused(id.clone(), from.cloned())));
    }

    /// What a control does as the focus lands on it, or falls there from what is gone.
    pub(super) fn focused(&mut self, id: &Id, from: Option<&Id>) {
        let number = Id::View(InView::PageNumber);
        if self.here.focus.as_ref() == Some(&number) && *id != number {
            // What was typed there holds once it is left, as in the web client. Where there is nothing to show, nothing
            // is told: the person asked for something else.
            let _ = self.feed.run(Asked::ShowTypedPage);
            self.settle();
        }
        if self.here.focus == Some(Id::PageNumber) && *id != Id::PageNumber {
            // The same.
            self.leave_page_number();
        }
        if from == Some(&Id::View(InView::Stop)) && *id == Id::View(InView::Message) {
            // It fell there as the answer ended, and an Enter that is on its way was for Stop: it isn't to send the draft.
            let _ = self.feed.run(Asked::HoldDraft);
            self.settle();
        }
        self.filling.go_to(filled_in(id));
        self.say_of_left();
        self.note_focus(id);
        self.note_action(id, from);
        self.note_search(id);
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
    }
}
