//! Sending a change, telling what became of it, and taking one back.

use mikoshi_domain::contexts::{Context, Move};
use mikoshi_domain::error::Error;
use mikoshi_domain::id::ContextId;

use super::State;
use super::fresh::Topic;
use super::overlay::Overlay;
use crate::chat::SavedAnswer;
use crate::command::{Change, Command, NoticeKey, Refusal};
use crate::dialog::{Dialog, Subject};
use crate::doubt::{Aim, noticed};
use crate::kit::notices::Notice;
use crate::removal::{Removal, Target, became_of, leaves_open};
use crate::request::{Expected, Outcome, Pace, Report, Request, Trouble, Wait};
use crate::tree::{Tree, TreeId};

const UNDO_LIMIT: usize = 50;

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
            Change::SaveAnswer { session, seq, .. } => self.check_save_answer(*session, *seq),
            // The service takes the same rule twice.
            Change::AddRule(context, _) if self.doubts.may_have_added(*context) => {
                Err(Refusal::Unfinished(IN_DOUBT.to_owned()))
            }
            Change::AddRule(..) => Ok(()),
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
        let report = Report {
            change: sending.change,
            result,
            name: sending.name,
        };
        if sending.from == Origin::Dialog && report.result.is_ok() {
            self.note_of_rules(report.to_string());
        }
        Some(report)
    }

    fn done(&mut self, sending: &Sending, outcome: &Outcome) {
        let failed = NoticeKey::Failed(sending.change.clone());
        self.notices.clear(&failed);
        let stays_open = matches!(
            self.dialog(),
            Some(Dialog::Rules { .. } | Dialog::Answers { .. })
        );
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
            // What is left shows since the news of it came.
            (Change::DeleteContext { .. } | Change::DeleteItem(_), _) if sending.is_gone => {}
            (Change::DeleteContext { context, .. }, _) => {
                self.context_deleted(*context, sending.was_in())
            }
            (Change::DeleteItem(item), _) => self.item_deleted(*item),
            (Change::RetryIngest(item), Outcome::Retried(state)) => {
                self.ingest_retried(*item, state);
            }
            (Change::SaveSession(_, session, _), Outcome::SessionSaved(is_saved)) => {
                self.session_saved(*session, *is_saved);
            }
            (Change::SaveAnswer { session, seq, .. }, Outcome::AnswerSaved(item)) => {
                let (seq, item, name) = (*seq, item.id, item.name.clone());
                self.answer_saved(*session, SavedAnswer { seq, item, name });
                if sending.from == Origin::Dialog {
                    self.leave_saved(seq);
                }
            }
            (Change::AddRule(context, _), _) => self.rule_added(*context, sending.from),
            (Change::RemoveRule(context, rule), _) => self.rule_removed(*context, *rule),
            _ => {}
        }
    }

    pub(super) fn keep_undo(&mut self, before: &Context, after: &Context) {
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

    /// Drops the undo that `change` was, which was done.
    pub(super) fn drop_undo(&mut self, change: &Change) {
        if let Some(own) = self.undo.iter().rposition(|undo| undo.change == *change) {
            self.undo.remove(own);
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
            if let (Origin::Dialog, Some(Overlay::Dialog(dialog, shown))) =
                (from, &mut self.overlay)
                && dialog.is_about(Target::Context(place))
            {
                *shown = Some(Trouble::Gone);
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
        if Aim::of(change).is_some_and(|it| self.doubts.of(&it).is_some()) {
            // Its notice is made of that.
            return;
        }
        let to = self.where_it_is(change);
        let text = match change {
            Change::AddRule(..)
            | Change::RemoveRule(..)
            | Change::SaveSession(..)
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
        let names = self.trees().find_map(|tree| tree.names(id));
        let named = names.map(|names| Subject { id, names });
        named.unwrap_or_else(|| self.subject(id)).to_string()
    }

    /// Reads what a change is about again when nobody knows whether it was done, so that what shows says it.
    fn read_what_changed(&mut self, change: &Change) {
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
