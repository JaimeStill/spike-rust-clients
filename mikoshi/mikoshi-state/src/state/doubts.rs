//! What becomes known of a change whose answer was lost, and of something that is gone.
//!
//! What isn't known is [`Doubts`](crate::doubt::Doubts)' alone. This tells it what is read and heard, and shows what comes
//! of that.

use mikoshi_domain::contexts::{Context, Path};
use mikoshi_domain::error::Error;
use mikoshi_domain::id::ContextId;

use super::State;
use super::changes::{Origin, Sending};
use crate::command::{Change, Command, NoticeKey};
use crate::dialog::{Dialog, Subject};
use crate::doubt::{Aim, Doubt, Seen};
use crate::location::Location;
use crate::removal::{Target, deleted};
use crate::request::{Outcome, Trouble};
use crate::view::View;

impl State {
    /// Keeps what became of a change: that nobody knows, or else that somebody does by now.
    pub(super) fn learn_of(&mut self, sending: &Sending, result: &Result<Outcome, Trouble>) {
        let change = sending.change();
        let Some(aim) = Aim::of(change) else {
            return;
        };
        self.forget_doubt(&aim);
        if let Err(trouble) = result
            && trouble.may_be_done()
        {
            let to = self.where_it_is(change);
            let name = sending.name().map(str::to_owned);
            let before = sending.before().cloned();
            let doubt = Doubt::of((aim, change), name, before, trouble, to);
            self.doubts.put(doubt.undoing(sending.is_undo()));
        }
    }

    /// Where what a change is about is seen.
    pub(super) fn where_it_is(&self, change: &Change) -> Location {
        match change {
            Change::CreateContext(new) => Location::Context(new.parent),
            Change::RenameContext(id, _)
            | Change::MoveContext(id, _)
            | Change::DeleteContext { context: id, .. } => Location::Context(*id),
            Change::DeleteItem(item) | Change::RetryIngest(item) => Location::Item {
                context: self.selected,
                item: *item,
            },
            Change::RenameSession(context, session, _)
            | Change::DeleteSession(context, session)
            | Change::SaveAnswer {
                context, session, ..
            } => Location::Session {
                context: *context,
                session: *session,
                agent: None,
            },
            Change::AddRule(context, _) | Change::RemoveRule(context, _) => {
                Location::Context(*context)
            }
        }
    }

