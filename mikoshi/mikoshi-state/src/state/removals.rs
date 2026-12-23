//! Asking about a delete, keeping what is asked up to date, and settling one whose answer was lost.
//!
//! What isn't known of one is [`Doubts`](crate::doubt::Doubts)' alone; this says when it learns something.

use mikoshi_domain::contexts::{Context, Path};
use mikoshi_domain::error::Error;
use mikoshi_domain::id::{ContextId, ItemId};

use super::State;
use super::changes::Origin;
use super::drafts::SEEN;
use super::overlay::Overlay;
use crate::command::{Change, NoticeKey, Refusal};
use crate::dialog::{Dialog, Subject};
use crate::doubt::Doubt;
use crate::focus::{Focus, InDialog};
use crate::kit::load::Load;
use crate::location::Location;
use crate::removal::{Removal, Target, deleted};
use crate::request::{Names, Outcome, Pace, Request, Trouble, Wait};
use crate::view::View;

impl State {
    /// The delete that the open dialog asks about.
    pub fn removal(&self) -> Option<&Removal> {
        match self.dialog() {
            Some(Dialog::Delete(removal)) => Some(removal),
            _ => None,
        }
    }

    fn removal_mut(&mut self) -> Option<&mut Removal> {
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

    /// Asks about a delete, and says at once where an earlier one of the same may have been done.
    fn ask_removal(&mut self, mut removal: Removal) {
        if let Some(id) = removal.subject().map(|it| it.id) {
            removal.see_unsent(self.unsent_in(id));
        }
        let doubt = self.doubts.of(removal.target());
        let doubt = doubt.map(|it| it.trouble().clone());
        self.ask(Dialog::Delete(removal));
        if let Some(Overlay::Dialog(_, shown)) = &mut self.overlay {
            *shown = doubt;
        }
    }

    /// The delete of a context that can be shown by name.
    fn removal_of(&self, id: ContextId, descendants: u64) -> Option<Removal> {
        let subject = self.subject(id);
        let parent = self.parent_of(id).filter(|_| !subject.names.is_empty())?;
        Some(Removal::of_context(subject, parent, descendants))
    }

    fn parent_of(&self, id: ContextId) -> Option<ContextId> {
        let path = self.path.shown().map_or(&[][..], Path::contexts);
        let on_path = path.iter().find(|it| it.id() == id);
        let on_path = on_path.and_then(Context::parent);
        on_path.or_else(|| self.tree.parent(id))
    }

    /// The names of the contexts that lose the item, which a person can have read a moment later.
    pub(super) fn take_removal_names(&mut self, request: &Request, names: &Names) {
        let turn = self.next_turn();
        let removal = self.removal_mut();
        if let Some(removal) = removal.filter(|it| it.waits_for().as_ref() == Some(request)) {
            removal.take_names(names.clone());
            removal.hold(turn);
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

    /// Has the open dialog say whether a message that wasn't sent goes too, as others move contexts and as they are read.
    pub(super) fn follow_unsent(&mut self) {
        let gone = self.removal().and_then(Removal::subject);
        let Some(now) = gone.map(|gone| self.unsent_in(gone.id)) else {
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
        let told = removal.to_string();
        if tells {
            self.tell(format!("What is to be deleted has changed. {told}"));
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
            Trouble::Changed { .. } | Trouble::PlacedAnew { .. } => None,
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
            Trouble::Changed { now } => now.parent().map(|parent| {
                let names = self.tree.names(now.id());
                let names = names.unwrap_or_else(|| vec![now.name().to_string()]);
                let id = now.id();
                (Subject { id, names }, parent)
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
            (Trouble::PlacedAnew { now }, _, Target::Item(id)) => {
                _ = removal.see_places(id, now);
            }
            _ => {}
        }
        if let Some(count) = count {
            removal.see_count(count);
        } else if let Some(Overlay::Dialog(_, shown)) = &mut self.overlay {
            *shown = Some(trouble.clone());
        }
        if matches!(trouble, Trouble::PlacedAnew { .. }) {
            self.view.read_again();
        }
        self.ask_again(false);
        true
    }
}

/// A delete whose answer was lost.
impl State {
    /// Keeps what became of a delete: that nobody knows, or else that somebody does by now.
    pub(super) fn learn_of(
        &mut self,
        (change, target): (&Change, Target),
        name: Option<&str>,
        result: &Result<Outcome, Trouble>,
    ) {
        self.forget_removal(target);
        if let Err(trouble) = result
            && trouble.may_be_done()
        {
            let to = self.where_it_is(change);
            let name = name.map(str::to_owned);
            let doubt = Doubt::of((change, target), name, trouble, to);
            self.doubts.put(doubt);
        }
    }

    /// Where what a delete is of is seen.
    pub(super) fn where_it_is(&self, change: &Change) -> Location {
        match Target::of(change) {
            Some(Target::Item(item)) => Location::Item {
                context: self.selected,
                item,
            },
            Some(Target::Context(context)) => Location::Context(context),
            None => Location::Context(self.selected),
        }
    }

    /// Takes away all that is told of an earlier delete of `target`, whatever became of that.
    fn forget_removal(&mut self, target: Target) {
        self.doubts.end(target);
        let is_its = |key: &NoticeKey| matches!(key, NoticeKey::Failed(change) if Target::of(change) == Some(target));
        let keys = self.notices.iter().map(|(key, _)| key);
        let keys: Vec<NoticeKey> = keys.filter(|key| is_its(key)).cloned().collect();
        for key in &keys {
            self.notices.clear(key);
        }
    }

    /// Whether a delete of `target` is on its way.
    pub(super) fn is_deleting(&self, target: Target) -> bool {
        self.sending().and_then(Target::of) == Some(target)
    }

    /// Ends the doubt about a delete, since what was to go is known to be gone, and shows what a delete shows. It says
    /// whether there was one. While a delete of it is on its way its own answer says that.
    pub(super) fn settle_removal(&mut self, target: Target) -> bool {
        if self.is_deleting(target) {
            return false;
        }
        let Some(doubt) = self.doubts.end(target) else {
            return false;
        };
        let name = self.name_of(target);
        let name = name.as_deref().or(doubt.name());
        self.tell(deleted(target, name, 0));
        self.show_deleted(target);
        true
    }

    /// Learns that the selected context can't be found. One above it that is in doubt may be gone too, and may be there,
    /// so each is looked for; and every one in doubt, where the way down to the selected one was never read. It says
    /// whether that settled what shows.
    pub(super) fn selected_is_gone(&mut self) -> bool {
        if self.settle_removal(Target::Context(self.selected)) {
            return true;
        }
        let way = self.path.shown().map_or(&[][..], Path::contexts);
        let (tree, selected) = (&self.tree, self.selected);
        let is_known = !way.is_empty() || tree.parent(selected).is_some();
        self.doubts.look_for(|id| {
            id != selected
                && (!is_known || way.iter().any(|it| it.id() == id) || tree.is_below(selected, id))
        });
        false
    }

    /// Takes the answer to a look for a context in doubt.
    pub(super) fn take_look(&mut self, id: ContextId, path: &Result<Path, Error>) {
        if self.doubts.looked(id) && path.as_ref().is_err_and(Error::is_gone) {
            self.settle_removal(Target::Context(id));
        }
    }

    /// What a delete is of, by name, where that is known.
    pub(super) fn name_of(&self, target: Target) -> Option<String> {
        if let Some(removal) = self.removal().filter(|it| it.target() == target) {
            return Some(removal.name());
        }
        match (target, &self.view) {
            (Target::Context(id), _) => {
                let subject = self.subject(id);
                (!subject.names.is_empty()).then(|| subject.to_string())
            }
            (Target::Item(id), View::Item(view)) if view.id == id => {
                view.detail.shown().map(|detail| detail.item.name.clone())
            }
            (Target::Item(_), _) => None,
        }
    }

    /// Shows what is left once something is gone, and asks of it no more.
    pub(super) fn show_deleted(&mut self, target: Target) {
        if self.removal().is_some_and(|it| it.target() == target) {
            self.close();
        }
        self.forget_removal(target);
        match target {
            Target::Context(context) => self.context_deleted(context),
            Target::Item(item) => self.item_deleted(item),
        }
    }
}
