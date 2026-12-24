//! The tool rules that hold in a context, as they were read.

use mikoshi_domain::contexts::{Context, Path};
use mikoshi_domain::entry::Entry;
use mikoshi_domain::id::{ContextId, RuleId};
use mikoshi_domain::rules::{NewRule, Rule, RuleSet, Tool};

use super::{Call, RuleBody, RuleWords, Standing, decide};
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

/// A rule that decides in place of another.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Outdone {
    /// It, in words.
    pub rule: RuleWords,
    /// The context above that it is on, by name, or `None` where it is on the context itself.
    pub on: Option<String>,
}

/// The ids of rules, those that can't be read among them where that much could be.
pub(super) fn ids(rules: &[Entry<Rule, RuleId>]) -> impl Iterator<Item = RuleId> {
    let id = |rule: &Entry<Rule, RuleId>| match rule {
        Ok(rule) => Some(rule.id),
        Err(unread) => unread.id,
    };
    rules.iter().filter_map(id)
}

impl Ruled {
    /// A rule in words, each context it names by its path.
    pub fn words(&self, rule: &Rule) -> RuleWords {
        RuleWords::of(rule.into(), |id| self.path(id).map(path_label))
    }

    /// The rules of the contexts above, by context, in the service's order: the nearest first.
    pub fn groups(&self) -> Vec<RuleGroup<'_>> {
        let mut groups: Vec<RuleGroup<'_>> = Vec::new();
        for rule in self.rules.inherited.iter().flatten() {
            match groups.iter_mut().find(|it| it.context == rule.context) {
                Some(group) => group.rules.push(rule),
                None => groups.push(RuleGroup {
                    context: rule.context,
                    name: self.named(rule.context),
                    rules: vec![rule],
                }),
            }
        }
        groups
    }

    /// Whether the context itself has a rule that says the same as `new`, so that another would change nothing.
    pub(crate) fn has(&self, new: &NewRule) -> bool {
        let new = RuleBody::from(new);
        let mut own = self.rules.own.iter().flatten();
        own.any(|own| RuleBody::from(own) == new)
    }

    /// Whether the context itself has this rule, which may be one that can't be read.
    pub(crate) fn lists(&self, id: RuleId) -> bool {
        ids(&self.rules.own).any(|own| own == id)
    }

    /// The rule that decides in place of `new`, were that added to the context: of every call that `new` is about.
    pub(crate) fn outdone(&self, new: &NewRule) -> Option<Outdone> {
        let own = self.rules.own.iter().flatten().map(|rule| (0, rule));
        let groups = self.groups();
        let above = groups.iter().enumerate();
        let above = above.flat_map(|(at, it)| it.rules.iter().map(move |rule| (at + 1, *rule)));
        let there: Vec<(usize, &Rule)> = own.chain(above).collect();
        let standing = there.iter().map(|(above, rule)| Standing {
            above: *above,
            rule: RuleBody::from(*rule),
        });
        // Last, so that one that comes to the same is named, which was there before.
        let new = RuleBody::from(new);
        let last = Standing {
            above: 0,
            rule: new,
        };
        let standing: Vec<Standing<'_>> = standing.chain([last]).collect();
        let call = |with| Call {
            tool: new.tool,
            with,
        };
        let calls: Vec<Call<'_>> = match new.only {
            None => vec![call(None)],
            Some((argument, values)) => {
                let values = values.iter();
                let values = values.map(|value| call(Some((argument, value.as_str()))));
                values.collect()
            }
        };
        let deciders = calls.iter().filter_map(|call| decide(&standing, call));
        let deciders: Vec<usize> = deciders.collect();
        // The new one is past the end of those there are.
        let all: Option<Vec<_>> = deciders.iter().map(|at| there.get(*at)).collect();
        let (above, rule) = all?.first().copied()?;
        Some(Outdone {
            rule: self.words(rule),
            on: (*above > 0).then(|| self.named(rule.context)),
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

    /// What a context is called: its path, or its id where that can't be read.
    fn named(&self, context: ContextId) -> String {
        let path = self.path(context).map(path_label);
        path.map_or_else(|| context.to_string(), |it| shown(&it))
    }

    fn path(&self, context: ContextId) -> Option<&Path> {
        let mut paths = self.paths.iter();
        paths.find(|(id, _)| *id == context).map(|(_, path)| path)
    }
}
