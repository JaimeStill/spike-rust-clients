//! The tree of contexts, which groups what Mikoshi holds.

use std::fmt;
use std::num::NonZeroU16;

use native_sdk::client::Client;
use native_sdk::error::Error as ServiceError;
use native_sdk::page::{Page, Pages};
use serde::{Deserialize, Serialize};

use crate::error::Error;
use crate::filter::{Field, FieldKind, Filter, Op};
use crate::id::ContextId;
use crate::paging::{PageRequest, borrowed};
use crate::time::Timestamp;

/// The fields a query context's filter may name.
pub const FILTER_FIELDS: &[Field] = &[
    Field {
        name: "route",
        kind: FieldKind::Text,
        ops: &Op::ALL,
    },
    Field {
        name: "kind",
        kind: FieldKind::Text,
        ops: &Op::ALL,
    },
    Field {
        name: "duration",
        kind: FieldKind::Number,
        ops: &[
            Op::Eq,
            Op::Ne,
            Op::Gt,
            Op::Ge,
            Op::Lt,
            Op::Le,
            Op::In,
            Op::Null,
            Op::NotNull,
        ],
    },
];

/// A context's name, which is never empty.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(try_from = "String")]
pub struct Name(String);

impl Name {
    /// Takes `name` as it is, unless it is empty.
    pub fn new(name: impl Into<String>) -> Result<Self, Error> {
        let name = name.into();
        if name.is_empty() {
            return Err(Error::Invalid("a context needs a name".to_owned()));
        }
        Ok(Self(name))
    }

    /// The name as text.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<String> for Name {
    type Error = Error;

    fn try_from(name: String) -> Result<Self, Error> {
        Self::new(name)
    }
}

impl fmt::Display for Name {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// One context of the tree.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(try_from = "Sent")]
pub struct Context {
    /// Its id.
    pub id: ContextId,
    /// The context it is in, or `None` for the root alone.
    pub parent: Option<ContextId>,
    /// Its name, which no other context in its parent has.
    pub name: Name,
    /// What decides which items it holds.
    pub contents: Contents,
    /// When it was made.
    pub created: Timestamp,
}

/// What decides which items a context holds, fixed when it is made.
#[derive(Debug, Clone, PartialEq)]
pub enum Contents {
    /// Items are placed in it, and it may hold other contexts.
    Explicit,
    /// Its filter selects them from every item there is, and it holds no contexts. The filter is
    /// `None` when it is in a form this client can't read.
    Query(Option<Filter>),
    /// A kind this client doesn't know, as the service named it.
    Unknown(String),
}

#[derive(Deserialize)]
struct Sent {
    id: ContextId,
    parent_id: Option<ContextId>,
    name: Name,
    kind: String,
    #[serde(default)]
    filter: serde_json::Value,
    created_at: Timestamp,
}

impl TryFrom<Sent> for Context {
    type Error = String;

    fn try_from(sent: Sent) -> Result<Self, String> {
        if sent.parent_id.is_none() != (sent.id == ContextId::ROOT) {
            return Err(format!("only the root has no parent, not {}", sent.id));
        }
        Ok(Self {
            id: sent.id,
            parent: sent.parent_id,
            name: sent.name,
            contents: match sent.kind.as_str() {
                "explicit" => Contents::Explicit,
                "query" => Contents::Query(Filter::stored(sent.filter)),
                _ => Contents::Unknown(sent.kind),
            },
            created: sent.created_at,
        })
    }
}

/// The way from the root down to a context, both included.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(try_from = "Vec<Context>")]
pub struct Path(Vec<Context>);

impl Path {
    /// Every context on the way, the root first.
    pub fn contexts(&self) -> &[Context] {
        &self.0
    }

    /// Whether the way goes through the context `id`, or ends there.
    pub fn passes(&self, id: ContextId) -> bool {
        self.0.iter().any(|context| context.id == id)
    }

    /// The names on the way below the root, so the root's own path has none.
    pub fn names(&self) -> impl Iterator<Item = &Name> {
        self.0.iter().skip(1).map(|context| &context.name)
    }
}

impl TryFrom<Vec<Context>> for Path {
    type Error = &'static str;

    fn try_from(contexts: Vec<Context>) -> Result<Self, &'static str> {
        let linked = contexts
            .windows(2)
            .all(|pair| matches!(pair, [above, below] if below.parent == Some(above.id)));
        match contexts.first() {
            Some(root) if root.id == ContextId::ROOT && linked => Ok(Self(contexts)),
            _ => Err("a path goes from the root down, each context in the one before it"),
        }
    }
}

