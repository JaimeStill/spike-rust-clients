//! Where a person can be, as an address that can be kept, sent, and opened again.

use std::fmt;

use mikoshi_domain::error::Error;
use mikoshi_domain::filter::Condition;
use mikoshi_domain::id::{ContextId, ItemId, SessionId, SubagentId};
use mikoshi_domain::search::{Conditions, Query, SEARCH_FIELDS};
use native_core::escape::{escape, unescape};

/// One place in the client. It shows as the web client's path for the same place, and
/// [`read`](Self::read) reads that back.
#[derive(Debug, Clone, PartialEq)]
pub enum Location {
    /// A context, by the items it covers.
    Context(ContextId),
    /// An item, seen from a context.
    Item {
        /// The context.
        context: ContextId,
        /// The item.
        item: ItemId,
    },
    /// A search of a context.
    Search {
        /// The context.
        context: ContextId,
        /// What to find in it.
        terms: Terms,
    },
    /// The chats of every context.
    Chats,
    /// A context's chat sessions.
    Sessions(ContextId),
    /// What begins a chat in a context, beside the chats of every one. The web client has no path for it.
    NewChat(ContextId),
    /// One chat session, by what one of its agents said and did.
    Session {
        /// The context.
        context: ContextId,
        /// The session.
        session: SessionId,
        /// The sub-agent, or `None` for the main agent.
        agent: Option<SubagentId>,
    },
    /// How the latest ingests crossed the service, over every context.
    Signals,
    /// Nowhere this client knows.
    Unknown(UnknownPath),
}

/// What a search asks for, apart from where.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Terms {
    /// What to find, or `None` before anything was asked.
    pub query: Option<Query>,
    /// What narrows it.
    pub conditions: Conditions,
}

/// A path that leads nowhere: one that can't be read, or one whose context or item is gone.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnknownPath(String);

impl fmt::Display for UnknownPath {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl Location {
    /// Where a client opens when it isn't told: the root context.
    pub const HOME: Self = Self::Context(ContextId::ROOT);

    /// This place, once it turns out that nothing lives there.
    pub(crate) fn lost(&self) -> UnknownPath {
        UnknownPath(self.to_string())
    }

    /// Reads a path, such as `/contexts/{id}/search?q=tape`. One that leads nowhere is
    /// [`Unknown`](Self::Unknown), one with a search condition that can't be read among them, since leaving
    /// that out would find more than was asked for.
    pub fn read(path: &str) -> Self {
        Self::known(path).unwrap_or_else(|| Self::Unknown(UnknownPath(path.to_owned())))
    }

    fn known(path: &str) -> Option<Self> {
        let (route, query) = path.split_once('?').unwrap_or((path, ""));
        let segments: Vec<&str> = route.split('/').filter(|part| !part.is_empty()).collect();
        Some(match segments[..] {
            [] => Self::HOME,
            ["signals"] => Self::Signals,
            ["chats"] => Self::Chats,
            ["contexts", context] => Self::Context(context.parse().ok()?),
            ["contexts", context, "items", item] => Self::Item {
                context: context.parse().ok()?,
                item: item.parse().ok()?,
            },
            ["contexts", context, "chat"] => Self::Sessions(context.parse().ok()?),
            ["contexts", context, "chat", "new"] => Self::NewChat(context.parse().ok()?),
            ["contexts", context, "chat", session] => Self::Session {
                context: context.parse().ok()?,
                session: session.parse().ok()?,
                agent: read_agent(query)?,
            },
            ["contexts", context, "search"] => Self::Search {
                context: context.parse().ok()?,
                terms: Terms::read(query)?,
            },
            _ => return None,
        })
    }

    /// This place as it is kept on disk: a search is its context alone, since what a person looks for is theirs,
    /// and a path that leads nowhere, which can hold such words too, is [`HOME`](Self::HOME).
    pub fn to_keep(&self) -> Self {
        match self {
            Self::Search { context, .. } => Self::Context(*context),
            Self::Unknown(_) => Self::HOME,
            Self::Context(_)
            | Self::Item { .. }
            | Self::Chats
            | Self::Sessions(_)
            | Self::NewChat(_)
            | Self::Session { .. }
            | Self::Signals => self.clone(),
        }
    }

    /// The context it is in, or `None` for a place that spans every context.
    pub fn context(&self) -> Option<ContextId> {
        match self {
            Self::Context(context)
            | Self::Item { context, .. }
            | Self::Search { context, .. }
            | Self::Sessions(context)
            | Self::NewChat(context)
            | Self::Session { context, .. } => Some(*context),
            Self::Chats | Self::Signals | Self::Unknown(_) => None,
        }
    }
}

impl Default for Location {
    /// [`HOME`](Self::HOME).
    fn default() -> Self {
        Self::HOME
    }
}

impl fmt::Display for Location {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Context(ContextId::ROOT) => f.write_str("/"),
            Self::Context(context) => write!(f, "/contexts/{context}"),
            Self::Item { context, item } => write!(f, "/contexts/{context}/items/{item}"),
            Self::Search { context, terms } => write!(f, "/contexts/{context}/search{terms}"),
            Self::Sessions(context) => write!(f, "/contexts/{context}/chat"),
            Self::NewChat(context) => write!(f, "/contexts/{context}/chat/new"),
            Self::Session {
                context,
                session,
                agent,
            } => {
                write!(f, "/contexts/{context}/chat/{session}")?;
                agent.map_or(Ok(()), |agent| write!(f, "?agent={agent}"))
            }
            Self::Chats => f.write_str("/chats"),
            Self::Signals => f.write_str("/signals"),
            Self::Unknown(path) => path.fmt(f),
        }
    }
}

/// The sub-agent a session's query names, if it names one, or `None` when that can't be read.
fn read_agent(query: &str) -> Option<Option<SubagentId>> {
    let mut params = query.split('&').filter_map(|param| param.split_once('='));
    let named = params.find(|(name, _)| *name == "agent");
    named
        .map(|(_, agent)| agent.parse().ok())
        .map_or(Some(None), |agent| Some(Some(agent?)))
}

impl Terms {
    /// The terms that find `text` under `conditions`, or why not.
    pub fn new(text: &str, conditions: Conditions) -> Result<Self, Error> {
        let query = Some(Query::new(text.trim())?);
        Ok(Self { query, conditions })
    }

    fn read(query: &str) -> Option<Self> {
        let (mut text, mut conditions) = (None, Vec::new());
        for param in query.split('&').filter(|param| !param.is_empty()) {
            let (name, value) = param.split_once('=').unwrap_or((param, ""));
            let (name, value) = (decoded(name)?, decoded(value)?);
            if name == "q" {
                text = Some(value);
            } else {
                conditions.push(Condition::from_param(SEARCH_FIELDS, &name, &value).ok()?);
            }
        }
        Some(Self {
            query: text.and_then(|text| Query::new(text.trim()).ok()),
            conditions: Conditions::new(conditions).ok()?,
        })
    }
}

fn decoded(text: &str) -> Option<String> {
    unescape(&text.replace('+', " "))
}

impl fmt::Display for Terms {
    /// The terms as a URL's query, its `?` included when there are any.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let query = self.query.iter();
        let query = query.map(|query| ("q".to_owned(), query.as_str().to_owned()));
        let conditions = self.conditions.as_slice().iter().map(Condition::to_param);
        for (index, (name, value)) in query.chain(conditions).enumerate() {
            let mark = if index == 0 { '?' } else { '&' };
            write!(f, "{mark}{}={}", escape(&name), escape(&value))?;
        }
        Ok(())
    }
}
