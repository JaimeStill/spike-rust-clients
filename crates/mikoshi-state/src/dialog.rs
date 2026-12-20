//! What each dialog holds, and the command it comes to.

use std::fmt;

use mikoshi_domain::contexts::{Move, Name, NewContext};
use mikoshi_domain::error::Error;
use mikoshi_domain::filter::Filter;
use mikoshi_domain::id::{ContextId, ItemId};
use mikoshi_domain::search::{Conditions, Query};
use mikoshi_domain::time::Zone;

use crate::command::{Change, Command, Field, Kind, Refusal};
use crate::filter::FilterDraft;
use crate::location::{Location, Terms};
use crate::tree::Tree;

/// The open dialog, with what was filled in so far.
#[derive(Debug, Clone, PartialEq)]
pub enum Dialog {
    /// What the keys do.
    Help,
    /// Making a context.
    CreateContext {
        /// The context to make it in.
        parent: Subject,
        /// Its name.
        name: String,
        /// Its kind.
        kind: Kind,
        /// Its filter, which counts for a query context alone, and is kept while the other kind is chosen.
        filter: FilterDraft,
    },
    /// Renaming a context.
    RenameContext {
        /// The context.
        context: Subject,
        /// Its new name.
        name: String,
    },
    /// Moving a context.
    MoveContext {
        /// The context.
        context: Subject,
        /// The tree to choose from.
        tree: Tree,
        /// The context to move it into, once one is chosen.
        parent: Option<ContextId>,
    },
    /// Deleting a context.
    DeleteContext {
        /// The context.
        context: Subject,
        /// How many contexts below it go with it, as the service last said. It is 0 until it was asked.
        descendants: u64,
    },
    /// Deleting an item.
    DeleteItem {
        /// The item.
        item: ItemId,
        /// Its name.
        name: String,
        /// How many contexts lose it.
        placements: usize,
    },
    /// Narrowing a search.
    FilterSearch {
        /// The context it searches.
        context: ContextId,
        /// What it finds, when it was asked for something.
        query: Option<Query>,
        /// The conditions.
        filter: FilterDraft,
    },
}

/// The context a dialog is about. It shows as its path of names, or as its id when they aren't known.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Subject {
    /// Its id.
    pub id: ContextId,
    /// The names from below the root down to it.
    pub names: Vec<String>,
}

impl fmt::Display for Subject {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.names[..] {
            [] if self.id == ContextId::ROOT => f.write_str("root"),
            [] => self.id.fmt(f),
            names => f.write_str(&names.join("/")),
        }
    }
}

fn unfinished(error: Error) -> Refusal {
    Refusal::Unfinished(error.to_string())
}

impl Dialog {
    /// What it is called.
    pub fn title(&self) -> &'static str {
        match self {
            Self::Help => "Keyboard shortcuts",
            Self::CreateContext { .. } => "New context",
            Self::RenameContext { .. } => "Rename context",
            Self::MoveContext { .. } => "Move context",
            Self::DeleteContext { .. } => "Delete context",
            Self::DeleteItem { .. } => "Delete item",
            Self::FilterSearch { .. } => "Filters",
        }
    }

    /// What its button that goes ahead says, if it has one.
    pub fn action(&self) -> Option<String> {
        Some(match self {
            Self::Help => return None,
            Self::CreateContext { .. } => "Create".to_owned(),
            Self::RenameContext { .. } => "Rename".to_owned(),
            Self::MoveContext { .. } => "Move".to_owned(),
            Self::DeleteContext { descendants, .. } => match descendants {
                0 => "Delete".to_owned(),
                1 => "Delete it and its 1 descendant".to_owned(),
                count => format!("Delete it and its {count} descendants"),
            },
            Self::DeleteItem { .. } => "Delete".to_owned(),
            Self::FilterSearch { .. } => "Apply".to_owned(),
        })
    }

    /// The command that goes ahead with what is filled in, or what is missing. It is the same command a person
    /// could have given with no dialog.
    pub fn command(&self, zone: &Zone) -> Result<Command, Refusal> {
        Ok(match self {
            Self::Help => return Err(Refusal::NotThere),
            Self::CreateContext {
                parent,
                name,
                kind,
                filter,
            } => Command::Change(Change::CreateContext(NewContext {
                parent: parent.id,
                name: Name::new(name.as_str()).map_err(unfinished)?,
                filter: match kind {
                    Kind::Explicit => None,
                    Kind::Query => {
                        let filter = filter.read(zone).and_then(Filter::new);
                        Some(filter.map_err(unfinished)?)
                    }
                },
            })),
            Self::RenameContext { context, name } => {
                let name = Name::new(name.as_str()).map_err(unfinished)?;
                Command::Change(Change::RenameContext(context.id, name))
            }
            Self::MoveContext {
                context, parent, ..
            } => {
                let missing =
                    || Refusal::Unfinished("Choose a context to move it into.".to_owned());
                let parent = parent.ok_or_else(missing)?;
                let to = Move { parent, name: None };
                Command::Change(Change::MoveContext(context.id, to))
            }
            Self::DeleteContext {
                context,
                descendants,
            } => Command::Change(Change::DeleteContext {
                context: context.id,
                descendants: *descendants,
            }),
            Self::DeleteItem { item, .. } => Command::Change(Change::DeleteItem(*item)),
            Self::FilterSearch {
                context,
                query,
                filter,
            } => {
                let conditions = filter.read(zone).and_then(Conditions::new);
                Command::Open(Location::Search {
                    context: *context,
                    terms: Terms {
                        query: query.clone(),
                        conditions: conditions.map_err(unfinished)?,
                    },
                })
            }
        })
    }

    /// The text in one of its fields, if it has that field.
    pub fn text(&self, field: Field) -> Option<&str> {
        match (self, field) {
            (Self::CreateContext { name, .. } | Self::RenameContext { name, .. }, Field::Name) => {
                Some(name)
            }
            (_, Field::Condition(index)) => Some(self.filter()?.drafts().get(index)?.text()),
            _ => None,
        }
    }

    /// The conditions being edited, if it shows any.
    pub fn filter(&self) -> Option<&FilterDraft> {
        match self {
            Self::CreateContext {
                kind: Kind::Query,
                filter,
                ..
            }
            | Self::FilterSearch { filter, .. } => Some(filter),
            _ => None,
        }
    }

    pub(crate) fn filter_mut(&mut self) -> Option<&mut FilterDraft> {
        match self {
            Self::CreateContext { filter, .. } | Self::FilterSearch { filter, .. } => Some(filter),
            _ => None,
        }
    }

    pub(crate) fn tree(&self) -> Option<&Tree> {
        match self {
            Self::MoveContext { tree, .. } => Some(tree),
            _ => None,
        }
    }

    pub(crate) fn tree_mut(&mut self) -> Option<&mut Tree> {
        match self {
            Self::MoveContext { tree, .. } => Some(tree),
            _ => None,
        }
    }
}
