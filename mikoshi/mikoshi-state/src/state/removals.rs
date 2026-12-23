//! Asking about a delete, keeping what is asked up to date, and settling one whose answer was lost.
//!
//! A doubt is in one of two places until it is settled: in the open dialog, or, once that is closed, in a notice.

use mikoshi_domain::contexts::{Context, Path};
use mikoshi_domain::error::Error;
use mikoshi_domain::id::{ContextId, ItemId};

use super::State;
use super::changes::Origin;
use super::drafts::SEEN;
use super::overlay::Overlay;
use crate::command::{Change, NoticeKey, Refusal};
use crate::dialog::{Dialog, Subject};
use crate::focus::{Focus, InDialog};
use crate::kit::load::Load;
use crate::kit::notices::Notice;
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
            self.ask(Dialog::Delete(removal));
        }
    }

    pub(super) fn begin_delete_item(&mut self) -> Result<(), Refusal> {
        let View::Item(view) = &self.view else {
            return Err(Refusal::NotThere);
        };
        let detail = view.detail.shown().ok_or(Refusal::NotThere)?;
        self.ask(Dialog::Delete(Removal::of_item(&detail.item)));
        Ok(())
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
    fn ask_again(&mut self, tells: bool) {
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
                self.ask(Dialog::Delete(removal));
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
    /// Has the dialog that sent a delete know what became of it.
    pub(super) fn follow_result(&mut self, from: Origin, result: &Result<Outcome, Trouble>) {
        if let Some(removal) = self.removal_mut().filter(|_| from == Origin::Dialog) {
            removal.see_result(result);
        }
    }

    /// Leaves a notice of the doubt in the dialog that closes, where the client has it no more.
    pub(super) fn leave_removal(&mut self) {
        let Some(removal) = self.removal() else {
            return;
        };
        let Some(doubt) = removal.doubt() else {
            return;
        };
        let change = removal.change();
        let text = format!("Deleting {}: {doubt}", removal.name());
        let to = self.where_it_is(&change);
        self.forget_removal(removal.target());
        self.notices
            .set(NoticeKey::Failed(change), Notice { text, to });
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

    fn is_of(key: &NoticeKey, target: Target) -> bool {
        matches!(key, NoticeKey::Failed(change) if Target::of(change) == Some(target))
    }

    /// Takes away what is told of a delete that is over.
    pub(super) fn forget_removal(&mut self, target: Target) {
        let keys = self.notices.iter().map(|(key, _)| key);
        let keys: Vec<NoticeKey> = keys
            .filter(|key| Self::is_of(key, target))
            .cloned()
            .collect();
        for key in &keys {
            self.notices.clear(key);
        }
    }

    /// Whether a delete of `target` is on its way.
    pub(super) fn is_deleting(&self, target: Target) -> bool {
        self.sending().and_then(Target::of) == Some(target)
    }

    /// Ends the doubt about a delete, since what was to go is gone, and shows what a delete shows. It says whether
    /// there was one. While a delete of it is on its way its own answer says that.
    pub(super) fn settle_removal(&mut self, target: Target) -> bool {
        let own = self
            .removal()
            .filter(|it| it.target() == target && it.doubt().is_some());
        let (is_own, name) = (own.is_some(), own.map(Removal::name));
        let is_told = self.notices.iter().any(|(key, _)| Self::is_of(key, target));
        if self.is_deleting(target) || !(is_own || is_told) {
            return false;
        }
        if is_own {
            self.overlay = None;
        }
        self.forget_removal(target);
        let name = name.or_else(|| self.name_of(target));
        self.tell(deleted(target, name.as_deref(), 0));
        self.deleted(target);
        true
    }

    /// Settles the doubt about the selected context, or one above it, as neither can be read any more.
    pub(super) fn settle_path(&mut self) -> bool {
        let way = self.path.shown().map_or(&[][..], Path::contexts);
        let mut way: Vec<ContextId> = way.iter().map(Context::id).collect();
        way.push(self.selected);
        way.dedup();
        // The lowest first, since one above it may still be there.
        let mut way = way.into_iter().rev();
        way.any(|id| self.settle_removal(Target::Context(id)))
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

    /// Shows what is left once something was deleted.
    pub(super) fn deleted(&mut self, target: Target) {
        match target {
            Target::Context(context) => self.context_deleted(context),
            Target::Item(item) => self.item_deleted(item),
        }
    }
}
