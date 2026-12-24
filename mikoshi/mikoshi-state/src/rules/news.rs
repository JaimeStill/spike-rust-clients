//! What became of a context's own rules while their dialog is open: which went since, and what was done last here.
//!
//! The rules there are now are [`Ruled`](super::Ruled)'s, which it is handed and doesn't keep.

use std::collections::HashSet;

use mikoshi_domain::entry::{Entry, Unreadable};
use mikoshi_domain::id::RuleId;
use mikoshi_domain::rules::Rule;

use super::ruled::ids;

type Own = [Entry<Rule, RuleId>];

/// What became of the rules since the dialog opened.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct RuleNews {
    /// The rules that went, each with its place among all that are listed, from the first.
    gone: Vec<(usize, Rule)>,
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

    /// Takes the rules as they are `now`, after they were `before`: those that went keep their places. One that can't be read
    /// any more hasn't gone. Where even its id can't be, it may be any that isn't there, so none is said to have gone.
    pub(crate) fn follow(&mut self, before: &Own, now: &Own) {
        let is_nameless =
            |it: &Entry<Rule, RuleId>| matches!(it, Err(unread) if unread.id.is_none());
        let there: HashSet<RuleId> = if now.iter().any(is_nameless) {
            let gone = self.gone.iter().map(|(_, rule)| rule.id);
            let gone: HashSet<RuleId> = gone.collect();
            ids(now)
                .chain(ids(before).filter(|id| !gone.contains(id)))
                .collect()
        } else {
            ids(now).collect()
        };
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
}

fn there(rule: &Entry<Rule, RuleId>) -> RuleRow<'_> {
    RuleRow {
        rule: rule.as_ref(),
        is_gone: false,
    }
}
