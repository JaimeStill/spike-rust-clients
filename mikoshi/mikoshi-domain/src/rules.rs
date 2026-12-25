//! Tool rules: which calls of the agent's tools run, which are refused, and which wait for a person.

use native_core::request::Write;
use native_http::client::Client;
use serde::{Deserialize, Serialize};

use crate::entry::{Entry, Listed, rows};
use crate::error::Error;
use crate::id::{ContextId, RuleId};
use crate::time::Timestamp;
use crate::word::words;

words! {
    /// What becomes of a call.
    pub enum Effect {
        /// It runs.
        Allow = "allow",
        /// It is refused.
        Deny = "deny",
        /// It waits for a person's decision.
        Ask = "ask",
    }
}

impl Effect {
    /// Those a new rule can have.
    pub const ALL: [Self; 3] = [Self::Allow, Self::Ask, Self::Deny];
}

/// A rule on a context, which holds for the contexts below it too.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Rule {
    /// Its id.
    pub id: RuleId,
    /// The context it is on.
    #[serde(rename = "context_id")]
    pub context: ContextId,
    /// The tool it is about.
    pub tool: String,
    /// The argument whose [values](Self::values) it is about, or `None` for every call of the tool.
    #[serde(default)]
    pub argument: Option<String>,
    /// The values it is about.
    #[serde(default)]
    pub values: Vec<String>,
    /// What becomes of the calls.
    pub effect: Effect,
    /// When it was added.
    #[serde(rename = "created_at")]
    pub created: Timestamp,
}

impl Listed for Rule {
    type Id = RuleId;
}

impl Rule {
    /// The contexts its values name, for a rule on the context a sub-agent works over. A value that names
    /// none is left out.
    pub fn targets(&self) -> impl Iterator<Item = ContextId> {
        let values = self.values.iter().filter(|_| self.is_on_target());
        values.filter_map(|value| value.parse().ok())
    }

    fn is_on_target(&self) -> bool {
        self.argument.as_deref() == Some(TARGET)
    }
}

/// The argument that names the context a sub-agent works over.
pub const TARGET: &str = "target";

/// The rules that hold in a context.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct RuleSet {
    /// Its own, in the order they were added.
    #[serde(rename = "rules", deserialize_with = "rows")]
    pub own: Vec<Entry<Rule, RuleId>>,
    /// Those of the contexts above it, the nearest first.
    #[serde(deserialize_with = "rows")]
    pub inherited: Vec<Entry<Rule, RuleId>>,
}

/// A tool of the agent's.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Tool {
    /// Its name.
    pub name: String,
    /// What becomes of a call that no rule is about.
    pub default: Effect,
    /// The argument a rule can be about, if it has one.
    #[serde(default)]
    pub key: Option<String>,
}

impl Listed for Tool {
    type Id = String;
    const ID: &'static str = "name";
}

/// A rule to add.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct NewRule {
    /// The tool it is about.
    pub tool: String,
    /// The argument it is about and its values, or `None` for every call of the tool.
    pub only: Option<(String, Vec<String>)>,
    /// What becomes of the calls.
    pub effect: Effect,
}

/// The operations on tool rules.
#[derive(Debug, Clone)]
pub struct Rules {
    client: Client,
}

impl Rules {
    /// Makes the service over `client`.
    pub fn new(client: Client) -> Self {
        Self { client }
    }
}

/// Queries, which change nothing.
impl Rules {
    /// Reads the agent's tools.
    pub async fn tools(&self) -> Result<Vec<Entry<Tool, String>>, Error> {
        #[derive(Deserialize)]
        struct Tools {
            #[serde(deserialize_with = "rows")]
            tools: Vec<Entry<Tool, String>>,
        }
        let Tools { tools } = self.client.get(&["tools"], &[]).await?;
        Ok(tools)
    }

    /// Reads the rules that hold in a context.
    pub async fn of(&self, context: ContextId) -> Result<RuleSet, Error> {
        let path = ["contexts", &context.to_string(), "rules"];
        Ok(self.client.get(&path, &[]).await?)
    }
}

/// Commands, which change what the service holds.
impl Rules {
    /// Adds a rule to a context. Sending it twice adds two. Undoing it is a [`remove`](Self::remove).
    pub async fn add(
        &self,
        context: ContextId,
        rule: &NewRule,
        write: &Write,
    ) -> Result<Rule, Error> {
        #[derive(Serialize)]
        struct Sent<'a> {
            tool: &'a str,
            #[serde(skip_serializing_if = "Option::is_none")]
            argument: Option<&'a str>,
            #[serde(skip_serializing_if = "Option::is_none")]
            values: Option<&'a [String]>,
            effect: &'a str,
        }
        let only = rule.only.as_ref();
        let sent = Sent {
            tool: &rule.tool,
            argument: only.map(|(argument, _)| argument.as_str()),
            values: only.map(|(_, values)| values.as_slice()),
            effect: rule.effect.as_str(),
        };
        let path = ["contexts", &context.to_string(), "rules"];
        Ok(self.client.post(&path, &sent, write).await?)
    }

    /// Removes a rule from its context.
    ///
    /// One sent again after a lost answer is refused where the first was done, which
    /// [`Operation::was_done`](crate::operation::Operation::was_done) reads from that.
    pub async fn remove(
        &self,
        context: ContextId,
        rule: RuleId,
        write: &Write,
    ) -> Result<(), Error> {
        let path = ["contexts", &context.to_string(), "rules", &rule.to_string()];
        Ok(self.client.delete(&path, &[], write).await?)
    }
}
