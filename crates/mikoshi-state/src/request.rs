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

/// A request that a state waits on, with the turn it was asked in. Each change that ends and each reload begins
/// another turn for every read, so one sent before it, whose answer may be older, can't answer what is asked
/// after it.
#[derive(Debug, Clone, PartialEq)]
pub struct Wait {
    /// The turn.
    pub turn: u64,
    /// The request.
    pub request: Request,
}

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
    /// A change. An undo says how the context has to be for it, which is how the change it takes back left it.
    Change(Change, Option<Context>),
}

/// What became of the [`Request`] of the same name.
#[derive(Debug, Clone, PartialEq)]
pub enum Answer {
    /// For [`Request::Path`].
    Path(Result<Path, Error>),
    /// For [`Request::Children`].
    Children(Result<Page<Entry<Context, ContextId>>, Error>),
    /// For [`Request::Covered`].
    Covered(Result<Covered, Error>),
    /// For [`Request::Item`].
    Item(Box<Result<ItemDetail, Error>>),
    /// For [`Request::Names`]. A name that can't be read is left out.
    Names(Names),
    /// For [`Request::Search`].
    Search(Result<Found, Error>),
    /// For [`Request::Change`].
    Change(Result<Outcome, Trouble>),
}

impl Request {
    /// The answer that says it failed.
    pub fn failed(&self, error: Error) -> Answer {
        match self {
            Self::Path(_) => Answer::Path(Err(error)),
            Self::Children(..) => Answer::Children(Err(error)),
            Self::Covered(..) => Answer::Covered(Err(error)),
            Self::Item(_) => Answer::Item(Box::new(Err(error))),
            Self::Names(..) => Answer::Names(Names::default()),
            Self::Search(_) => Answer::Search(Err(error)),
            Self::Change(..) => Answer::Change(Err(Trouble::Failed(error))),
        }
    }

    /// The answer when the work for it ended without one. A change may have been done by then.
    pub fn died(&self) -> Answer {
        match self {
            Self::Change(..) => Answer::Change(Err(Trouble::Died)),
            _ => {
                let detail = "the work ended before its answer".to_owned();
                self.failed(Error::Service(ServiceError::Network(detail)))
            }
        }
    }
}

/// A page of the items a context covers.
#[derive(Debug, Clone, PartialEq)]
pub struct Covered {
    /// The items, in order, with one that can't be read in its place.
    pub page: Page<Entry<Item, ItemId>>,
    /// Where each is placed, beside it: the names from below the root down to a context below the one that
    /// shows, or `None` when the item is in that one itself, or only a filter selects it.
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
    pub result: Result<Outcome, Trouble>,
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
            Err(trouble) => trouble.fmt(f),
        }
    }
}

/// Why a change wasn't done, or may not have been.
#[derive(Debug, Clone, PartialEq)]
pub enum Trouble {
    /// The service refused it, or gave no answer that can be read, and then it may have been done.
    Failed(Error),
    /// No answer came, and trying again was refused, either the change itself or the read before it. The first
    /// may have been done.
    Unsure(Error),
    /// What has to be read first couldn't be, so nothing was sent.
    NotSent(Error),
    /// Someone else has changed the context since, so it was left as it is. A change sent again gets this too
    /// when the first send was done after all and theirs came after it.
    Changed {
        /// The context as it is.
        now: Context,
    },
    /// The work ended before its answer, so it may have been done.
    Died,
}

impl Trouble {
    /// Whether the change may have been done all the same.
    pub fn may_be_done(&self) -> bool {
        match self {
            Self::Failed(error) => {
                let is_unread = matches!(
                    error,
                    Error::Service(
                        ServiceError::Decode {
                            status: 200..=299,
                            ..
                        } | ServiceError::TooLarge { .. }
                    )
                );
                is_unread || is_unanswered(error)
            }
            Self::Unsure(_) | Self::Died => true,
            Self::NotSent(_) | Self::Changed { .. } => false,
        }
    }

    /// Whether the same change can still be done later, as far as anyone knows.
    pub(crate) fn may_pass(&self) -> bool {
        let is_passing =
            matches!(self, Self::Failed(error) | Self::NotSent(error) if error.is_transient());
        is_passing || self.may_be_done()
    }
}

impl fmt::Display for Trouble {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Failed(error) if is_unanswered(error) => {
                write!(f, "No answer came, so it may have been done: {error}.")
            }
            Self::Failed(error) if self.may_be_done() => {
                write!(f, "It may have been done: {error}.")
            }
            Self::Failed(error) => error.fmt(f),
            Self::Unsure(error) => {
                write!(
                    f,
                    "No answer came, so it may have been done. Trying again failed: {error}."
                )
            }
            Self::NotSent(error) => write!(f, "Nothing was changed: {error}."),
            Self::Changed { now } => {
                write!(
                    f,
                    "Someone else has changed {} since, so it was left as it is.",
                    now.name()
                )
            }
            Self::Died => f.write_str("The work for it ended early, so it may have been done."),
        }
    }
}

/// Whether nothing came back.
pub(crate) fn is_unanswered(error: &Error) -> bool {
    matches!(
        error,
        Error::Service(ServiceError::Network(_) | ServiceError::Timeout)
    )
}

impl From<Error> for Trouble {
    fn from(error: Error) -> Self {
        Self::Failed(error)
    }
}
