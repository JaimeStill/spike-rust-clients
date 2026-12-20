//! What a state waits for, and what comes back.

use std::fmt;
use std::num::NonZeroU64;

use mikoshi_domain::contexts::{Context, Name, Path};
use mikoshi_domain::entry::Entry;
use mikoshi_domain::error::Error;
use mikoshi_domain::id::{ContextId, ItemId};
use mikoshi_domain::items::{IngestState, Item, ItemDetail};
use mikoshi_domain::search::{Matches, Search, Semantic};
use native_sdk::error::Error as ServiceError;
use native_sdk::page::{Page, PageRequest};

use crate::command::Change;
use crate::tree::TreeId;

/// Something to ask the service for, as plain data.
#[derive(Debug, Clone, PartialEq)]
pub enum Request {
    /// The way down to the selected context.
    Path(ContextId),
    /// A page of a context's children, for a tree.
    Children(TreeId, ContextId, PageRequest),
    /// A page of the items a context covers.
    Covered(ContextId, PageRequest),
    /// One item.
    Item(ItemId),
    /// The names of the contexts and items an item's origin links to.
    Names(ItemId, Vec<ContextId>, Vec<ItemId>),
    /// A search.
    Search(Search),
    /// A change.
    Change(Change),
}

/// What became of a [`Request`], each with what it was asked for.
#[derive(Debug, Clone, PartialEq)]
pub enum Answer {
    /// For [`Request::Path`].
    Path(ContextId, Result<Path, Error>),
    /// For [`Request::Children`].
    Children(
        TreeId,
        ContextId,
        PageRequest,
        Result<Page<Entry<Context, ContextId>>, Error>,
    ),
    /// For [`Request::Covered`].
    Covered(ContextId, PageRequest, Result<Covered, Error>),
    /// For [`Request::Item`].
    Item(ItemId, Box<Result<ItemDetail, Error>>),
    /// For [`Request::Names`]. A name that can't be read is left out.
    Names(ItemId, Names),
    /// For [`Request::Search`].
    Search(Search, Result<Found, Error>),
    /// For [`Request::Change`].
    Change(Change, Result<Outcome, Error>),
}

impl Request {
    /// The answer that says it failed.
    pub fn failed(self, error: Error) -> Answer {
        match self {
            Self::Path(context) => Answer::Path(context, Err(error)),
            Self::Children(tree, parent, page) => Answer::Children(tree, parent, page, Err(error)),
            Self::Covered(context, page) => Answer::Covered(context, page, Err(error)),
            Self::Item(item) => Answer::Item(item, Box::new(Err(error))),
            Self::Names(item, ..) => Answer::Names(item, Names::default()),
            Self::Search(search) => Answer::Search(search, Err(error)),
            Self::Change(change) => Answer::Change(change, Err(error)),
        }
    }
}

/// A page of the items a context covers.
#[derive(Debug, Clone, PartialEq)]
pub struct Covered {
    /// The items, in order, with one that can't be read in its place.
    pub page: Page<Entry<Item, ItemId>>,
    /// Where each is placed, beside it: the names from below the root down to a context below the one that shows, or `None` when
    /// the item is in that one itself, or only a filter selects it.
    pub below: Vec<Option<Vec<Name>>>,
}

impl Covered {
    /// The page's number, counted from 1.
    pub fn number(&self) -> NonZeroU64 {
        self.page
            .page
            .and_then(NonZeroU64::new)
            .unwrap_or(NonZeroU64::MIN)
    }
}

/// What a search found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found {
    /// The matches.
    pub matches: Matches,
    /// Whether they were also ranked by meaning.
    pub semantic: Semantic,
}

/// Names by id, to label links with.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Names {
    /// The way down to each context.
    pub contexts: Vec<(ContextId, Path)>,
    /// Each item's name.
    pub items: Vec<(ItemId, String)>,
}

/// What a change did.
#[derive(Debug, Clone, PartialEq)]
pub enum Outcome {
    /// It made this context.
    Created(Context),
    /// It renamed or moved a context.
    Altered {
        /// The context as it was, read just before.
        before: Context,
        /// The context as it is.
        after: Context,
    },
    /// It deleted the context, and those below it.
    Deleted,
    /// It deleted the item.
    ItemDeleted,
    /// It started the ingest again, which is now in this state.
    Retried(IngestState),
}

/// What became of a change, to announce it or to print it.
#[derive(Debug, Clone, PartialEq)]
pub struct Report {
    /// The change.
    pub change: Change,
    /// What it did, or why it did nothing.
    pub result: Result<Outcome, Error>,
}

impl fmt::Display for Report {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.result {
            Ok(Outcome::Created(context)) => write!(f, "Created {}.", context.name()),
            Ok(Outcome::Altered { before, after }) if before.name() != after.name() => {
                write!(f, "Renamed {} to {}.", before.name(), after.name())
            }
            Ok(Outcome::Altered { after, .. }) => write!(f, "Moved {}.", after.name()),
            Ok(Outcome::Deleted) => f.write_str("Deleted the context."),
            Ok(Outcome::ItemDeleted) => f.write_str("Deleted the item."),
            Ok(Outcome::Retried(state)) => write!(f, "The ingest is {}.", state.as_str()),
            Err(error) => f.write_str(&trouble(error)),
        }
    }
}

/// What to tell a person about a change that failed. With no answer, nobody knows whether it was done, so this
/// says so.
pub fn trouble(error: &Error) -> String {
    if is_unanswered(error) {
        return format!("No answer came, so it may have been done: {error}.");
    }
    error.to_string()
}

/// Whether nothing came back, which leaves open whether a change was done.
pub(crate) fn is_unanswered(error: &Error) -> bool {
    matches!(
        error,
        Error::Service(ServiceError::Network(_) | ServiceError::Timeout)
    )
}
