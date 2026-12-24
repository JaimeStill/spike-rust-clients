//! A tool rule while a person writes it.

use mikoshi_domain::rules::{Effect, NewRule, Tool};

use crate::command::{Refusal, RuleEdit};
use crate::picker::Picker;
use crate::ruled::RuleWords;

/// A rule being written.
#[derive(Debug, Clone, PartialEq)]
pub struct RuleDraft {
    tool: Option<String>,
    /// None is chosen for the person: to allow is to be asked no more.
    effect: Option<Effect>,
    /// It counts for a tool whose rules are about one context alone, and is kept while another is chosen.
    target: Picker,
}

impl RuleDraft {
    /// One with nothing chosen.
    pub fn new() -> Self {
        Self {
            tool: None,
            effect: None,
            target: Picker::new(),
        }
    }

    /// The tool's name, once one is chosen.
    pub fn tool(&self) -> Option<&str> {
        self.tool.as_deref()
    }

    /// What becomes of the calls, once it is chosen.
    pub fn effect(&self) -> Option<&Effect> {
        self.effect.as_ref()
    }

    /// The context it is about, as it is chosen.
    pub fn target(&self) -> &Picker {
        &self.target
    }

    pub(crate) fn target_mut(&mut self) -> &mut Picker {
        &mut self.target
    }

    pub(crate) fn edit(&mut self, edit: RuleEdit) {
        match edit {
            RuleEdit::Tool(tool) => self.tool = Some(tool),
            RuleEdit::Effect(effect) => self.effect = Some(effect),
            RuleEdit::Target(context) => self.target.choose(context),
        }
    }

    /// Readies it for the next rule, which has the same effect until another is chosen.
    pub(crate) fn clear(&mut self) {
        self.tool = None;
        self.target.unchoose();
    }

    /// What `rule` says, made of this, with the context it is about by its path.
    pub(crate) fn words(&self, rule: &NewRule) -> RuleWords {
        let target = self.target.chosen().filter(|target| {
            let mut values = rule.only.iter().flat_map(|(_, values)| values);
            values.any(|it| *it == target.id.to_string())
        });
        RuleWords::of_new(rule, target.map(|it| it.to_string()).as_deref())
    }

    /// The rule for `tool`, which is the chosen one as the service has it, or what is missing.
    pub(crate) fn ready(&self, tool: Option<&Tool>) -> Result<NewRule, Refusal> {
        let missing = |what: &str| Refusal::Unfinished(what.to_owned());
        let tool = tool.ok_or_else(|| missing("Choose a tool."))?;
        let effect = self.effect.clone();
        let effect = effect.ok_or_else(|| missing("Choose what becomes of its calls."))?;
        let only = match &tool.key {
            None => None,
            Some(key) => {
                let target = self.target.chosen();
                let target = target.ok_or_else(|| missing("Choose a context."))?;
                Some((key.clone(), vec![target.id.to_string()]))
            }
        };
        Ok(NewRule {
            tool: tool.name.clone(),
            only,
            effect,
        })
    }
}

impl Default for RuleDraft {
    fn default() -> Self {
        Self::new()
    }
}
