//! What a rule says, whether or not the service has it.

use mikoshi_domain::rules::{Effect, NewRule, Rule};

/// Which calls a rule is about, and what becomes of them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RuleBody<'r> {
    /// The tool.
    pub tool: &'r str,
    /// The argument it is about and the values it has in it, or `None` for every call of the tool.
    pub only: Option<(&'r str, &'r [String])>,
    /// What becomes of the calls.
    pub effect: &'r Effect,
}

impl<'r> From<&'r Rule> for RuleBody<'r> {
    fn from(rule: &'r Rule) -> Self {
        let argument = rule.argument.as_deref();
        Self {
            tool: &rule.tool,
            only: argument.map(|argument| (argument, rule.values.as_slice())),
            effect: &rule.effect,
        }
    }
}

impl<'r> From<&'r NewRule> for RuleBody<'r> {
    fn from(rule: &'r NewRule) -> Self {
        let only = rule.only.as_ref();
        Self {
            tool: &rule.tool,
            only: only.map(|(argument, values)| (argument.as_str(), values.as_slice())),
            effect: &rule.effect,
        }
    }
}
