//! Asking about a delete, and keeping what is asked up to date.

use mikoshi_domain::chat::Session;
use mikoshi_domain::contexts::Context;
use mikoshi_domain::error::Error;
use mikoshi_domain::events::Happening;
use mikoshi_domain::id::{ContextId, ItemId, SessionId};

use super::State;
use super::changes::Origin;
use crate::command::{Change, Refusal};
use crate::dialog::{Dialog, Subject};
use crate::doubt::Aim;
use crate::drafts::SEEN;
use crate::focus::{Focus, InDialog};
use crate::kit::load::Load;
use crate::removal::{Removal, Target};
use crate::request::{Names, Pace, Request, Trouble, Wait};
use crate::view::View;

impl State {
    /// The delete that the open dialog asks about.
    pub fn removal(&self) -> Option<&Removal> {
        match self.dialog() {
            Some(Dialog::Delete(removal)) => Some(removal),
            _ => None,
        }
    }

    pub(super) fn removal_mut(&mut self) -> Option<&mut Removal> {
        match self.dialog_mut() {
            Some(Dialog::Delete(removal)) => Some(removal),
            _ => None,
        }
    }

    pub(super) fn begin_delete_context(&mut self) {
        if let Some(removal) = self.removal_of(self.selected, 0) {
            self.ask_removal(removal);
        }
    }

    pub(super) fn begin_delete_item(&mut self) -> Result<(), Refusal> {
        let View::Item(view) = &self.view else {
            return Err(Refusal::NotThere);
        };
        let detail = view.detail.shown().ok_or(Refusal::NotThere)?;
        self.ask_removal(Removal::of_item(&detail.item));
        Ok(())
    }

    /// Whether a session that the client knows can be asked about: one that is in a list, or is held.
    pub(super) fn check_begin_delete_chat(
        &self,
        context: ContextId,
        session: SessionId,
    ) -> Result<(), Refusal> {
        let known = self.known_session(context, session);
        known.ok_or(Refusal::NotThere)?;
        self.check_idle(session)
    }

    pub(super) fn begin_delete_chat(
        &mut self,
        context: ContextId,
        session: SessionId,
    ) -> Result<(), Refusal> {
        let known = self.known_session(context, session);
        let known = known.ok_or(Refusal::NotThere)?;
        let removal = Removal::of_chat(known, self.marks_of(known, true));
        self.ask_removal(removal);
        Ok(())
    }

    /// Asks about a delete, and says at once where an earlier one of the same may have been done.
    fn ask_removal(&mut self, mut removal: Removal) {
        removal.begin_unsent(self.unsent_with(removal.target()));
        let doubt = self.doubts.of(&Aim::Delete(removal.target()));
        let doubt = doubt.map(|it| it.trouble().clone());
        self.ask(Dialog::Delete(removal));
        self.set_trouble(doubt);
    }

    /// The delete of a context that can be shown by name.
    fn removal_of(&self, id: ContextId, descendants: u64) -> Option<Removal> {
        let subject = self.subject(id);
        let parent = self.parent_of(id).filter(|_| !subject.names.is_empty())?;
        Some(Removal::of_context(subject, parent, descendants))
    }

    fn parent_of(&self, id: ContextId) -> Option<ContextId> {
        let on_path = self.on_path(id).and_then(Context::parent);
        on_path.or_else(|| self.tree.parent(id))
    }

    /// The names of the contexts that lose the item, which a person can have read a moment later.
    pub(super) fn take_removal_names(&mut self, request: &Request, names: &Names) {
        let turn = self.next_turn();
        let removal = self.removal_mut();
        let Some(removal) = removal.filter(|it| it.waits_for().as_ref() == Some(request)) else {
            return;
        };
        let is_first = removal.losers().is_none();
        let is_news = removal.see_names(names);
        if is_first {
            removal.hold(turn);
        } else if is_news {
            self.ask_again(true);
        }
    }
}

/// What is asked, as others change it.
impl State {
    /// Has the open dialog say the context it is about as it is called now. While the way down to it is being read
    /// again, what is known of it may be older than what the dialog has.
    pub(super) fn follow_subject(&mut self) {
        let Some(id) = self.dialog().and_then(Dialog::subject).map(|it| it.id) else {
            return;
        };
        if self.dialog_is_over() {
            return;
        }
        if id == self.selected && !matches!(self.path, Load::Ready(_)) {
            return;
        }
        let (now, parent) = (self.subject(id), self.parent_of(id));
        if now.names.is_empty() {
            return;
        }
        if let (Some(removal), Some(parent)) = (self.removal_mut(), parent) {
            if removal.see_context(&now, parent) {
                self.ask_again(true);
            }
        } else if let Some(subject) = self.dialog_mut().and_then(Dialog::subject_mut) {
            *subject = now;
        }
    }

