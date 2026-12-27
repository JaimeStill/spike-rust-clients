//! Made-up tool rules, for the dialog that lists, adds and removes them.

use crate::client::Client;
use crate::contexts::name_of;
use mikoshi_domain::contexts::Path;
use mikoshi_domain::error::Error;
use mikoshi_domain::id::ContextId;
use mikoshi_domain::rules::Effect;
use mikoshi_domain::rules::{Rule, RuleSet};
use mikoshi_state::command::{Change, Command as Asked, RuleEdit};
use mikoshi_state::dialog::Dialog;
use mikoshi_state::focus::{Focus, InDialog};
use mikoshi_state::request::{Answer, Outcome, Trouble};
use mikoshi_state::rules::Ruled;
use mikoshi_state::tree::TreeId;
use native_core::error::Error as ServiceError;
use std::cell::RefCell;

/// How the dialog of tool rules stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Ruling {
    /// Rules of the context's own and of two above it, one of which can't be read.
    Some,
    /// None at all.
    Nothing,
    /// They are read still.
    Reading,
    /// They can't be read.
    Failed,
    /// They were read, and couldn't be again.
    Old,
    /// The same, with a rule written.
    OldWritten,
    /// The same, and they are tried again.
    Trying,
    /// One of them was removed.
    Removed,
    /// A rule about a context with a long name is written.
    Written,
    /// One is written that another of the context's decides in place of.
    Outdone,
    /// The first of these, which the service refused.
    Refused,
}

/// The made-up rules, each with its number, the context it is on, its effect, its tool, and which context it is about. A
/// context of no number was deleted since.
type Made = (u64, u64, &'static str, &'static str, Option<u64>);

const DELETED: u64 = 90;

/// The rules on the context that shows, by its number, and on those above it.
fn some(on: u64, above: &[u64]) -> Vec<Made> {
    let mut made = vec![
        (1, on, "allow", "search", None),
        (2, on, "ask", "extract", None),
        (3, on, "allow", "start_subagent", Some(12)),
        (4, on, "deny", "start_subagent", Some(DELETED)),
    ];
    if let Some(nearest) = above.first() {
        made.push((5, *nearest, "deny", "save_analysis", None));
        made.push((6, *nearest, "sometimes", "list", None));
    }
    if let Some(last) = above.last() {
        made.push((7, *last, "ask", "search", None));
    }
    made
}

const TOOLS: &str = r#"[
    {"name":"search","default":"allow"}, {"name":"list","default":"allow"}, {"name":"read","default":"allow"},
    {"name":"history","default":"allow"}, {"name":"extract","default":"allow"},
    {"name":"save_analysis","default":"ask"}, {"name":"start_subagent","default":"ask","key":"target"},
    {"name":"relay_to_subagent","default":"allow"}, {"name":"stop_subagent","default":"allow"}]"#;

/// The rules that the made-up service has.
pub(crate) struct Kept {
    ruling: Option<Ruling>,
    /// Those of the context's own, once they were asked for.
    own: RefCell<Option<Vec<Rule>>>,
}

impl Kept {
    pub(crate) fn new(ruling: Option<Ruling>) -> Self {
        let own = RefCell::default();
        Self { ruling, own }
    }

    /// The rules of a context, `way` down from the root.
    pub(crate) fn read(&self, way: &[u64], path: impl Fn(u64) -> Option<Path>) -> Option<Answer> {
        let ruling = self.ruling?;
        let (on, above) = way.split_first()?;
        let made = match ruling {
            Ruling::Reading => return None,
            Ruling::Failed => {
                let lost = ServiceError::Network("the connection was lost".to_owned());
                return Some(Answer::Rules(Box::new(Err(Error::Service(lost)))));
            }
            Ruling::Nothing => Vec::new(),
            _ => some(*on, above),
        };
        let rules = |is_own: bool| {
            let rules = made.iter().filter(move |it| (it.1 == *on) == is_own);
            rules.filter_map(rule)
        };
        let mut own = self.own.borrow_mut();
        let own = own.get_or_insert_with(|| rules(true).collect());
        let mut named: Vec<u64> = made
            .iter()
            .flat_map(|it| [Some(it.1), it.4])
            .flatten()
            .collect();
        named.sort_unstable();
        named.dedup();
        let named = named.into_iter().filter(|it| *it != DELETED);
        let paths = named.filter_map(|it| Some((name_of(it)?, path(it)?)));
        let ruled = Ruled {
            rules: RuleSet {
                own: own.iter().cloned().map(Ok).collect(),
                inherited: rules(false).map(Ok).collect(),
            },
            tools: serde_json::from_str::<Vec<_>>(TOOLS)
                .ok()?
                .into_iter()
                .map(Ok)
                .collect(),
            paths: paths.collect(),
        };
        Some(Answer::Rules(Box::new(Ok(ruled))))
    }