    /// Takes away all that is told of an earlier change with this aim, whatever became of that.
    fn forget_doubt(&mut self, aim: &Aim) {
        self.doubts.end(aim);
        let is_its = |key: &NoticeKey| matches!(key, NoticeKey::Failed(change) if Aim::of(change).as_ref() == Some(aim));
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

    /// Takes in that something is gone, from whatever says it first: an event, a read, or the answer to this client's own
    /// delete. This alone decides what shows then. It says whether that is what is left of what showed.
    ///
    /// Where this client is deleting it, what is left shows at once, and the answer says whose delete it was. Where an
    /// earlier delete of it is in doubt, that is known now. Where neither is so, a dialog about it says that it is gone, and
    /// what shows stays.
    pub(super) fn is_gone_now(&mut self, target: Target) -> bool {
        if let Target::Item(item) = target {
            self.forget_saved_answer(item);
        }
        if self.is_deleting(target) {
            if let Some(was_in) = self.sent_is_gone() {
                self.show_deleted(target, was_in);
            }
            return true;
        }
        let Some(doubt) = self.doubts.end(&Aim::Delete(target)) else {
            self.dialog_is_of_gone(target);
            return false;
        };
        let name = doubt.change().and_then(|it| self.name_of(it));
        let name = name.as_deref().or(doubt.name());
        self.tell(deleted(target, name, 0));
        self.show_deleted(target, None);
        true
    }

    /// Has the open dialog say that what it is about is gone, unless what it sent is on its way, whose answer says it. An
    /// upload that was to go into it goes nowhere then until a person chooses again: into another context its files would go
    /// where nobody chose.
    fn dialog_is_of_gone(&mut self, gone: Target) {
        let is_sending = self.sends_for() == Some(Origin::Dialog);
        if is_sending || self.dialog_is_over() {
            return;
        }
        let selected = self.selected;
        // The way down to what is gone, where that is the selected one or above it.
        let on_path = match gone {
            Target::Context(gone) => self.names_on_path(gone),
            Target::Item(_) | Target::Chat(..) => None,
        };
        let Some(dialog) = self.dialog_mut() else {
            return;
        };
        if dialog.is_about(gone) {
            self.set_trouble(Some(Trouble::Gone));
        } else if let (Dialog::Upload { to, .. }, Target::Context(gone)) = (dialog, gone)
            && let Some(chosen) = to.chosen()
            && (to.tree().is_in(chosen.id, gone)
                // Until the tree has read as far as what it opened on, the way down to that is the path's to say.
                || on_path.is_some() && chosen.id == selected && !to.has(selected))
        {
            // Only that one is known to be gone. What was in it may have been moved out before, which is still to be read.
            let names = to.tree().names(gone).or(on_path).unwrap_or_default();
            let name = Subject { id: gone, names }.to_string();
            to.unchoose();
            self.set_trouble(Some(Trouble::NoPlace { name }));
        } else {
            return;
        }
        let told = self.trouble().unwrap_or_default();
        self.tell(told);
    }

    /// Has the open dialog say that what was chosen in its tree is there no more.
    pub(super) fn say_of_lost_choice(&mut self, lost: &Subject) {
        if self.dialog().is_none() {
            return;
        }
        // One that is gone was said to be, and what is being sent has its answer to say it.
        let is_said = self.has_trouble(|it| matches!(it, Trouble::Gone | Trouble::NoPlace { .. }));
        if is_said || self.sends_for() == Some(Origin::Dialog) {
            return;
        }
        let name = lost.to_string();
        self.set_trouble(Some(Trouble::ChoiceLost { name }));
        let told = self.trouble().unwrap_or_default();
        self.tell(told);
    }

    /// Learns that the selected context can't be found. One above it that is in doubt may be gone too, and may be there,
    /// so each is looked for; and every one in doubt, where the way down to the selected one was never read. It says
    /// whether that settled what shows.
    pub(super) fn selected_is_gone(&mut self) -> bool {
        if self.is_gone_now(Target::Context(self.selected)) {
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
    pub(super) fn take_look(&mut self, id: ContextId, path: &Result<Path, Error>, is_old: bool) {
        if !self.doubts.looked(id) {
            return;
        }
        match path {
            Ok(path) => {
                let now = path.contexts().iter().find(|it| it.id() == id);
                match now.and_then(|now| self.doubts.see(now, is_old).map(|seen| (now, seen))) {
                    Some((now, Seen::Done(doubt))) => self.was_altered(now, &doubt),
                    Some((_, Seen::NotYet(Some(trouble)))) => {
                        self.say_of_doubt(&Aim::Alter(id), trouble);
                    }
                    Some((_, Seen::NotYet(None))) | None => {}
                }
            }
            Err(error) if error.is_gone() => {
                self.doubts.end(&Aim::Alter(id));
                _ = self.is_gone_now(Target::Context(id));
            }
            Err(_) => {}
        }
    }

    /// Shows a context that was altered as was asked, by a change whose answer was lost, as its answer would have.
    fn was_altered(&mut self, now: &Context, doubt: &Doubt) {
        let before = doubt.before().cloned();
        let before = before.filter(|it| (it.parent(), it.name()) != (now.parent(), now.name()));
        let mut is_said = false;
        if doubt.is_undo() {
            is_said = doubt.change().is_some_and(|change| self.undone(change));
        } else if let Some(before) = &before {
            self.keep_undo(before, now);
        }
        let change = doubt.change().cloned().map(Command::Change);
        let is_its = change.is_some_and(|it| self.is_dialogs(&it));
        if is_its && self.sending().is_none() {
            self.close();
        }
        self.tree.put(now);
        if is_said {
            self.tell_of_undo();
            return;
        }
        let told = match before {
            Some(before) if before.name() != now.name() => {
                format!("Renamed {} to {}.", before.name(), now.name())
            }
            Some(_) => format!("Moved {}.", now.name()),
            None if matches!(doubt.change(), Some(Change::MoveContext(..))) => {
                format!("{} is there now.", now.name())
            }
            None => format!("It is called {} now.", now.name()),
        };
        self.tell(told);
    }

    /// Says what is known of a change in doubt now, in its dialog where that is open still, and by its notice.
    fn say_of_doubt(&mut self, aim: &Aim, trouble: Trouble) {
        if self.doubts.of(aim).is_some_and(Doubt::is_undo) {
            self.say_of_undo(&trouble);
        }
        self.tell(trouble.to_string());
        let is_its = self.sending().is_none() && {
            let own = self.dialog().and_then(|it| it.command(&self.zone).ok());
            matches!(own, Some(Command::Change(own)) if Aim::of(&own).as_ref() == Some(aim))
        };
        if is_its {
            self.set_trouble(Some(trouble));
        }
    }

    /// Takes the names in the tree, one of which may be what a create in doubt has made.
    pub(super) fn follow_made(&mut self) {
        let tree = &self.tree;
        let made = self
            .doubts
            .see_made(|parent, name| tree.has_named(parent, name));
        if let Some((aim, trouble)) = made {
            self.say_of_doubt(&aim, trouble);
        }
    }

    /// What a change is about, by name, where that is known: a delete by all of it, so that it can't be taken for another.
    pub(super) fn name_of(&self, change: &Change) -> Option<String> {
        if let Change::AddRule(..) | Change::RemoveRule(..) = change {
            return self.rule_named(change);
        }
        let target = match change {
            Change::RenameContext(id, _) | Change::MoveContext(id, _) => Target::Context(*id),
            Change::RenameSession(context, session, _) => Target::Chat(*context, *session),
            Change::RetryIngest(id) => Target::Item(*id),
            _ => Target::of(change)?,
        };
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
            (Target::Chat(context, session), _) => {
                let known = self.known_session(context, session)?;
                Some(known.called(self.zone()))
            }
        }
    }

    /// Shows what is left once something is gone, and asks of it no more. A context `was_in` that one as its delete was
    /// sent, where one was: what shows can be older.
    pub(super) fn show_deleted(&mut self, target: Target, was_in: Option<ContextId>) {
        if self.removal().is_some_and(|it| it.target() == target) {
            self.close();
        }
        self.forget_doubt(&Aim::Delete(target));
        match target {
            Target::Context(context) => self.context_deleted(context, was_in),
            Target::Item(item) => self.item_deleted(item),
            Target::Chat(context, session) => self.chat_deleted(context, session),
        }
    }
}
