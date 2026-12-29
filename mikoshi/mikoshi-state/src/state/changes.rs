//! Sending a change, and telling what became of it.

use mikoshi_domain::contexts::Context;
use mikoshi_domain::error::Error;
use mikoshi_domain::id::ContextId;

use super::State;
use super::fresh::Topic;
use crate::command::{Change, Command, NoticeKey, Refusal};
use crate::dialog::{Dialog, Subject};
use crate::doubt::{Aim, noticed};
use crate::kept_answers::SavedAnswer;
use crate::kit::notices::Notice;
use crate::removal::{Removal, Target, became_of, leaves_open};
use crate::request::{Expected, Outcome, Pace, Report, Request, Trouble, Wait};
use crate::tree::{Tree, TreeId};

/// Why no rule is added while the last one may have been.
const IN_DOUBT: &str =
    "Nobody knows yet whether the last rule was added. The rules have to be read again first.";

#[derive(Debug, Clone, PartialEq)]
pub(super) struct Sending {
    change: Change,
    expected: Option<Expected>,
    from: Origin,
    turn: u64,
    /// Whether it follows one of the same aim whose answer was lost.
    follows_doubt: bool,
    /// Whether what it deletes became known to be gone while it was on its way, and what is left shows since.
    is_gone: bool,
    /// What it is about, by name, as it was when it was sent.
    name: Option<String>,
    /// The context it alters, as it was then, where that shows.
    before: Option<Context>,
}

/// Who waits for a change.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Origin {
    /// The open dialog, which shows what becomes of it.
    Dialog,
    /// A dialog that was closed since, so nobody does.
    ClosedDialog,
    /// No dialog.
    Command,
    /// [`Command::Undo`].
    Undo,
}

impl Sending {
    pub(super) fn change(&self) -> &Change {
        &self.change
    }

    /// The context that the one to delete has to be in for it to go.
    fn was_in(&self) -> Option<ContextId> {
        match &self.expected {
            Some(Expected::Shown { parent, .. }) => Some(*parent),
            _ => None,
        }
    }

    pub(super) fn name(&self) -> Option<&str> {
        self.name.as_deref()
    }

    pub(super) fn before(&self) -> Option<&Context> {
        self.before.as_ref()
    }

    pub(super) fn is_undo(&self) -> bool {
        self.from == Origin::Undo
    }
}

/// Reads what became of any change but a delete. The context to rename or move is read first, so that one that isn't there
/// is gone; where it was there, what isn't found is `place`, the context to put something in. A create that is refused for
/// its name, after one whose answer was lost, may meet what that made. A rule to remove that isn't there was removed by that one,
/// as [a delete](became_of) is read; else nobody knows by whom, or whether its context took it along.
fn alter_became(
    change: &Change,
    follows_doubt: bool,
    place: Option<String>,
    result: Result<Outcome, Trouble>,
) -> Result<Outcome, Trouble> {
    if let (Some(name), Err(Trouble::Failed(error))) = (place, &result)
        && error.is_gone()
    {
        return Err(Trouble::NoPlace { name });
    }
    match (change, result) {
        (Change::RenameContext(..) | Change::MoveContext(..), Err(Trouble::NotSent(error)))
            if error.is_gone() =>
        {
            Err(Trouble::Gone)
        }
        // Deleted after it was read.
        (Change::RenameContext(..), Err(Trouble::Failed(error))) if error.is_gone() => {
            Err(Trouble::Gone)
        }
        (Change::CreateContext(new), Err(Trouble::Failed(error)))
            if follows_doubt && error.is_conflict() =>
        {
            Err(Trouble::MaybeMade {
                name: new.name.clone(),
            })
        }
        (Change::RemoveRule(..), Err(Trouble::Failed(error))) if error.is_gone() => {
            if follows_doubt {
                Ok(Outcome::RuleRemoved)
            } else {
                Err(Trouble::RuleGone)
            }
        }
        (Change::RemoveRule(..), Err(Trouble::Failed(error)))
            if follows_doubt && leaves_open(&error) =>
        {
            Err(Trouble::Unsure(error))
        }
        // It is the read before this try that failed, which says nothing of the first.
        (_, Err(Trouble::NotSent(error))) if follows_doubt => Err(Trouble::Unsure(error)),
        (_, result) => result,
    }
}