    /// Adds or removes one, as the service does.
    pub(crate) fn change(&self, change: &Change) -> Option<Answer> {
        let mut own = self.own.borrow_mut();
        let own = own.as_mut()?;
        let outcome = match change {
            Change::AddRule(..) if self.ruling == Some(Ruling::Refused) => {
                let why =
                    "invalid chat request: rule (tool \"start_subagent\"): the model took it away";
                return Some(Answer::Change(Err(Trouble::Failed(
                    crate::session::refused(400, why),
                ))));
            }
            Change::AddRule(on, new) => {
                let about = new.only.as_ref().and_then(|(_, values)| values.first());
                let number = 50 + own.len() as u64;
                let rule = parsed(number, *on, new.effect.as_str(), &new.tool, about)?;
                own.push(rule.clone());
                Outcome::RuleAdded(Box::new(rule))
            }
            Change::RemoveRule(_, id) => {
                own.retain(|it| it.id != *id);
                Outcome::RuleRemoved
            }
            _ => return None,
        };
        Some(Answer::Change(Ok(outcome)))
    }
}

fn rule(made: &Made) -> Option<Rule> {
    let (number, on, effect, tool, about) = *made;
    let about = about.and_then(name_of).map(|it| it.to_string());
    parsed(number, name_of(on)?, effect, tool, about.as_ref())
}

fn parsed(
    number: u64,
    on: ContextId,
    effect: &str,
    tool: &str,
    about: Option<&String>,
) -> Option<Rule> {
    let rule = serde_json::json!({
        "id": format!("00000000-0000-0000-0002-{number:012}"),
        "context_id": on.to_string(),
        "tool": tool,
        "argument": about.map(|_| "target"),
        "values": about.into_iter().collect::<Vec<_>>(),
        "effect": effect,
        "created_at": "2026-12-20T09:00:00Z",
    });
    serde_json::from_value(rule).ok()
}

impl Client {
    /// Has the open dialog of tool rules stand like this.
    pub(crate) fn rule(&mut self, ruling: Ruling) {
        match ruling {
            Ruling::Removed => {
                let rows = self.state().dialog().and_then(Dialog::rule_rows);
                let second = rows.and_then(|rows| Some(rows.get(1)?.rule.ok()?.id));
                if let Some(id) = second {
                    self.click(&Focus::Dialog(InDialog::RemoveRule(id)));
                }
            }
            Ruling::Outdone => {
                self.ask(Asked::EditRule(RuleEdit::Tool("extract".to_owned())));
                self.ask(Asked::EditRule(RuleEdit::Effect(Effect::Allow)));
            }
            Ruling::Written | Ruling::Refused | Ruling::OldWritten | Ruling::Trying => {
                let tool = RuleEdit::Tool("start_subagent".to_owned());
                self.ask(Asked::EditRule(tool));
                self.ask(Asked::EditRule(RuleEdit::Effect(Effect::Allow)));
                for above in [1, 8].into_iter().filter_map(name_of) {
                    self.ask(Asked::Expand(TreeId::Target, above));
                }
                if let Some(about) = name_of(13) {
                    self.ask(Asked::EditRule(RuleEdit::Target(about)));
                }
                if ruling == Ruling::Refused {
                    self.click(&Focus::Dialog(InDialog::Confirm));
                }
            }
            Ruling::Some | Ruling::Nothing | Ruling::Old => {}
            Ruling::Reading | Ruling::Failed => {}
        }
    }
}
