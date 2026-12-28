//! A session as every list has it: what it is called, and how long the service keeps it.

use serde::{Deserialize, Deserializer, Serialize};

use crate::entry::Listed;
use crate::error::Error;
use crate::hidden::marked;
use crate::id::{ContextId, SessionId};
use crate::time::{Timestamp, Zone};

/// How many characters the service lets the name of a session have (`domain/chat/service.go`).
const NAME_LENGTH: usize = 200;

/// A session, as a list has it.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Session {
    /// Its id.
    pub id: SessionId,
    /// The context it is in.
    #[serde(rename = "context_id")]
    pub context: ContextId,
    /// What it is called. The beginning of its first message names it, until a person does. `None` before that, and from an
    /// older service, which names none.
    #[serde(default)]
    pub name: Option<String>,
    /// Whether a person marked it as saved. What that means for how long it is kept, [`lasts`](Self::lasts) says.
    #[serde(rename = "saved")]
    pub is_saved: bool,
    /// When it was made.
    #[serde(rename = "created_at")]
    pub created: Timestamp,
    /// When a message or a turn of the answer last came, or, from an older service, an unsave.
    #[serde(rename = "active_at")]
    pub active: Timestamp,
    /// How long the service keeps it.
    #[serde(rename = "expires_at", default, deserialize_with = "lasts")]
    pub lasts: Lasts,
}

/// How long a service keeps a session.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Lasts {
    /// Until a person deletes it, saved or not.
    UntilDeleted,
    /// Until this moment, unless something happens in it before, or it is saved.
    Until(Timestamp),
    /// The service doesn't say. It is an older one, which deletes a session that isn't saved
    /// [some time](Session::IDLE_DAYS) after it was last active.
    #[default]
    Unsaid,
}

fn lasts<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Lasts, D::Error> {
    let until = Option::<Timestamp>::deserialize(deserializer)?;
    Ok(until.map_or(Lasts::UntilDeleted, Lasts::Until))
}

impl Session {
    /// How many days an older service keeps a session that isn't [saved](Self::is_saved) after it was last [active](Self::active):
    /// after a message, a turn of the answer, or that it was unsaved. To read it isn't that, nor to save an answer. It is what
    /// such a service comes with. Whoever runs one can set another time, and it says nowhere which.
    pub const IDLE_DAYS: u32 = 30;

    /// What it is called wherever it shows: its [name](Self::name), or where nothing named it yet, when it was made by a clock
    /// in `zone`, as in "Chat of Dec 26, 2026, 4:03 PM". The time tells it from another of the same day.
    pub fn called(&self, zone: &Zone) -> String {
        let made = || format!("Chat of {}", self.created.local(zone).in_words());
        self.name.as_deref().map_or_else(made, marked)
    }

    /// What the service calls the analysis of the answer of this turn where it is saved under no name. It is the service's own
    /// rule, written here again: a change of it there would be told as a wrong name here until an answer is saved.
    pub fn usual_name(seq: u32) -> String {
        format!("answer-{seq}.md")
    }
}

impl Listed for Session {
    type Id = SessionId;
}

/// A name to give a session: on one line, each run of white space one space, as the service keeps it. It is never blank.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize)]
pub struct SessionName(String);

impl SessionName {
    /// `text` as a name.
    pub fn new(text: &str) -> Result<Self, Error> {
        let words: Vec<&str> = text.split_whitespace().collect();
        let name = words.join(" ");
        match name.chars().count() {
            0 => Err(Error::Invalid("a name needs some text".to_owned())),
            length if length > NAME_LENGTH => Err(Error::Invalid(format!(
                "a name can have {NAME_LENGTH} characters at the most, and this has {length}"
            ))),
            _ => Ok(Self(name)),
        }
    }

    /// The name.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}
