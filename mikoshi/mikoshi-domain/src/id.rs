//! The ids Mikoshi names things by, a type for each, so one is never taken for another.

use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::error::Error;

macro_rules! ids {
    ($($(#[$about:meta])* $name:ident,)+) => {$(
        $(#[$about])*
        #[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
        #[serde(transparent)]
        pub struct $name(Uuid);

        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                self.0.fmt(f)
            }
        }

        impl fmt::Debug for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                write!(f, concat!(stringify!($name), "({})"), self.0)
            }
        }

        impl FromStr for $name {
            type Err = Error;

            fn from_str(text: &str) -> Result<Self, Error> {
                match Uuid::try_parse(text) {
                    Ok(id) => Ok(Self(id)),
                    Err(_) => Err(Error::Invalid(format!("{text:?} isn't an id"))),
                }
            }
        }
    )+};
}

ids! {
    /// A context's id.
    ContextId,
    /// An item's id.
    ItemId,
    /// A chat session's id.
    SessionId,
    /// The id of a person's decision on a tool call.
    DecisionId,
    /// The id of a sub-agent, which is that of the session it works in. The service answers no session's
    /// read for it.
    SubagentId,
    /// The id of a message that waits in a session's queue.
    MessageId,
    /// The id of a tool call that waits for a person's decision.
    InteractionId,
    /// A tool rule's id.
    RuleId,
}

impl ContextId {
    /// The root of the tree: the one context with no parent, which is never renamed, moved, or
    /// deleted.
    pub const ROOT: Self = Self(Uuid::nil());
}
