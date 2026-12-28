//! A session as the list of every context's sessions has it.

use serde::Deserialize;

use super::session::Session;
use crate::entry::Listed;
use crate::id::{ContextId, SessionId};

/// A session among those of every context, with where it is and whether it waits for a person.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Conversation {
    /// The session.
    #[serde(flatten)]
    pub session: Session,
    /// The way down to its context, from the root to that itself.
    pub path: Vec<Place>,
    /// Whether a call waits for a person's decision, its own or one of a sub-agent's.
    pub needs_decision: bool,
}

/// A context on the way to a session.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Place {
    /// Its id.
    pub id: ContextId,
    /// What it is called.
    pub name: String,
}

impl Listed for Conversation {
    type Id = SessionId;
}
