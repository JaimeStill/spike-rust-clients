//! Sending a change, telling what became of it, and taking one back.

use mikoshi_domain::contexts::{Context, Move};
use mikoshi_domain::error::Error;

use super::State;
use super::overlay::Overlay;
use crate::command::{Change, Command, NoticeKey, Refusal};
use crate::dialog::Dialog;
use crate::focus::{Focus, InDialog};
use crate::kit::notices::Notice;
use crate::location::Location;
use crate::request::{Outcome, Pace, Report, Request, Trouble, Wait};

const UNDO_LIMIT: usize = 50;

#[derive(Debug, Clone, PartialEq)]
pub(super) struct Sending {
    change: Change,
    expected: Option<Context>,
    from: Origin,
    turn: u64,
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
        self.send(change, None, from);
    }

    pub(super) fn take_back(&mut self) {
        if let Some(Undo { change, left }) = self.undo.last().cloned() {
            self.send(change, Some(left), Origin::Undo);
        }
    }

    fn send(&mut self, change: Change, expected: Option<Context>, from: Origin) {
        if let Some(Overlay::Dialog(_, trouble)) = &mut self.overlay
            && from == Origin::Dialog
        {
            *trouble = None;
        }
        let turn = self.next_turn();
        self.sending = Some(Sending {
            change,
            expected,
            from,
            turn,
        });
    }

    pub(super) fn take_result(&mut self, result: Result<Outcome, Trouble>) -> Option<Report> {
        let sending = self.sending.take()?;
        self.ask_anew();
        match &result {
            Ok(outcome) => self.done(&sending, outcome),
            Err(trouble) => self.failed(&sending, trouble),
        }
        Some(Report {
            change: sending.change,
            result,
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
        if self.asks_for_count(change, *from, trouble) {
            return;
        }
        if let (Origin::Dialog, Some(Overlay::Dialog(dialog, shown))) = (from, &mut self.overlay) {
            if let Trouble::Failed(Error::Conditions { refused, .. }) = trouble
                && let Some(filter) = dialog.filter_mut()
            {
                filter.refuse(refused);
            }
            *shown = Some(trouble.clone());
            return;
        }
        let to = match change {
            Change::CreateContext(new) => Location::Context(new.parent),
            Change::RenameContext(id, _)
            | Change::MoveContext(id, _)
            | Change::DeleteContext { context: id, .. } => Location::Context(*id),
            Change::DeleteItem(item) | Change::RetryIngest(item) => Location::Item {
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

    /// Asks for the count a delete has to be confirmed with, with the focus off the button, so that an Enter
    /// already on its way confirms nothing. Nobody is asked after closing the dialog, and while another is
    /// open it has to be a notice.
    fn asks_for_count(&mut self, change: &Change, from: Origin, trouble: &Trouble) -> bool {
        let (
            Trouble::Failed(Error::Unconfirmed { descendants }),
            Change::DeleteContext { context, .. },
        ) = (trouble, change)
        else {
            return false;
        };
        match (from, self.dialog_mut()) {
            (
                Origin::Dialog,
                Some(Dialog::DeleteContext {
                    descendants: asked, ..
                }),
            ) => {
                *asked = *descendants;
                self.request_focus(Focus::Dialog(InDialog::Top));
            }
            (Origin::ClosedDialog, _) => {}
            (_, Some(_)) => return false,
            (_, None) => {
                let dialog = Dialog::DeleteContext {
                    context: self.subject(*context),
                    descendants: *descendants,
                };
                self.ask(dialog);
            }
        }
        true
    }
}
