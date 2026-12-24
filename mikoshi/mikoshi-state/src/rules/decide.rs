//! Which of several rules decides a call, in the service's own order.
//!
//! The service alone decides what the agent may do. This follows it only to say of a rule being written that it wouldn't
//! decide. The order is that of `Rules.Decide` in Mikoshi's `sdk/agent/policy.go`, and of `decide` in its
//! `domain/chat/rules.go`, which goes up the contexts. The test of it holds their tests' cases.

use std::cmp::Reverse;

use mikoshi_domain::rules::Effect;

use super::RuleBody;

/// A rule where it stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Standing<'r> {
    /// How many contexts are between the one the call is made in and the one the rule is on.
    pub above: usize,
    /// The rule.
    pub rule: RuleBody<'r>,
}

/// A call of a tool, as far as a rule tells it from another.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Call<'c> {
    /// The tool.
    pub tool: &'c str,
    /// An argument of its, and the value in it. A call without one is matched only by the rules on every call of the tool.
    pub with: Option<(&'c str, &'c str)>,
}

impl Standing<'_> {
    fn matches(&self, call: &Call<'_>) -> bool {
        let is_about = match self.rule.only {
            None => true,
            Some((argument, values)) => call.with.is_some_and(|(own, value)| {
                own == argument && values.iter().any(|it| it.as_str() == value)
            }),
        };
        self.rule.tool == call.tool && is_about
    }
}

/// The place among `rules` of the one that decides `call`, or `None` where the tool's default does.
///
/// Any deny wins, wherever it is. Otherwise the nearest context with a rule for the call decides: there a rule on an argument
/// comes before one on every call, and then ask before allow. Of several that come to the same, the first is named.
/// One whose effect this client doesn't know decides nothing here.
pub fn decide(rules: &[Standing<'_>], call: &Call<'_>) -> Option<usize> {
    let matching = rules.iter().enumerate().filter(|(_, it)| it.matches(call));
    let known = matching.filter(|(_, it)| !matches!(it.rule.effect, Effect::Unknown(_)));
    let first = known.min_by_key(|(_, it)| {
        let is_deny = *it.rule.effect == Effect::Deny;
        let is_ask = *it.rule.effect == Effect::Ask;
        // Among denies the first is as good as any.
        let place = (!is_deny).then_some((it.above, Reverse(it.rule.only.is_some()), !is_ask));
        (!is_deny, place)
    });
    first.map(|(at, _)| at)
}
