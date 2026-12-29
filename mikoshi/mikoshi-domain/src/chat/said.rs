//! What was said in a session, as the search over every context's sessions finds it.

use std::fmt;

use serde::{Deserialize, Deserializer};
use serde_json::{Map, Value};

use super::conversation::Place;
use super::line;
use super::turn::Author;
use crate::entry::Listed;
use crate::id::{ContextId, SessionId};
use crate::time::Timestamp;

/// Names a turn among those of every session: a session has several, and each session numbers its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Deserialize)]
pub struct SaidId {
    /// The session.
    #[serde(rename = "session_id")]
    pub session: SessionId,
    /// The [turn](super::turn::Turn::seq) of its main agent.
    pub seq: u32,
}

impl fmt::Display for SaidId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "turn {} of {}", self.seq, self.session)
    }
}

/// A turn in which something was said that a person looks for.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Said {
    /// What names it. Other turns of its session may be found too.
    #[serde(flatten)]
    pub id: SaidId,
    /// When it was kept.
    #[serde(rename = "said_at")]
    pub at: Timestamp,
    /// The context the session is in.
    #[serde(rename = "context_id")]
    pub context: ContextId,
    /// The way down to its context, from the root to that itself.
    pub path: Vec<Place>,
    /// What the session is called, or `None` where nothing named it.
    #[serde(default)]
    pub name: Option<String>,
    /// Who said the passage.
    #[serde(rename = "role")]
    pub by: Author,
    /// A part of what was said around the words that were looked for, on one line, with an ellipsis where it goes on. The marks
    /// of Markdown and what an answer cites are left out, so the words may be too, as from the address of a link.
    #[serde(deserialize_with = "passage")]
    pub passage: String,
}

fn passage<'de, D: Deserializer<'de>>(read: D) -> Result<String, D::Error> {
    String::deserialize(read).map(|it| line::passage(&it))
}

impl Listed for Said {
    type Id = SaidId;

    fn id_of(members: Map<String, Value>) -> Option<SaidId> {
        serde_json::from_value(Value::Object(members)).ok()
    }
}