    /// Has the open dialog say the chat as it is called now, and that something has happened in it.
    pub(super) fn follow_chat(&mut self) {
        let target = self.removal().filter(|_| !self.dialog_is_over());
        let Some(Target::Chat(context, session)) = target.map(Removal::target) else {
            return;
        };
        let Some(now) = self.known_session(context, session).cloned() else {
            return;
        };
        let waits = self.waits_in(&now, false);
        if self.dialog_sees_chat(&now, waits) {
            self.ask_again(true);
        }
    }

    /// Has the dialog that is open say the chat as it is now, and says whether that is news.
    pub(super) fn dialog_sees_chat(&mut self, now: &Session, waits: Option<bool>) -> bool {
        let marks = self.marks_of(now, false);
        let removal = self.removal_mut();
        removal.is_some_and(|removal| removal.see_chat(now, marks, waits))
    }

    /// Has the open dialog say whether a message that wasn't sent goes too, as others move contexts and as they are read.
    pub(super) fn follow_unsent(&mut self) {
        let gone = self.removal().filter(|_| !self.dialog_is_over());
        let Some(now) = gone.map(|gone| self.unsent_with(gone.target())) else {
            return;
        };
        if self
            .removal_mut()
            .is_some_and(|removal| removal.see_unsent(now))
        {
            self.ask_again(true);
        }
    }

    /// Has the open dialog name the contexts that the item is in now.
    pub(super) fn follow_places(&mut self, item: ItemId, places: &[ContextId]) {
        let removal = self.removal_mut();
        if removal.is_some_and(|removal| removal.see_places(item, places)) {
            self.ask_again(true);
        }
    }

    /// Asks once more, since what is asked has changed: a press that is already on its way was for what it was before.
    /// The focus goes off the button, so that an Enter that is confirms nothing. A person is told, where nothing else
    /// does.
    pub(super) fn ask_again(&mut self, tells: bool) {
        let turn = self.next_turn();
        let Some(removal) = self.removal_mut() else {
            return;
        };
        removal.hold(turn);
        // What changed is an alert of its own.
        let told = removal.to_string();
        if tells {
            self.tell(told);
        }
        self.request_focus(Focus::Dialog(InDialog::Top));
    }

    pub(super) fn unseen_removal(&self) -> Option<Wait> {
        let turn = self.removal()?.held()?;
        Some(Wait {
            turn,
            request: Request::Pause(SEEN),
            pace: Pace::Now,
        })
    }

    pub(super) fn end_unseen_removal(&mut self, turn: u64) {
        if let Some(removal) = self.removal_mut() {
            removal.let_go(turn);
        }
    }

    /// Asks a delete anew with what it was refused for: the count it has to be confirmed with, or what someone else
    /// changed. Nobody is asked after closing the dialog, and while another is open it has to be a notice.
    pub(super) fn asks_anew(&mut self, change: &Change, from: Origin, trouble: &Trouble) -> bool {
        let Some(target) = Target::of(change) else {
            return false;
        };
        let count = match trouble {
            Trouble::Failed(Error::Unconfirmed { descendants }) => Some(*descendants),
            Trouble::Changed { .. } | Trouble::PlacedAnew { .. } | Trouble::ChatChanged { .. } => {
                None
            }
            _ => return false,
        };
        match (from, self.dialog().is_some()) {
            (Origin::Dialog, _) => {}
            (Origin::ClosedDialog, _) => return true,
            (_, true) => return false,
            (_, false) => {
                let removal = match (target, count) {
                    (Target::Context(id), Some(count)) => self.removal_of(id, count),
                    _ => None,
                };
                let Some(removal) = removal else {
                    return false;
                };
                self.ask_removal(removal);
                self.ask_again(false);
                return true;
            }
        }
        let below = match trouble {
            // Where the way down to it isn't known yet the question stays as it was, and so does what a delete looks for:
            // it can't be done until the way was read, and shows.
            Trouble::Changed { now } => now.parent().and_then(|parent| {
                let (id, names) = (now.id(), self.tree.names(now.id())?);
                Some((Subject { id, names }, parent))
            }),
            _ => None,
        };
        let Some(removal) = self.removal_mut() else {
            return false;
        };
        match (trouble, below, target) {
            (Trouble::Changed { .. }, Some((now, parent)), _) => {
                _ = removal.see_context(&now, parent);
            }
            (Trouble::PlacedAnew { now, names }, _, Target::Item(id)) => {
                _ = removal.see_places(id, now) || removal.see_names(names);
            }
            _ => {}
        }
        if let Some(count) = count {
            removal.see_count(count);
        } else {
            self.set_trouble(Some(trouble.clone()));
        }
        if let Some(removal) = self.removal_mut().filter(|_| count.is_none()) {
            // Why it wasn't done says what changed.
            removal.drop_news();
        }
        if let (Trouble::PlacedAnew { .. }, Target::Item(id)) = (trouble, target) {
            self.read_what_tells_of(&Happening::ItemDeleted(id));
        }
        self.ask_again(false);
        true
    }
}
