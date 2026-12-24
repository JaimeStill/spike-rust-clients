//! What became of a context's own rules while their dialog is open: which went since, and whether the last change of them
//! was done, where no answer said so.
//!
//! It owns these facts, and what was done last here. The rules there are now are [`Ruled`](crate::ruled::Ruled)'s, which it is handed and doesn't keep.

use std::collections::HashSet;

use mikoshi_domain::entry::{Entry, Unreadable};
use mikoshi_domain::id::RuleId;
use mikoshi_domain::rules::Rule;

use crate::command::Change;
use crate::ruled::Ruled;

type Own = [Entry<Rule, RuleId>];

/// What became of the rules since the dialog opened.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct RuleNews {
    /// The rules that went, each with its place among all that are listed, from the first.
    gone: Vec<(usize, Rule)>,
    /// The last change, while nobody knows whether it was done.
    doubt: Option<Change>,
    /// What was done last here, until the person writes on.
    done: Option<String>,
}

/// A rule in the dialog's list.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RuleRow<'r> {
    /// The rule, or why it can't be read.
    pub rule: Result<&'r Rule, &'r Unreadable<RuleId>>,
    /// Whether it went since the dialog opened. It keeps its place, so that no other rule comes under a pointer that is
    /// about to press its button again.
    pub is_gone: bool,
}

impl RuleNews {
    /// The list: the rules there are, and among them those that went, each where it was.
    pub(crate) fn rows<'r>(&'r self, own: &'r Own) -> Vec<RuleRow<'r>> {
        let mut rows: Vec<RuleRow<'r>> = own.iter().map(there).collect();
        for (at, rule) in &self.gone {
            let gone = RuleRow {
                rule: Ok(rule),
                is_gone: true,
            };
            rows.insert((*at).min(rows.len()), gone);
        }
        rows
    }

    /// Takes the rules as they are `now`, after they were `before`: those that went keep their places.
    pub(crate) fn follow(&mut self, before: &Own, now: &Own) {
        let there: HashSet<RuleId> = now.iter().flatten().map(|it| it.id).collect();
        let rows = self.rows(before).into_iter().enumerate();
        let gone = rows.filter_map(|(at, row)| Some((at, row.rule.ok()?.clone())));
        self.gone = gone.filter(|(_, rule)| !there.contains(&rule.id)).collect();
    }

    /// Notes what was done last here, or that the person writes on.
    pub(crate) fn note(&mut self, done: Option<String>) {
        self.done = done;
    }

    /// What was done last here, while the person hasn't written on.
    pub(crate) fn done(&self) -> Option<&str> {
        self.done.as_deref()
    }

    /// Notes that nobody knows whether `change` was done.
    pub(crate) fn doubt(&mut self, change: Change) {
        self.doubt = Some(change);
    }

    /// Whether a rule may have been added that the list doesn't have yet.
    pub(crate) fn may_have_added(&self) -> bool {
        matches!(self.doubt, Some(Change::AddRule(..)))
    }

    /// Learns from the rules, read since, whether the change in doubt was done, and returns it with that.
    pub(crate) fn learn(&mut self, now: &Ruled) -> Option<(Change, bool)> {
        let change = self.doubt.take()?;
        let is_done = match &change {
            Change::AddRule(_, rule) => now.has(rule),
            Change::RemoveRule(_, id) => {
                let mut own = now.rules.own.iter().flatten();
                own.all(|it| it.id != *id)
            }
            _ => return None,
        };
        Some((change, is_done))
    }
}

fn there(rule: &Entry<Rule, RuleId>) -> RuleRow<'_> {
    RuleRow {
        rule: rule.as_ref(),
        is_gone: false,
    }
}
