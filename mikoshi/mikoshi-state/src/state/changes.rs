//! Sending a change, telling what became of it, and taking one back.

use mikoshi_domain::contexts::{Context, Move};
use mikoshi_domain::error::Error;
use mikoshi_domain::id::ContextId;

use super::State;
use super::fresh::Topic;
use super::overlay::Overlay;
use crate::command::{Change, Command, NoticeKey, Refusal};
use crate::dialog::Dialog;
use crate::kit::notices::Notice;
use crate::location::Location;
use crate::removal::{Removal, Target, became_of};
use crate::request::{Expected, Outcome, Pace, Report, Request, Trouble, Wait};

const UNDO_LIMIT: usize = 50;

#[derive(Debug, Clone, PartialEq)]
pub(super) struct Sending {
    change: Change,
    expected: Option<Expected>,
    from: Origin,
    turn: u64,
    /// Whether it is a delete that follows one whose answer was lost.
    follows_doubt: bool,
}

/// A change that can be taken back.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Undo {
    /// The change that does it.
    change: Change,
    /// The context as the change to take back left it. When it is otherwise now, someone else has changed it
    /// since, and taking ours back would undo theirs.
    left: Context,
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
            Change::DeleteItem(_)
            | Change::SaveSession(..)
            | Change::SaveAnswer { .. }
            | Change::AddRule(..)
            | Change::RemoveRule(..) => Ok(()),
        }
    }

    pub(super) fn check_undo(&self) -> Result<(), Refusal> {
        if self.sending.is_some() {
            return Err(Refusal::Busy);
        }
        let undo = self.undo.last();
        undo.map(|_| ()).ok_or(Refusal::NothingToUndo)
    }

    pub(super) fn change(&mut self, change: Change) {
        let from = if self.is_dialogs(&Command::Change(change.clone())) {
            Origin::Dialog
        } else {
            Origin::Command
        };
        let expected = self.removal().and_then(Removal::expected);
        self.send(change, expected, from);
    }

    pub(super) fn take_back(&mut self) {
        if let Some(Undo { change, left }) = self.undo.last().cloned() {
            self.send(change, Some(Expected::Left(left)), Origin::Undo);
        }
    }

    fn send(&mut self, change: Change, expected: Option<Expected>, from: Origin) {
        if let Some(Overlay::Dialog(_, trouble)) = &mut self.overlay
            && from == Origin::Dialog
        {
            *trouble = None;
        }
        let turn = self.next_turn();
        let target = Target::of(&change);
        let follows_doubt = target.is_some_and(|it| self.doubts.of(it).is_some());
        self.sending = Some(Sending {
            change,
            expected,
            from,
            turn,
            follows_doubt,
        });
    }

    pub(super) fn take_result(&mut self, result: Result<Outcome, Trouble>) -> Option<Report> {
        let sending = self.sending.take()?;
        self.ask_anew();
        let target = Target::of(&sending.change);
        let result = match target {
            Some(target) => became_of(target, sending.follows_doubt, result),
            None => result,
        };
        // Before it goes, and its name with it.
        let name = target.and_then(|target| self.name_of(target));
        if let Some(target) = target {
            self.learn_of((&sending.change, target), name.as_deref(), &result);
        }
        match &result {
            Ok(outcome) => self.done(&sending, outcome),
            Err(trouble) => self.failed(&sending, trouble),
        }
        Some(Report {
            change: sending.change,
            result,
            name,
        })
    }

    fn done(&mut self, sending: &Sending, outcome: &Outcome) {
        let failed = NoticeKey::Failed(sending.change.clone());
        self.notices.clear(&failed);
        let stays_open = matches!(self.dialog(), Some(Dialog::Rules { .. }));
        if sending.from == Origin::Dialog && !stays_open {
            self.close();
        }
        match (&sending.change, outcome) {
            (_, Outcome::Created(context)) => self.context_created(context, sending.from),
            (_, Outcome::Altered { before, after }) => {
                match sending.from {
                    Origin::Undo => _ = self.undo.pop(),
                    _ => self.keep_undo(before, after),
                }
                self.context_altered(after);
            }
            (Change::DeleteContext { context, .. }, _) => self.context_deleted(*context),
            (Change::DeleteItem(item), _) => self.item_deleted(*item),
            (Change::RetryIngest(item), Outcome::Retried(state)) => {
                self.ingest_retried(*item, state);
            }
            (Change::SaveSession(_, session, _), Outcome::SessionSaved(is_saved)) => {
                self.session_saved(*session, *is_saved);
            }
            (Change::SaveAnswer { session, seq, .. }, Outcome::AnswerSaved(item)) => {
                self.answer_saved(*session, *seq, item.id);
            }
            (Change::AddRule(context, _), _) => self.rules_changed(*context, true),
            (Change::RemoveRule(context, rule), _) => self.rule_removed(*context, *rule),
            _ => {}
        }
    }

    fn keep_undo(&mut self, before: &Context, after: &Context) {
        let id = before.id();
        let renamed = before.name() != after.name();
        let change = match before.parent() {
            Some(parent) if after.parent() != Some(parent) => {
                let name = renamed.then(|| before.name().clone());
                Change::MoveContext(id, Move { parent, name })
            }
            _ if renamed => Change::RenameContext(id, before.name().clone()),
            _ => return,
        };
        let left = after.clone();
        self.undo.push(Undo { change, left });
        if self.undo.len() > UNDO_LIMIT {
            self.undo.remove(0);
        }
    }

    /// Shows why a change wasn't done, or may not have been, and the context as someone else left it. An undo
    /// that can't be done any more is dropped.
    fn failed(&mut self, sending: &Sending, trouble: &Trouble) {
        let Sending { change, from, .. } = sending;
        if *from == Origin::Undo && !trouble.may_pass() {
            self.undo.pop();
        }
        if let Trouble::Changed { now } = trouble {
            self.context_altered(now);
        }
        if let Change::AddRule(context, _) | Change::RemoveRule(context, _) = change {
            self.rules_changed(*context, false);
        }
        if trouble.may_be_done() {
            self.read_what_changed(change);
        }
        if self.asks_anew(change, *from, trouble) {
            return;
        }
        let target = Target::of(change);
        if let Some(target) = target.filter(|_| *trouble == Trouble::Gone) {
            self.show_deleted(target);
            return;
        }
        if let (Origin::Dialog, Some(Overlay::Dialog(dialog, shown))) = (from, &mut self.overlay) {
            if let Trouble::Failed(Error::Conditions { refused, .. }) = trouble
                && let Some(filter) = dialog.filter_mut()
            {
                filter.refuse(refused);
            }
            *shown = Some(trouble.clone());
            if trouble.may_be_done() {
                self.ask_again(false);
            }
            return;
        }
        if target.is_some_and(|it| self.doubts.of(it).is_some()) {
            // Its notice is made of that.
            return;
        }
        let to = match change {
            Change::CreateContext(new) => Location::Context(new.parent),
            Change::RenameContext(id, _) | Change::MoveContext(id, _) => Location::Context(*id),
            Change::DeleteContext { .. } | Change::DeleteItem(_) => self.where_it_is(change),
            Change::RetryIngest(item) => Location::Item {
                context: self.selected,
                item: *item,
            },
            Change::SaveSession(context, session, _)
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
        };
        let text = trouble.to_string();
        let key = NoticeKey::Failed(change.clone());
        self.notices.set(key, Notice { text, to });
    }

    /// Reads what a change is about again when nobody knows whether it was done, so that what shows says it.
    fn read_what_changed(&mut self, change: &Change) {
        let around: Vec<ContextId> = match change {
            Change::CreateContext(new) => vec![new.parent],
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
