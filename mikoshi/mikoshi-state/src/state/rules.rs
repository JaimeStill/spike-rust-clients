//! Tool rules: the dialog that lists those of the selected context, and writing and removing one.

use mikoshi_domain::error::Error;
use mikoshi_domain::id::{ContextId, RuleId};
use mikoshi_domain::rules::Effect;

use super::State;
use crate::command::{Refusal, RuleEdit};
use crate::dialog::{Dialog, RuleDraft};
use crate::focus::{Focus, InDialog};
use crate::kit::load::Load;
use crate::request::Ruled;
use crate::tree::{RowKey, Tree};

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
            draft: RuleDraft {
                tool: None,
                effect: Effect::Allow,
                target: None,
                tree: Tree::new(),
            },
        });
    }

    pub(super) fn take_rules(&mut self, ruled: Result<Ruled, Error>) {
        if let Some(Dialog::Rules { read, .. }) = self.dialog_mut() {
            read.settle(ruled);
        }
    }

    pub(super) fn edit_rule(&mut self, edit: RuleEdit) {
        let Some(Dialog::Rules { draft, .. }) = self.dialog_mut() else {
            return;
        };
        match edit {
            RuleEdit::Tool(tool) => draft.tool = Some(tool),
            RuleEdit::Effect(effect) => draft.effect = effect,
            RuleEdit::Target(context) => {
                draft.target = Some(context);
                draft.tree.go_to(RowKey::Context(context));
            }
        }
    }

    /// Readies the form for the next rule, and reads the rules again. Without `was_added`, what was written
    /// stays.
    pub(super) fn rules_changed(&mut self, context: ContextId, was_added: bool) {
        let Some(Dialog::Rules {
            context: subject,
            read,
            draft,
        }) = self.dialog_mut()
        else {
            return;
        };
        if subject.id != context {
            return;
        }
        read.again();
        if was_added {
            draft.tool = None;
            draft.target = None;
            self.request_focus(Focus::Dialog(InDialog::Tool));
        }
    }

    /// Leaves out a rule that is gone, so that nobody removes it twice while the rest is read again.
    pub(super) fn rule_removed(&mut self, context: ContextId, rule: RuleId) {
        if let Some(Dialog::Rules { read, .. }) = self.dialog_mut()
            && let Some(ruled) = read.shown_mut()
        {
            let is_it = |id: &RuleId| *id == rule;
            let own = &mut ruled.rules.own;
            own.retain(|entry| !entry.as_ref().is_ok_and(|held| is_it(&held.id)));
        }
        self.rules_changed(context, false);
    }
}
