//! The tree of contexts, which groups what Mikoshi holds.

use std::fmt;

use native_core::error::Error as ServiceError;
use native_core::page::{Page, PageRequest};
use native_core::request::Write;
use native_http::client::Client;
use serde::{Deserialize, Serialize};

use crate::entry::{Entry, Listed, entries};
use crate::error::{Error, numbered_in};
use crate::filter::{Field, FieldKind, Filter, Op};
use crate::id::ContextId;
use crate::time::Timestamp;
use crate::word::UnknownWord;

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
    /// Takes the name that a person gives as it is, unless it is empty or has nothing but spaces, which nobody could see.
    /// The service takes that, so one that another client gave can be [read](Self::try_from).
    pub fn new(name: impl Into<String>) -> Result<Self, Error> {
        let name = name.into();
        if name.trim().is_empty() {
            return Err(Self::missing());
        }
        Ok(Self(name))
    }

    fn missing() -> Error {
        Error::Invalid("a context needs a name".to_owned())
    }

    /// The name as text.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<String> for Name {
    type Error = Error;

    fn try_from(name: String) -> Result<Self, Error> {
        if name.is_empty() {
            return Err(Self::missing());
        }
        Ok(Self(name))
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
pub struct Context(ContextParts);

/// What a [`Context`] is made of, before it is known to fit together.
#[derive(Debug, Clone, PartialEq)]
pub struct ContextParts {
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

impl Context {
    /// Makes a context, unless it has no parent and isn't the root, or is the root and has one.
    pub fn new(parts: ContextParts) -> Result<Self, Error> {
        if parts.parent.is_none() != (parts.id == ContextId::ROOT) {
            return Err(Error::Invalid(format!(
                "the root alone has no parent, and {} breaks that",
                parts.id
            )));
        }
        Ok(Self(parts))
    }

    /// Its id.
    pub fn id(&self) -> ContextId {
        self.0.id
    }

    /// The context it is in, or `None` for the root.
    pub fn parent(&self) -> Option<ContextId> {
        self.0.parent
    }

    /// Its name, which no other context in its parent has.
    pub fn name(&self) -> &Name {
        &self.0.name
    }

    /// What decides which items it holds.
    pub fn contents(&self) -> &Contents {
        &self.0.contents
    }

    /// When it was made.
    pub fn created(&self) -> Timestamp {
        self.0.created
    }
}

impl Listed for Context {
    type Id = ContextId;
}

/// What decides which items a context holds, fixed when it is made.
#[derive(Debug, Clone, PartialEq)]
pub enum Contents {
    /// Items are placed in it, and it may hold other contexts.
    Explicit,
    /// Its filter selects them from every item there is, and it holds no contexts. The filter is
    /// `None` when this client can't read one of its conditions, or couldn't make it: one on another
    /// field, or a list entry with a comma in it.
    Query(Option<Filter>),
    /// A kind this client doesn't know, as the service named it.
    Unknown(UnknownWord),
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
    type Error = Error;

    fn try_from(sent: Sent) -> Result<Self, Error> {
        Self::new(ContextParts {
            id: sent.id,
            parent: sent.parent_id,
            name: sent.name,
            contents: match sent.kind.as_str() {
                "explicit" => Contents::Explicit,
                "query" => Contents::Query(Filter::stored(sent.filter, FILTER_FIELDS)),
                _ => Contents::Unknown(UnknownWord::new(sent.kind)),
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
        self.0.iter().any(|context| context.id() == id)
    }

    /// The names on the way below the root, so the root's own path has none.
    pub fn names(&self) -> impl Iterator<Item = &Name> {
        self.0.iter().skip(1).map(Context::name)
    }
}

impl TryFrom<Vec<Context>> for Path {
    type Error = &'static str;

    fn try_from(contexts: Vec<Context>) -> Result<Self, &'static str> {
        let linked = contexts
            .windows(2)
            .all(|pair| matches!(pair, [above, below] if below.parent() == Some(above.id())));
        match contexts.first() {
            Some(root) if root.id() == ContextId::ROOT && linked => Ok(Self(contexts)),
            _ => Err("a path goes from the root down, each context in the one before it"),
        }
    }
}

/// What a context is made from.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct NewContext {
    /// The context to make it in, which can't be a query context.
    pub parent: ContextId,
    /// Its name.
    pub name: Name,
    /// The filter that makes it a query context, or `None` for an explicit one.
    pub filter: Option<Filter>,
}

/// Where a context goes.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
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
    ///
    /// A caller that gathers them all reads on with [`PageRequest::following`], and has to bound how
    /// many it takes: nothing limits how many there are.
    pub async fn children(
        &self,
        parent: ContextId,
        page: &PageRequest,
    ) -> Result<Page<Entry<Context, ContextId>>, Error> {
        let parent = parent.to_string();
        let path = ["contexts", &parent, "children"];
        Ok(entries(self.client.page(&path, &[], page).await?))
    }
}

/// Commands, which change what the service holds.
impl Contexts {
    /// Makes a context. [`Error::Conditions`] says which of a filter's conditions the service refuses.
    ///
    /// It isn't safe to send twice. When the first did happen, the second is refused for its name.
    pub async fn create(&self, new: &NewContext, write: &Write) -> Result<Context, Error> {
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
        let created = self.client.post(&["contexts"], &body, write).await;
        created.map_err(|error| {
            let refused = |detail: &str| numbered_in(detail).filter(|it| *it < count).collect();
            Error::from(error).or_conditions(refused)
        })
    }

    /// Renames a context.
    ///
    /// A second one undoes what another client named it in between. Undoing it needs the name the context had, which the answer doesn't
    /// give, so a caller keeps it from before.
    pub async fn rename(
        &self,
        id: ContextId,
        name: &Name,
        write: &Write,
    ) -> Result<Context, Error> {
        #[derive(Serialize)]
        struct Body<'a> {
            name: &'a Name,
        }
        let id = id.to_string();
        Ok(self
            .client
            .put(&["contexts", &id], &Body { name }, write)
            .await?)
    }

    /// Moves a context, and everything below it, into another.
    ///
    /// A second one undoes where another client moved it in between. Undoing it needs the parent the context had, and its name if it took
    /// another, which the answer doesn't give, so a caller keeps them from before.
    pub async fn relocate(
        &self,
        id: ContextId,
        to: &Move,
        write: &Write,
    ) -> Result<Context, Error> {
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
        Ok(self
            .client
            .post(&["contexts", &id, "move"], &body, write)
            .await?)
    }

    /// Deletes a context and the `descendants` contexts below it. When it has another number of them,
    /// nothing is deleted and [`Error::Unconfirmed`] names it, so a person can be asked first.
    /// With 0 it deletes a context that has none below it at once, so whoever needs a person's word for
    /// that asks before it.
    ///
    /// It can't be undone. One sent again after a lost answer is refused where the first was done, which
    /// [`Operation::was_done`](crate::operation::Operation::was_done) reads from that.
    pub async fn delete(
        &self,
        id: ContextId,
        descendants: u64,
        write: &Write,
    ) -> Result<(), Error> {
        let (id, confirm) = (id.to_string(), descendants.to_string());
        let path = ["contexts", &id];
        let deleted = self
            .client
            .delete(&path, &[("confirm", &confirm)], write)
            .await;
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