/// What a context is made from.
#[derive(Debug, Clone, PartialEq)]
pub struct NewContext {
    /// The context to make it in, which can't be a query context.
    pub parent: ContextId,
    /// Its name.
    pub name: Name,
    /// The filter that makes it a query context, or `None` for an explicit one.
    pub filter: Option<Filter>,
}

/// Where a context goes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Move {
    /// The context to move it into, which can't be a query context, itself, or one below it.
    pub parent: ContextId,
    /// The name it takes there, or `None` to keep its own.
    pub name: Option<Name>,
}

/// The operations on contexts.
#[derive(Debug, Clone)]
pub struct Contexts {
    client: Client,
}

impl Contexts {
    /// Makes the service over `client`.
    pub fn new(client: Client) -> Self {
        Self { client }
    }
}

/// Queries, which change nothing.
impl Contexts {
    /// Reads one context.
    pub async fn find(&self, id: ContextId) -> Result<Context, Error> {
        let id = id.to_string();
        Ok(self.client.get(&["contexts", &id], &[]).await?)
    }

    /// Reads the way from the root down to a context.
    pub async fn path(&self, id: ContextId) -> Result<Path, Error> {
        let id = id.to_string();
        Ok(self.client.get(&["contexts", &id, "path"], &[]).await?)
    }

    /// Reads one page of the contexts directly in `parent`, by name.
    pub async fn children(
        &self,
        parent: ContextId,
        page: &PageRequest,
    ) -> Result<Page<Context>, Error> {
        let parent = parent.to_string();
        let path = ["contexts", &parent, "children"];
        Ok(self.client.get(&path, &borrowed(&page.query())).await?)
    }

    /// Reads the contexts directly in `parent` a page at a time, for a caller that reads on until it
    /// finds one, or reads them all.
    pub fn children_pages(&self, parent: ContextId, size: Option<NonZeroU16>) -> Pages<Context> {
        let parent = parent.to_string();
        let first = PageRequest {
            size,
            ..PageRequest::default()
        };
        let path = ["contexts", &parent, "children"];
        self.client.pages(&path, &borrowed(&first.query()))
    }
}

/// Commands, which change what the service holds.
impl Contexts {
    /// Makes a context. [`Error::Conditions`] says which of a filter's conditions the service refuses.
    pub async fn create(&self, new: &NewContext) -> Result<Context, Error> {
        #[derive(Serialize)]
        struct Body<'a> {
            parent_id: ContextId,
            name: &'a Name,
            kind: &'static str,
            filter: Option<&'a Filter>,
        }
        let body = Body {
            parent_id: new.parent,
            name: &new.name,
            kind: if new.filter.is_some() {
                "query"
            } else {
                "explicit"
            },
            filter: new.filter.as_ref(),
        };
        let count = new.filter.as_ref().map_or(0, |f| f.conditions().len());
        let created = self.client.post(&["contexts"], &body).await;
        created.map_err(|error| {
            Error::from(error)
                .or_conditions(|index| (index < count).then_some(index).into_iter().collect())
        })
    }

    /// Renames a context.
    pub async fn rename(&self, id: ContextId, name: &Name) -> Result<Context, Error> {
        #[derive(Serialize)]
        struct Body<'a> {
            name: &'a Name,
        }
        let id = id.to_string();
        Ok(self.client.put(&["contexts", &id], &Body { name }).await?)
    }

    /// Moves a context, and everything below it, into another.
    pub async fn relocate(&self, id: ContextId, to: &Move) -> Result<Context, Error> {
        #[derive(Serialize)]
        struct Body<'a> {
            parent_id: ContextId,
            name: Option<&'a Name>,
        }
        let id = id.to_string();
        let body = Body {
            parent_id: to.parent,
            name: to.name.as_ref(),
        };
        Ok(self.client.post(&["contexts", &id, "move"], &body).await?)
    }

    /// Deletes a context and the `descendants` contexts below it. When it has another number of them,
    /// nothing is deleted and [`Error::Unconfirmed`] names it, so a person can be asked first.
    pub async fn delete(&self, id: ContextId, descendants: u64) -> Result<(), Error> {
        let (id, confirm) = (id.to_string(), descendants.to_string());
        let path = ["contexts", &id];
        let deleted = self.client.delete(&path, &[("confirm", &confirm)]).await;
        deleted.map_err(|error| {
            let count = match &error {
                ServiceError::Refused(problem) if problem.status == 409 => {
                    problem.member("descendants")
                }
                _ => None,
            };
            match count {
                Some(descendants) => Error::Unconfirmed { descendants },
                None => error.into(),
            }
        })
    }
}
