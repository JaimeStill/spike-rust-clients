//! What one turn of a session holds: what was said, the calls the agent made, and what came of them.

use std::fmt;
use std::sync::Arc;

use native_markdown::{Conversation, Speaker};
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
    /// The texts of what the agent said in it. Run together with nothing between them they are what the service saves as an
    /// analysis, byte for byte. What it refused isn't among them.
    pub fn answer(&self) -> impl Iterator<Item = &str> {
        let parts = self.parts.iter().flatten();
        parts.filter_map(|part| match part {
            Part::Said {
                by: Author::Agent,
                text,
                ..
            } => Some(text.as_str()),
            _ => None,
        })
    }

    /// Whether the agent said something in it, which is what can be saved as an analysis.
    pub fn has_answer(&self) -> bool {
        self.answer().any(|text| !text.trim().is_empty())
    }

    /// Whether the agent was asked and neither said anything in it, nor refused, nor called a tool. A turn with what calls gave
    /// has the calls too, or is what a person decided on, which is kept before the agent is asked. What can't be read, or has
    /// no name here, may be any of these.
    pub fn is_silent(&self) -> bool {
        !self.has_answer()
            && self.parts.iter().all(|part| match part {
                Ok(Part::Said { by, refusal, .. }) => {
                    refusal.is_none() && !matches!(by, Author::Unknown(_))
                }
                Ok(Part::Thought(_) | Part::Reported(_)) => true,
                Ok(Part::Called(_) | Part::Returned { .. } | Part::Unknown(_)) | Err(_) => false,
            })
    }

    /// How the answer begins, on one line and without its Markdown's marks: no more than this many letters.
    pub fn beginning(&self, most: usize) -> String {
        // What marks take, as the address of a link does, leaves less to read of what is looked at.
        const LOOKED_AT: usize = 4;
        let looked_at = LOOKED_AT * most;
        let mut text: String = self
            .answer()
            .flat_map(|it| it.chars().chain(['\n', '\n']))
            .take(looked_at + 1)
            .collect();
        let is_longer = text.chars().count() > looked_at;
        text.truncate(text.trim_end().len());
        let mut read = Conversation::default();
        let answer = read.add(Speaker::Answer);
        read.push(answer, &text);
        let plain = read.ends().map(|ends| read.copy(ends)).unwrap_or_default();
        let words: Vec<&str> = plain.split_whitespace().collect();
        let line = words.join(" ");
        let mut shown: String = line.chars().take(most).collect();
        if shown.len() < line.len() || is_longer {
            shown.push('\u{2026}');
        }
        shown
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
        /// What the agent said in place of an answer, which is no text of its own.
        refusal: Option<String>,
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
    #[serde(deserialize_with = "shared")]
    pub arguments: Arc<str>,
}

/// The arguments may be long, and a call is held and compared in several places.
fn shared<'de, D: Deserializer<'de>>(read: D) -> Result<Arc<str>, D::Error> {
    String::deserialize(read).map(Arc::from)
}

/// Names a call within its session. A model makes it up. Among the calls that wait, one that a sub-agent made is named by
/// the call that started the sub-agent, a `/`, and the sub-agent's own name for it, and the main agent's can look the same:
/// [`Thread::asker`](super::thread::Thread::asker) says whose one is.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Deserialize, serde::Serialize)]
#[serde(transparent)]
pub struct CallId(String);

impl CallId {
    /// The id as the service writes it.
    pub fn as_str(&self) -> &str {
        &self.0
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
    /// Its answer.
    #[serde(default)]
    pub content: Option<String>,
    /// Why it ended without one, which is known only once the session is read.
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
            let is_refusal = |it: &mut Content| it.refusal.is_some();
            let mut content = content;
            let refused: Vec<String> = content
                .extract_if(.., is_refusal)
                .filter_map(|it| it.refusal)
                .collect();
            Part::Said {
                by: role,
                text: joined(content),
                refusal: (!refused.is_empty()).then(|| refused.join("\n\n")),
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

/// The pieces of an answer run together, as they do while it streams and as the service saves them. Any other stands apart.
fn joined(content: Vec<Content>) -> String {
    let mut text = String::new();
    let mut was_answer = true;
    for piece in content {
        let is_answer = piece.kind == "output_text";
        if !text.is_empty() && !(is_answer && was_answer) {
            text.push_str("\n\n");
        }
        was_answer = is_answer;
        let own = piece.text.unwrap_or_else(|| format!("[{}]", piece.kind));
        text.push_str(&own);
    }
    text
}
