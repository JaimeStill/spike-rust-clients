//! The tool rules that hold in a context, as they were read, and how each is said.

use std::fmt;

use mikoshi_domain::contexts::{Context, Path};
use mikoshi_domain::entry::Entry;
use mikoshi_domain::id::ContextId;
use mikoshi_domain::rules::{NewRule, Rule, RuleSet, Tool};

use crate::focus::path_label;
use crate::handed::shown;

/// The tool rules that hold in a context, with what it takes to show and to add them.
#[derive(Debug, Clone, PartialEq)]
pub struct Ruled {
    /// The rules.
    pub rules: RuleSet,
    /// The tools a rule can be about.
    pub tools: Vec<Entry<Tool, String>>,
    /// The way down to each context a rule is on or names. One that can't be read is left out.
    pub paths: Vec<(ContextId, Path)>,
}

/// The rules of one context above, in the order they were added.
#[derive(Debug, Clone, PartialEq)]
pub struct RuleGroup<'r> {
    /// The context they are on.
    pub context: ContextId,
    /// What that is called: its path, or its id where that can't be read.
    pub name: String,
    /// The rules.
    pub rules: Vec<&'r Rule>,
}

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
        write!(f, "{} {}", self.effect, self.tool)?;
        match &self.only {
            Some((argument, values)) => write!(f, " when {argument} is {values}"),
            None => Ok(()),
        }
    }
}

impl RuleWords {
    /// Those of a rule to add, whose one value `target` names where it is a context.
    pub(crate) fn of_new(rule: &NewRule, target: Option<&str>) -> Self {
        let only = rule.only.as_ref().map(|(argument, values)| {
            let values = target.map_or_else(|| values.join(" or "), str::to_owned);
            (shown(argument), shown(&values))
        });
        Self {
            effect: rule.effect.as_str().to_owned(),
            tool: shown(&rule.tool),
            only,
        }
    }
}

impl Ruled {
    /// A rule in words, each context it names by its path. One whose path can't be read has its id, and is said to be so,
    /// since nobody can tell from that what the rule lets happen where.
    pub fn words(&self, rule: &Rule) -> RuleWords {
        let named = |value: &String| match rule.targets().find(|it| it.to_string() == *value) {
            Some(target) => match self.path(target) {
                Some(path) => shown(&path_label(path)),
                None => format!("{value} (gone, or can't be read)"),
            },
            None => shown(value),
        };
        let only = rule.argument.as_ref().map(|argument| {
            let values: Vec<String> = rule.values.iter().map(named).collect();
            (shown(argument), values.join(" or "))
        });
        RuleWords {
            effect: shown(rule.effect.as_str()),
            tool: shown(&rule.tool),
            only,
        }
    }

    /// The rules of the contexts above, by context, in the service's order: the nearest first.
    pub fn groups(&self) -> Vec<RuleGroup<'_>> {
        let mut groups: Vec<RuleGroup<'_>> = Vec::new();
        for rule in self.rules.inherited.iter().flatten() {
            match groups.iter_mut().find(|it| it.context == rule.context) {
                Some(group) => group.rules.push(rule),
                None => {
                    let path = self.path(rule.context).map(path_label);
                    groups.push(RuleGroup {
                        context: rule.context,
                        name: path.map_or_else(|| rule.context.to_string(), |it| shown(&it)),
                        rules: vec![rule],
                    });
                }
            }
        }
        groups
    }

    /// Whether the context itself has a rule that says the same as `new`, so that another would change nothing.
    pub(crate) fn has(&self, new: &NewRule) -> bool {
        self.rules.own.iter().flatten().any(|own| {
            let only = own.argument.as_ref().map(|it| (it, &own.values));
            let is_same = only
                == new
                    .only
                    .as_ref()
                    .map(|(argument, values)| (argument, values));
            own.tool == new.tool && own.effect == new.effect && is_same
        })
    }

    /// A tool, by its name.
    pub(crate) fn tool(&self, name: &str) -> Option<&Tool> {
        self.tools.iter().flatten().find(|tool| tool.name == name)
    }

    /// Whether a context is one that a rule is on or names, or is above one: what it is called or where it is shows here.
    pub(crate) fn mentions(&self, context: ContextId) -> bool {
        let ways = self.paths.iter().flat_map(|(_, path)| path.contexts());
        ways.map(Context::id).any(|it| it == context)
    }

    fn path(&self, context: ContextId) -> Option<&Path> {
        let mut paths = self.paths.iter();
        paths.find(|(id, _)| *id == context).map(|(_, path)| path)
    }
}
