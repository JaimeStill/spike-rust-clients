//! Tool rules: the dialog that lists those of the selected context, and writing and removing one.

use mikoshi_domain::entry::Entry;
use mikoshi_domain::error::Error;
use mikoshi_domain::id::{ContextId, RuleId};
use mikoshi_domain::rules::Rule;

use super::State;
use super::changes::Origin;
use super::overlay::Overlay;
use crate::command::{Change, Refusal, RuleEdit};
use crate::dialog::Dialog;
use crate::doubt::{Doubt, Seen};
use crate::focus::{Focus, InDialog};
use crate::kit::load::Load;
use crate::removal::Target;
use crate::request::{Trouble, rule_called};
use crate::rules::{Missing, RuleDraft, Ruled};
use crate::tree::TreeId;

impl State {
    /// Unlike the other tasks on a context, the root has this one too.
    pub(super) fn check_begin_rules(&self) -> Result<(), Refusal> {
        let is_read = self.path.shown().is_some();
        is_read.then_some(()).ok_or(Refusal::NotRead)
    }

    pub(super) fn begin_rules(&mut self) {
        self.ask(Dialog::Rules {
            context: self.subject(self.selected),
            read: Load::Reading(None),
            news: Box::default(),
            draft: RuleDraft::new(),
        });
    }

    /// Takes the rules of a context, for the dialog that shows them and for each change of them in doubt.
    pub(super) fn take_rules(&mut self, context: ContextId, ruled: Result<Ruled, Error>) {
        // The service says only of a context that it doesn't have it.
        let is_gone = ruled.as_ref().is_err_and(Error::is_gone);
        let is_read = ruled.is_ok();
        let seen = self.doubts.see_rules(context, ruled.as_ref().ok());
        self.always.take_rules(context, &ruled);
        if let Some(Dialog::Rules { read, news, .. }) = self.rules_dialog(context) {
            if let (Some(before), Ok(now)) = (read.shown(), &ruled) {
                news.follow(&before.rules.own, &now.rules.own);
            }
            // What was read for a change in doubt is as new for the dialog.
            read.again();
            read.settle(ruled);
        }
        if is_gone {
            for doubt in self.doubts.end_rules_of(context) {
                let name = rule_called(doubt.name());
                self.tell(format!(
                    "The context of {name} is gone, and its rules with it."
                ));
            }
            _ = if context == self.selected {
                self.selected_is_gone()
            } else {
                self.is_gone_now(Target::Context(context))
            };
            return;
        }
        if is_read
            && self.rules_dialog(context).is_some()
            && let Some(Overlay::Dialog(_, trouble)) = &mut self.overlay
        {
            // Nothing is in doubt here any more.
            _ = trouble.take_if(|it| it.may_be_done());
        }
        for seen in seen {
            match seen {
                Seen::Done(doubt) => self.rule_was_done(context, &doubt),
                Seen::NotYet(Some(trouble)) => self.rule_was_not_done(context, trouble),
                Seen::NotYet(None) => {}
            }
        }
    }

    /// The open dialog, where it is that of this context's rules.
    fn rules_dialog(&mut self, context: ContextId) -> Option<&mut Dialog> {
        let dialog = self.dialog_mut()?;
        let is_its = matches!(dialog, Dialog::Rules { context: own, .. } if own.id == context);
        is_its.then_some(dialog)
    }

    /// Tells of a change in doubt that it was done, as its answer would have.
    fn rule_was_done(&mut self, context: ContextId, doubt: &Doubt) {
        let done = match doubt.change() {
            Change::AddRule(..) => "added",
            _ => "removed",
        };
        let done = match doubt.name() {
            Some(rule) => format!("The rule {rule} was {done}."),
            None => format!("The rule was {done}."),
        };
        self.tell(done.clone());
        let Some(dialog) = self.rules_dialog(context) else {
            return;
        };
        let written = match (&*dialog, doubt.change()) {
            (Dialog::Rules { draft, .. }, Change::AddRule(_, rule)) => {
                draft.ready(dialog.tool()).as_ref() == Ok(rule)
            }
            _ => false,
        };
        self.note_of_rules(done);
        if written {
            self.ready_next_rule();
        }
    }