/// The context that a change puts another, or a rule, in.
fn place_of(change: &Change) -> Option<ContextId> {
    match change {
        Change::CreateContext(new) => Some(new.parent),
        Change::MoveContext(_, to) => Some(to.parent),
        Change::AddRule(context, _) => Some(*context),
        _ => None,
    }
}

impl State {
    /// The change being sent.
    pub fn sending(&self) -> Option<&Change> {
        self.sending.as_ref().map(|sending| &sending.change)
    }

    pub(super) fn sends(&self) -> Option<Wait> {
        let sending = self.sending.as_ref()?;
        let request = Request::Change(sending.change.clone(), sending.expected.clone());
        Some(Wait {
            turn: sending.turn,
            request,
            pace: Pace::Now,
        })
    }

    /// Who waits for the change being sent.
    pub(super) fn sends_for(&self) -> Option<Origin> {
        self.sending.as_ref().map(|sending| sending.from)
    }

    /// Lets the change a dialog sent go on without it.
    pub(super) fn dialog_closed(&mut self) {
        if let Some(sending) = &mut self.sending
            && sending.from == Origin::Dialog
        {
            sending.from = Origin::ClosedDialog;
        }
    }

    pub(super) fn check_change(&self, change: &Change) -> Result<(), Refusal> {
        if let Change::RemoveRule(context, rule) = change
            && let Some(dialog) = self.dialog()
        {
            dialog.check_remove(*context, *rule)?;
        }
        if self.sending.is_some() {
            return Err(Refusal::Busy);
        }
        if let Some(removal) = self.removal() {
            removal.check_seen()?;
        }
        match change {
            Change::CreateContext(new) => self.check_create(new),
            Change::RenameContext(context, _)
            | Change::MoveContext(context, _)
            | Change::DeleteContext { context, .. } => self.check_not_root(*context),
            Change::RetryIngest(item) => self.check_retry(*item),
            Change::DeleteItem(_) | Change::SaveSession(..) | Change::RemoveRule(..) => Ok(()),
            Change::DeleteSession(_, session) => {
                self.check_idle(*session)?;
                // Only the chat that a person was asked about goes, and only as they were shown it. Whether a command is the
                // open question's own, `is_dialogs` alone says.
                let is_asked = self.is_dialogs(&Command::Change(change.clone()));
                is_asked.then_some(()).ok_or(Refusal::NotThere)
            }
            Change::SaveAnswer { session, seq, .. } => self.check_save_answer(*session, *seq),
            // The service takes the same rule twice.
            Change::AddRule(context, _) if self.doubts.may_have_added(*context) => {
                Err(Refusal::Unfinished(IN_DOUBT.to_owned()))
            }
            Change::AddRule(..) => Ok(()),
        }
    }

    pub(super) fn change(&mut self, change: Change) {
        let from = if self.is_dialogs(&Command::Change(change.clone())) {
            Origin::Dialog
        } else {
            Origin::Command
        };
        let asked = self.removal().filter(|it| it.change() == change);
        let expected = asked.and_then(Removal::expected);
        self.send(change, expected, from);
    }

    pub(super) fn send(&mut self, change: Change, expected: Option<Expected>, from: Origin) {
        if self.dialog().is_some() && from == Origin::Dialog {
            self.set_trouble(None);
            self.note_tried(&change);
        }
        let turn = self.next_turn();
        let doubt = Aim::of(&change).and_then(|it| self.doubts.of(&it));
        let follows_doubt = doubt.is_some_and(|it| it.trouble().may_be_done());
        let name = self.name_of(&change);
        let before = match &change {
            Change::RenameContext(id, _) | Change::MoveContext(id, _) => self.on_path(*id).cloned(),
            _ => None,
        };
        if let Some(removal) = self.removal_mut() {
            removal.drop_news();
        }
        self.sending = Some(Sending {
            change,
            expected,
            from,
            turn,
            follows_doubt,
            is_gone: false,
            name,
            before,
        });
    }

    /// Notes that what is being deleted is known to be gone, before the answer says so. Where that is news, returns the
    /// context that it [was in](Sending::was_in).
    pub(super) fn sent_is_gone(&mut self) -> Option<Option<ContextId>> {
        let sending = self.sending.as_mut().filter(|it| !it.is_gone)?;
        sending.is_gone = true;
        Some(sending.was_in())
    }

