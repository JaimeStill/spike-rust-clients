//! What one turn of a session holds: what was said, the calls the agent made, and what came of them.

use std::fmt;

use serde::{Deserialize, Deserializer};
use serde_json::value::RawValue;

use crate::entry::{Entry, Listed, rows};
use crate::id::{ContextId, ItemId, SubagentId};
use crate::items::Citation;
use crate::time::Timestamp;
use crate::word::{UnknownWord, words};

/// One call of the model, with the messages it took and what its tool calls gave.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Turn {
    /// Its place in its thread, counted from 1.
    pub seq: u32,
    /// What it holds, in order.
    #[serde(rename = "items", deserialize_with = "rows")]
    pub parts: Vec<Entry<Part, String>>,
    /// When it was kept, or `None` for one that an answer has just told of.
    #[serde(rename = "created_at")]
    pub created: Option<Timestamp>,
    /// What its text cites.
    #[serde(default, deserialize_with = "rows")]
    pub citations: Vec<Entry<Citation, String>>,
}

impl Listed for Turn {
    type Id = u32;
    const ID: &'static str = "seq";
}

impl Turn {
    /// Whether the agent said something in it, which is what can be saved as an analysis.
    pub fn has_answer(&self) -> bool {
        let parts = self.parts.iter().flatten();
        let mut said = parts.filter_map(|part| match part {
            Part::Said {
                by: Author::Agent,
                text,
                ..
            } => Some(text),
            _ => None,
        });
        said.any(|text| !text.trim().is_empty())
    }
}

/// One thing in a turn.
#[derive(Debug, Clone, PartialEq)]
pub enum Part {
    /// A message.
    Said {
        /// Who said it.
        by: Author,
        /// Its text, in Markdown.
        text: String,
        /// The sub-agent a person sent it to, when the main agent took it because that one had ended.
        to: Option<SubagentId>,
    },
    /// A call of a tool.
    Called(Call),
    /// What a call gave.
    Returned {
        /// The call.
        call: CallId,
        /// Its output as the model read it, usually JSON.
        output: String,
    },
    /// What the model thought on the way, when the service keeps it.
    Thought(String),
    /// What a sub-agent came to.
    Reported(Outcome),
    /// Something this client has no name for.
    Unknown(UnknownWord),
}

words! {
    /// Who said something.
    pub enum Author {
        /// A person.
        Person = "user",
        /// The agent.
        Agent = "assistant",
    }
}

/// A call of a tool.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Call {
    /// Its id.
    #[serde(rename = "call_id")]
    pub id: CallId,
    /// The tool's name.
    pub name: String,
    /// What it was called with, as the JSON text the model wrote, which may not be JSON.
    pub arguments: String,
}

/// Names a call within its session. One a sub-agent made is named by the call that started the sub-agent, a
/// `/`, and the sub-agent's own name for it.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Deserialize, serde::Serialize)]
#[serde(transparent)]
pub struct CallId(String);

impl CallId {
    pub(crate) fn new(id: impl Into<String>) -> Self {
        Self(id.into())
    }

    /// The id as the service writes it.
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// The main agent's call that started the sub-agent whose call this is, or `None` for a call of the main
    /// agent's own.
    pub fn starter(&self) -> Option<Self> {
        self.0.split_once('/').map(|(start, _)| Self::new(start))
    }

    /// The call `own` of the sub-agent this call started.
    pub(crate) fn below(&self, own: &Self) -> Self {
        Self(format!("{self}/{own}"))
    }
}

impl fmt::Display for CallId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

words! {
    /// How a sub-agent stands.
    pub enum SubagentStatus {
        /// It works.
        Running = "running",
        /// It waits for a person's decision, or for its turn after one.
        Paused = "paused",
        /// It ended with an answer.
        Finished = "finished",
        /// It was cut off.
        Stopped = "stopped",
        /// It ended in an error.
        Failed = "failed",
    }
}

impl SubagentStatus {
    /// Whether it has ended, and takes no more messages. A status this client doesn't know isn't known to be
    /// an end, so it answers no.
    pub fn is_ended(&self) -> bool {
        matches!(self, Self::Finished | Self::Stopped | Self::Failed)
    }
}

/// What a sub-agent came to, as the main agent was told.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Outcome {
    /// The sub-agent.
    #[serde(rename = "subagent_id")]
    pub subagent: SubagentId,
    /// The context it worked over.
    pub target: Option<ContextId>,
    /// Its name.
    #[serde(default)]
    pub name: Option<String>,
    /// How it ended.
    pub status: SubagentStatus,
    /// The analysis it saved.
    #[serde(default, rename = "item_id")]
    pub item: Option<ItemId>,
    /// Its answer. An answer that still streams tells of the end without it.
    #[serde(default)]
    pub content: Option<String>,
    /// Why it ended without one.
    #[serde(default)]
    pub error: Option<String>,
}

impl Listed for Part {
    type Id = String;
    const ID: &'static str = "call_id";
}

impl<'de> Deserialize<'de> for Part {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let json = Box::<RawValue>::deserialize(deserializer)?;
        read(json.get()).map_err(serde::de::Error::custom)
    }
}

fn read(json: &str) -> serde_json::Result<Part> {
    #[derive(Deserialize)]
    struct Tagged {
        #[serde(rename = "type")]
        kind: String,
    }
    #[derive(Deserialize)]
    struct Message {
        role: Author,
        content: Vec<Content>,
        #[serde(default)]
        to: Option<SubagentId>,
    }
    #[derive(Deserialize)]
    struct Returned {
        call_id: CallId,
        output: Box<RawValue>,
    }
    #[derive(Deserialize)]
    struct Thought {
        #[serde(default)]
        content: Option<Vec<Content>>,
        #[serde(default)]
        summary: Option<Vec<Content>>,
    }
    let Tagged { kind } = serde_json::from_str(json)?;
    Ok(match kind.as_str() {
        "message" => {
            let Message { role, content, to } = serde_json::from_str(json)?;
            Part::Said {
                by: role,
                text: joined(content),
                to,
            }
        }
        "function_call" => Part::Called(serde_json::from_str(json)?),
        "function_call_output" => {
            let Returned { call_id, output } = serde_json::from_str(json)?;
            let text = serde_json::from_str(output.get());
            Part::Returned {
                call: call_id,
                output: text.unwrap_or_else(|_| output.get().to_owned()),
            }
        }
        "reasoning" => {
            let Thought { content, summary } = serde_json::from_str(json)?;
            let said = content.filter(|content| !content.is_empty()).or(summary);
            Part::Thought(joined(said.unwrap_or_default()))
        }
        "subagent_result" => Part::Reported(serde_json::from_str(json)?),
        _ => Part::Unknown(UnknownWord::new(kind)),
    })
}

/// A piece of a message. One that isn't text is named in its place.
#[derive(Deserialize)]
struct Content {
    #[serde(rename = "type")]
    kind: String,
    #[serde(default)]
    text: Option<String>,
    #[serde(default)]
    refusal: Option<String>,
}

fn joined(content: Vec<Content>) -> String {
    let texts = content.into_iter().map(|piece| {
        let text = piece.text.or(piece.refusal);
        text.unwrap_or_else(|| format!("[{}]", piece.kind))
    });
    texts.collect::<Vec<_>>().join("\n\n")
}
