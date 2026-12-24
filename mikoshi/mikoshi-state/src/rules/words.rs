//! How a rule and its effect are said.

use std::fmt;

use mikoshi_domain::hidden::marked_strictly;
use mikoshi_domain::id::ContextId;
use mikoshi_domain::rules::{Effect, TARGET};

use super::RuleBody;
use crate::handed::shown;

/// A rule in words, in its parts, so that each can be drawn as what it is. Together they read
/// `allow start_subagent when target is share/psyops`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuleWords {
    /// What becomes of the calls.
    pub effect: String,
    /// The tool.
    pub tool: String,
    /// Which argument the calls are told by and the values it has in them, or `None` for every call.
    pub only: Option<(String, String)>,
}

impl fmt::Display for RuleWords {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} {}", self.effect, self.calls())
    }
}

impl RuleWords {
    /// Which calls it is about, such as `start_subagent when target is share/psyops`.
    pub fn calls(&self) -> String {
        match &self.only {
            Some((argument, values)) => format!("{} when {argument} is {values}", self.tool),
            None => self.tool.clone(),
        }
    }

    /// Those of a rule, each context it is about by what `name` says of it. One that has no name has its id, and is said to
    /// be so, since nobody can tell from that what the rule lets happen where.
    pub(crate) fn of(rule: RuleBody<'_>, name: impl Fn(ContextId) -> Option<String>) -> Self {
        let only = rule.only.map(|(argument, values)| {
            let said = |value: &String| match value.parse().ok().filter(|_| argument == TARGET) {
                None => marked_strictly(value),
                Some(id) => match name(id) {
                    Some(name) => shown(&name),
                    None => format!("{} (gone, or can't be read)", marked_strictly(value)),
                },
            };
            let values: Vec<String> = values.iter().map(said).collect();
            (marked_strictly(argument), values.join(" or "))
        });
        Self {
            effect: marked_strictly(rule.effect.as_str()),
            tool: marked_strictly(rule.tool),
            only,
        }
    }
}

/// What an effect is called where it is chosen, so that nobody has to know what the word does.
pub fn in_full(effect: &Effect) -> String {
    match effect {
        Effect::Allow => "Allow without asking".to_owned(),
        Effect::Ask => "Ask each time".to_owned(),
        Effect::Deny => "Deny".to_owned(),
        Effect::Unknown(_) => marked_strictly(effect.as_str()),
    }
}

/// What becomes of a tool's calls that no rule is about, where this is its default.
pub fn by_default(effect: &Effect) -> String {
    match effect {
        Effect::Allow => "Allowed when no rule decides.".to_owned(),
        Effect::Ask => "Asks when no rule decides.".to_owned(),
        Effect::Deny => "Denied when no rule decides.".to_owned(),
        Effect::Unknown(_) => format!(
            "When no rule decides: {}.",
            marked_strictly(effect.as_str())
        ),
    }
}
