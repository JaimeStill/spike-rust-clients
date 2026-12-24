//! A tool rule while a person writes it.

use std::fmt;

use mikoshi_domain::rules::{Effect, NewRule, Tool};

use super::RuleWords;
use crate::command::RuleEdit;
use crate::picker::Picker;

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

    /// Readies it for the next rule, with nothing chosen: what became of the last one's calls isn't what the next is to do.
    pub(crate) fn clear(&mut self) {
        self.tool = None;
        self.effect = None;
        self.target.unchoose();
    }

    /// What `rule` says, made of this, with the context it is about by its path.
    pub(crate) fn words(&self, rule: &NewRule) -> RuleWords {
        let target = self.target.chosen();
        let named = |id| target.as_ref().filter(|it| it.id == id);
        RuleWords::of(rule.into(), |id| named(id).map(ToString::to_string))
    }

    /// The rule for `tool`, which is the chosen one as the service has it, or the first thing to choose still.
    pub(crate) fn ready(&self, tool: Option<&Tool>) -> Result<NewRule, Missing> {
        let tool = tool.ok_or(Missing::Tool)?;
        let effect = self.effect.clone();
        let effect = effect.ok_or(Missing::Effect)?;
        let only = match &tool.key {
            None => None,
            Some(key) => {
                let target = self.target.chosen();
                let target = target.ok_or(Missing::Target)?;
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

/// What a rule lacks before it can be added, in the order it is chosen in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Missing {
    Tool,
    Effect,
    Target,
}

impl fmt::Display for Missing {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Tool => "Choose a tool.",
            Self::Effect => "Choose what becomes of its calls.",
            Self::Target => "Choose a context.",
        })
    }
}