    pub(super) fn take_result(&mut self, result: Result<Outcome, Trouble>) -> Option<Report> {
        let sending = self.sending.take()?;
        self.ask_anew();
        let target = Target::of(&sending.change);
        let result = match (target, &sending.change) {
            (Some(target), _) => {
                became_of(target, (sending.follows_doubt, sending.is_gone), result)
            }
            (None, change) => {
                let place = place_of(change).map(|it| self.place_named(it));
                alter_became(change, sending.follows_doubt, place, result)
            }
        };
        self.learn_of(&sending, &result);
        match &result {
            Ok(outcome) => self.done(&sending, outcome),
            Err(trouble) => self.failed(&sending, trouble),
        }
        let is_undo = sending.is_undo();
        let said = self.altered().filter(|_| is_undo).map(str::to_owned);
        let said = said.or_else(|| self.said_of_unsaved(&sending.change, &result));
        let report = Report {
            change: sending.change,
            result,
            name: sending.name,
            said,
        };
        if sending.from == Origin::Dialog && report.result.is_ok() {
            self.note_of_rules(report.to_string());
        }
        Some(report)
    }

    fn done(&mut self, sending: &Sending, outcome: &Outcome) {
        let failed = NoticeKey::Failed(sending.change.clone());
        self.notices.clear(&failed);
        if sending.from == Origin::Undo {
            self.undone(&sending.change);
        } else {
            self.end_undo();
        }
        if let (false, Outcome::Altered { before, after }) = (sending.is_undo(), outcome) {
            // While the dialog is open still, whose tree knows what the place is called.
            self.keep_undo(before, after);
        }
        let stays_open = matches!(
            self.dialog(),
            Some(Dialog::Rules { .. } | Dialog::Answers { .. })
        );
        if sending.from == Origin::Dialog && !stays_open {
            self.close();
        }
        match (&sending.change, outcome) {
            (_, Outcome::Created(context)) => self.context_created(context, sending.from),
            (_, Outcome::Altered { after, .. }) => {
                self.context_altered(after);
            }
            // What is left shows since the news of it came.
            (
                Change::DeleteContext { .. } | Change::DeleteItem(_) | Change::DeleteSession(..),
                _,
            ) if sending.is_gone => {}
            (Change::DeleteContext { context, .. }, _) => {
                self.context_deleted(*context, sending.was_in())
            }
            (Change::DeleteItem(item), _) => self.item_deleted(*item),
            // It may be asked about again by now, from a list that stays.
            (Change::DeleteSession(context, session), _) => {
                self.show_deleted(Target::Chat(*context, *session), None);
            }
            (Change::RetryIngest(item), Outcome::Retried(state)) => {
                self.ingest_retried(*item, state);
            }
            (Change::SaveSession(_, session, _), Outcome::SessionSaved(is_saved)) => {
                self.session_saved(*session, *is_saved);
            }
            (change @ Change::SaveAnswer { seq, .. }, Outcome::AnswerSaved(item)) => {
                let (seq, item, name) = (*seq, item.id, item.name.clone());
                self.answer_saved(change, SavedAnswer { seq, item, name });
            }
            (Change::AddRule(context, _), _) => self.rule_added(*context, sending.from),
            (Change::RemoveRule(context, rule), _) => self.rule_removed(*context, *rule),
            _ => {}
        }
    }

