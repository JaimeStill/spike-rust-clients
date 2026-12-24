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
use crate::focus::{Focus, InDialog};
use crate::kit::load::Load;
use crate::request::Trouble;
use crate::rule::RuleDraft;
use crate::rule_news::RuleNews;
use crate::ruled::Ruled;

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
            news: RuleNews::default(),
            draft: RuleDraft::new(),
        });
    }

    pub(super) fn take_rules(&mut self, ruled: Result<Ruled, Error>) {
        let selected = self.selected;
        let Some(Dialog::Rules {
            context,
            read,
            news,
            ..
        }) = self.dialog_mut()
        else {
            return;
        };
        // The service says only of a context that it doesn't have it.
        let is_gone = ruled.as_ref().is_err_and(Error::is_gone) && context.id == selected;
        let learnt = ruled.as_ref().ok().and_then(|now| {
            if let Some(before) = read.shown() {
                news.follow(&before.rules.own, &now.rules.own);
            }
            news.learn(now)
        });
        read.settle(ruled);
        if is_gone {
            _ = self.selected_is_gone();
        } else if let Some((change, is_done)) = learnt {
            self.rules_learnt(&change, is_done);
        }
    }

    /// Says what became of a change of the rules whose answer was lost, now that they were read again.
    fn rules_learnt(&mut self, change: &Change, is_done: bool) {
        let Some(Overlay::Dialog(dialog, trouble)) = &mut self.overlay else {
            return;
        };
        // Where another dialog sent it, a notice says of it that nobody knows.
        if !trouble.as_ref().is_some_and(Trouble::may_be_done) {
            return;
        }
        let is_added = matches!(change, Change::AddRule(..));
        if !is_done {
            *trouble = Some(if is_added {
                Trouble::NotAdded
            } else {
                Trouble::NotRemoved
            });
            let told = self.trouble().unwrap_or_default();
            self.tell(told);
            return;
        }
        *trouble = None;
        let written = match (&mut **dialog, change) {
            (Dialog::Rules { read, draft, .. }, Change::AddRule(_, rule)) => {
                let tool = read.shown().and_then(|it| it.tool(&rule.tool));
                let is_it = draft.ready(tool).as_ref() == Ok(rule);
                is_it.then_some(draft)
            }
            _ => None,
        };
        if let Some(draft) = written {
            draft.clear();
        }
        let done = if is_added {
            "The rule was added."
        } else {
            "The rule was removed."
        };
        self.note_of_rules(done.to_owned());
        self.tell(done.to_owned());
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
    fn read_rules_of(&mut self, context: ContextId) {
        if let Some(Dialog::Rules {
            context: subject,
            read,
            ..
        }) = self.dialog_mut()
            && subject.id == context
        {
            read.again();
        }
    }

    /// Reads the rules again, and readies the form for the next one where its own dialog added this one. The same context's
    /// dialog may have been closed and opened since, and what is written there is another rule.
    pub(super) fn rule_added(&mut self, context: ContextId, from: Origin) {
        self.read_rules_of(context);
        if from == Origin::Dialog
            && let Some(Dialog::Rules { draft, .. }) = self.dialog_mut()
        {
            draft.clear();
            self.request_focus(Focus::Dialog(InDialog::Tool));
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

    /// Reads the rules again after a change of them failed, and holds back another where nobody knows whether this one was
    /// done: the service takes the same rule twice.
    pub(super) fn rule_failed(&mut self, change: &Change, trouble: &Trouble) {
        let (Change::AddRule(context, _) | Change::RemoveRule(context, _)) = change else {
            return;
        };
        self.read_rules_of(*context);
        if let Some(Dialog::Rules {
            context: subject,
            news,
            ..
        }) = self.dialog_mut()
            && subject.id == *context
            && trouble.may_be_done()
        {
            news.doubt(change.clone());
        }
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