    /// Tells of a change in doubt that it wasn't done, which its notice says by now, and its dialog where that is open.
    fn rule_was_not_done(&mut self, context: ContextId, trouble: Trouble) {
        self.tell(trouble.to_string());
        let is_sending = self.sends_for() == Some(Origin::Dialog);
        if self.rules_dialog(context).is_some()
            && !is_sending
            && let Some(Overlay::Dialog(_, shown)) = &mut self.overlay
        {
            *shown = Some(trouble);
        }
    }

    /// Keeps what was done to the rules in their dialog, for the person to see where they did it.
    pub(super) fn note_of_rules(&mut self, done: String) {
        if let Some(Dialog::Rules { news, .. }) = self.dialog_mut() {
            news.note(Some(done));
        }
    }

    /// Edits the rule being written. Why the last one wasn't added is said no more then: it was of what stood there before.
    pub(super) fn edit_rule(&mut self, edit: RuleEdit) {
        if let Some(Overlay::Dialog(dialog, trouble)) = &mut self.overlay
            && let Dialog::Rules { news, draft, .. } = &mut **dialog
        {
            draft.edit(edit);
            news.note(None);
            _ = trouble.take_if(|it| !it.may_be_done());
        }
    }

    /// Reads the open dialog's rules again, where they are `context`'s.
    pub(super) fn read_rules_of(&mut self, context: ContextId) {
        if let Some(Dialog::Rules { read, .. }) = self.rules_dialog(context) {
            read.again();
        }
    }

    /// Reads the rules again, and readies the form for the next one where its own dialog added this one. The same context's
    /// dialog may have been closed and opened since, and what is written there is another rule.
    pub(super) fn rule_added(&mut self, context: ContextId, from: Origin) {
        self.read_rules_of(context);
        if from == Origin::Dialog {
            self.ready_next_rule();
        }
    }

    /// Empties the form for the next rule once the one written there is added, and goes to its first choice.
    fn ready_next_rule(&mut self) {
        if let Some(Dialog::Rules { draft, .. }) = self.dialog_mut() {
            draft.clear();
            self.request_focus(Focus::Dialog(InDialog::Tool));
        }
    }

    /// Where the first choice is that the rule being written lacks.
    pub(super) fn missing(&self) -> Option<Focus> {
        let dialog = self.dialog().filter(|_| !self.dialog_is_over())?;
        Some(match dialog.missing()? {
            Missing::Tool => Focus::Dialog(InDialog::Tool),
            Missing::Effect => Focus::Dialog(InDialog::Effect),
            Missing::Target => Focus::row(TreeId::Target, self.tree(TreeId::Target)?.current()),
        })
    }

    pub(super) fn go_to_missing(&mut self) {
        if let Some(missing) = self.missing() {
            self.request_focus(missing);
        }
    }

    /// Marks a rule as gone at once, so that nobody removes it twice while the rest is read again.
    pub(super) fn rule_removed(&mut self, context: ContextId, rule: RuleId) {
        if let Some(Dialog::Rules { read, news, .. }) = self.dialog_mut()
            && let Some(ruled) = read.shown_mut()
        {
            let before = ruled.rules.own.clone();
            let is_it = |entry: &Entry<Rule, RuleId>| entry.as_ref().is_ok_and(|it| it.id == rule);
            ruled.rules.own.retain(|entry| !is_it(entry));
            news.follow(&before, &ruled.rules.own);
        }
        self.read_rules_of(context);
    }

    /// What a rule to add or to remove says, as far as the open dialog knows it.
    pub(super) fn rule_named(&self, change: &Change) -> Option<String> {
        let dialog = self.dialog()?;
        match (dialog, change) {
            (Dialog::Rules { draft, .. }, Change::AddRule(_, rule)) => {
                Some(draft.words(rule).to_string())
            }
            (Dialog::Rules { read, .. }, Change::RemoveRule(_, id)) => {
                let ruled = read.shown()?;
                let mut own = ruled.rules.own.iter().flatten();
                let rule = own.find(|it| it.id == *id)?;
                Some(ruled.words(rule).to_string())
            }
            _ => None,
        }
    }
}
