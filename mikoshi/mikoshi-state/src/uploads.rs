//! Files on their way into contexts, as they show.

use std::fmt;

use mikoshi_domain::error::Error;
use mikoshi_domain::id::{ContextId, ItemId};
use mikoshi_domain::uploads::{Doing, Now, Order};

/// Tells one upload of this client from the others.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct UploadId(pub(crate) u64);

/// One file on its way into a context, or there.
#[derive(Debug, Clone, PartialEq)]
pub struct Upload {
    pub(crate) id: UploadId,
    /// As far as it is known to be.
    pub(crate) order: Order,
    /// As it was when the work on it began, which names that work.
    pub(crate) from: Order,
    pub(crate) turn: u64,
    pub(crate) name: String,
    pub(crate) now: Option<Now>,
    pub(crate) stage: Stage,
}

/// How an upload stands.
#[derive(Debug, Clone, PartialEq)]
pub enum Stage {
    /// Others go first.
    Waiting,
    /// It is sent.
    Going,
    /// The person stopped it for now.
    Paused,
    /// It is given up, and the service is told.
    Cancelling,
    /// It stopped, and can go on.
    Failed(Error),
    /// It is in its context.
    Done {
        /// As this item.
        item: ItemId,
        /// Whether it was in the context before.
        was_there: bool,
    },
    /// It was cancelled after the service had all of it. It is this item, which isn't in its context.
    Left(ItemId),
}

impl Upload {
    /// Its id.
    pub fn id(&self) -> UploadId {
        self.id
    }

    /// The file's name.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The context it goes in.
    pub fn context(&self) -> ContextId {
        self.order.context
    }

    /// How it stands.
    pub fn stage(&self) -> &Stage {
        &self.stage
    }

    /// What is done for it, as was told last.
    pub fn now(&self) -> Option<&Now> {
        self.now.as_ref()
    }

    /// The item it became.
    pub fn item(&self) -> Option<ItemId> {
        match self.stage {
            Stage::Done { item, .. } | Stage::Left(item) => Some(item),
            _ => None,
        }
    }

    /// Whether nothing more is done for it, whatever a person does.
    pub fn is_over(&self) -> bool {
        self.item().is_some()
    }

    /// Whether going on with it is for the person to say.
    pub fn is_stopped(&self) -> bool {
        matches!(self.stage, Stage::Paused | Stage::Failed(_))
    }

    pub(crate) fn place(&self) -> crate::location::Location {
        let context = self.order.context;
        match self.item() {
            Some(item) => crate::location::Location::Item { context, item },
            None => crate::location::Location::Context(context),
        }
    }
}

impl fmt::Display for Upload {
    /// How it stands, in a few words.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let part = |done: u64, length: u64| match length {
            0 => 100,
            length => u128::from(done) * 100 / u128::from(length),
        };
        match &self.stage {
            Stage::Waiting => f.write_str("Waiting"),
            Stage::Paused => f.write_str("Paused"),
            Stage::Cancelling => f.write_str("Cancelling\u{2026}"),
            Stage::Failed(error) => error.fmt(f),
            Stage::Done {
                was_there: true, ..
            } => f.write_str("Already in this context"),
            Stage::Done { .. } => f.write_str("Uploaded"),
            Stage::Left(_) => f.write_str("Cancelled too late: the service has it as an item"),
            Stage::Going => match self.now.as_ref().map(|now| (&now.doing, now.length)) {
                None => f.write_str("Starting\u{2026}"),
                Some((Doing::Reading(read), length)) => {
                    write!(f, "Reading, {}%", part(*read, length))
                }
                Some((Doing::Sending(sent), length)) => {
                    write!(f, "Sending, {}%", part(*sent, length))
                }
                Some((Doing::Finishing | Doing::Placing, _)) => f.write_str("Finishing\u{2026}"),
                Some((Doing::Waiting(error), _)) => write!(f, "Trying again: {error}"),
            },
        }
    }
}