    /// Shows why a change wasn't done, or may not have been, and the context as someone else left it. Of an undo
    /// the line says it that offered it, where that shows still.
    fn failed(&mut self, sending: &Sending, trouble: &Trouble) {
        let Sending { change, from, .. } = sending;
        let is_said = *from == Origin::Undo && self.undo_failed(trouble);
        if let Trouble::Changed { now } = trouble {
            self.context_altered(now);
        }
        if let Trouble::ChatChanged { now, waits, .. } = trouble {
            self.chat_altered(now, *waits);
            // The look has read the whole of it, so that what was read before says nothing. Where the dialog is another one than
            // was pressed in, nothing else says why it changed.
            if self.dialog_sees_chat(now, Some(*waits)) && *from != Origin::Dialog {
                self.ask_again(true);
            }
        }
        if let Change::AddRule(context, _) | Change::RemoveRule(context, _) = change {
            self.read_rules_of(*context);
        }
        if trouble.may_be_done() {
            self.read_what_changed(change);
        }
        if let (Trouble::NoPlace { .. }, Some(place)) = (trouble, place_of(change)) {
            // The branch it was in is read again without it, so that it is chosen no more.
            let around = self.trees().find_map(|tree| tree.parent(place));
            let topics = self.branches(around);
            self.touch(&topics);
            let is_of = |it: &Dialog| it.is_about(Target::Context(place));
            if *from == Origin::Dialog && self.dialog().is_some_and(is_of) {
                self.set_trouble(Some(Trouble::Gone));
                return;
            }
        }
        if self.asks_anew(change, *from, trouble) {
            return;
        }
        if let Some(target) = Target::of(change).filter(|_| *trouble == Trouble::Gone) {
            if !sending.is_gone {
                self.show_deleted(target, None);
            }
            return;
        }
        if let (Origin::Dialog, Some(dialog)) = (from, self.dialog_mut()) {
            if let Trouble::Failed(Error::Conditions { refused, .. }) = trouble
                && let Some(filter) = dialog.filter_mut()
            {
                filter.refuse(refused);
            }
            self.set_trouble(Some(trouble.clone()));
            if trouble.may_be_done() {
                self.ask_again(false);
            }
            return;
        }
        if Aim::of(change).is_some_and(|it| self.doubts.of(&it).is_some()) {
            // Its notice is made of that.
            return;
        }
        if is_said {
            return;
        }
        let to = self.where_it_is(change);
        let text = match change {
            Change::AddRule(..)
            | Change::RemoveRule(..)
            | Change::SaveSession(..)
            | Change::DeleteSession(..)
            | Change::SaveAnswer { .. } => noticed(change, sending.name(), trouble),
            _ => trouble.to_string(),
        };
        let key = NoticeKey::Failed(change.clone());
        self.notices.set(key, Notice { text, to });
    }

    /// The trees a context may be in: the open dialog's, and the side pane's.
    pub(super) fn trees(&self) -> impl Iterator<Item = &Tree> {
        let own = self.tree(TreeId::Target);
        own.into_iter().chain([&self.tree])
    }

    /// What a context to put something in is called.
    fn place_named(&self, id: ContextId) -> String {
        let known = self.known_place(id);
        known.unwrap_or_else(|| self.subject(id).to_string())
    }

    /// The same, where that is known.
    pub(super) fn known_place(&self, id: ContextId) -> Option<String> {
        let names = self.trees().find_map(|tree| tree.names(id));
        let names = names.or_else(|| self.names_on_path(id))?;
        Some(Subject { id, names }.to_string())
    }

    /// Reads what a change is about again when nobody knows whether it was done, so that what shows says it.
    fn read_what_changed(&mut self, change: &Change) {
        if let Change::DeleteSession(context, session) = change {
            return self.read_chat_everywhere(*context, *session);
        }
        let around: Vec<ContextId> = match change {
            Change::CreateContext(new) => {
                // What is in it says whether it was made, and it is opened for a new one as well.
                self.tree.open(new.parent);
                vec![new.parent]
            }
            Change::RenameContext(id, _) | Change::DeleteContext { context: id, .. } => {
                self.tree.parent(*id).into_iter().collect()
            }
            Change::MoveContext(id, to) => self
                .tree
                .parent(*id)
                .into_iter()
                .chain([to.parent])
                .collect(),
            Change::DeleteItem(_) => Vec::new(),
            _ => return,
        };
        let mut topics = self.branches(around);
        topics.extend([Topic::Path, Topic::View]);
        self.touch(&topics);
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, reason = "a test fails where one does")]

    use mikoshi_domain::chat::Session;
    use mikoshi_domain::time::Zone;
    use mikoshi_fixture::chat::{numbered, session};

    use super::*;
    use crate::state::Start;

    /// An open question covers what it isn't about, so that no command alone reaches this check from outside. What a control
    /// offers is asked without that.
    #[test]
    fn a_chat_that_no_question_is_about_can_t_be_deleted_whatever_covers_it() {
        let [asked, other] =
            [1, 2].map(|it| serde_json::from_str::<Session>(&session(&numbered(it))).unwrap());
        let mut state = State::new(Start::in_zone(Zone::UTC));
        let marks = state.marks_of(&asked, true);
        state.ask(Dialog::Delete(Removal::of_chat(&asked, marks)));
        let delete = |it: &Session| Command::Change(Change::DeleteSession(it.context, it.id));
        assert_eq!(
            state.check_uncovered(&delete(&other)),
            Err(Refusal::NotThere)
        );
        assert_eq!(state.check_uncovered(&delete(&asked)), Ok(()));
    }
}
