//! One file on its way into a context, and how it stands.

use std::fmt;
use std::path::Path;

use mikoshi_domain::error::Error;
use mikoshi_domain::id::{ContextId, ItemId};
use mikoshi_domain::time::Timestamp;
use mikoshi_domain::uploads::{Doing, Now, Order, Reached};
use native_core::error::Error as ServiceError;

use crate::disk::Noted;
use crate::handed::{name_of, named_in};
use crate::location::Location;
use crate::request::{Listen, Source, Trouble};

/// What is said of one whose context was gone as it arrived. Its content may be in others from before.
const HOMELESS: &str = "arrived, but its context is gone, so it was put in none";

/// Tells one upload of this client from the others.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct UploadId(pub(crate) u64);

/// One file on its way into a context, or there.
#[derive(Debug, Clone, PartialEq)]
pub struct Upload {
    id: UploadId,
    /// As far as it is known to be.
    order: Order,
    /// As it was when the work on it began, which names that work.
    from: Order,
    /// The turn that work was asked in.
    turn: u64,
    name: String,
    /// The folder the file is in, where another upload's is called the same.
    folder: Option<String>,
    now: Option<Now>,
    /// When this client first began to send it.
    began: Option<Timestamp>,
    stage: Stage,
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
    /// It arrived, and its context was gone by then. It is this item, which was put in none.
    Homeless(ItemId),
    /// It was cancelled after the service had all of it. It is this item, which isn't in its context.
    Left(ItemId),
}

impl Upload {
    pub(super) fn new(id: UploadId, order: Order, stage: Stage) -> Self {
        Self {
            id,
            name: name_of(&order.path),
            folder: None,
            from: order.clone(),
            order,
            turn: 0,
            now: None,
            began: None,
            stage,
        }
    }

    /// Its id.
    pub fn id(&self) -> UploadId {
        self.id
    }

    /// The file's name, [safe to show](crate::handed::shown).
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The folder the file is in, safe to show too, where another upload's file in another folder is called the same.
    pub fn folder(&self) -> Option<&str> {
        self.folder.as_deref()
    }

    /// What tells it from every other upload into its context: the file's name, and its folder where that is needed.
    pub fn said(&self) -> String {
        named_in(&self.name, self.folder())
    }

    /// Where the file is.
    pub(super) fn path(&self) -> &Path {
        &self.order.path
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

    /// How many bytes of how many the service has, or has on their way while they are sent, once that is known. What was on
    /// its way as it stopped may be lost.
    pub fn sent(&self) -> Option<(u64, u64)> {
        let now = self.now.as_ref()?;
        let sent = match now.doing {
            _ if self.is_stopped() => now.kept?,
            Doing::Reading(_) => 0,
            Doing::Sending(sent) => sent,
            Doing::Finishing | Doing::Placing => now.length,
            Doing::Waiting(_) => return None,
        };
        Some((sent, self.length()?))
    }

    /// How long the file is, once that is known.
    pub fn length(&self) -> Option<u64> {
        // One that had arrived before says no length.
        let length = self.now.as_ref()?.length;
        (length > 0).then_some(length)
    }

    /// The item it became, where that can be opened from its context.
    pub fn item(&self) -> Option<ItemId> {
        match self.stage {
            Stage::Done { item, .. } | Stage::Left(item) => Some(item),
            _ => None,
        }
    }

    /// The item it became, wherever that is, with when this client began to send it.
    pub(crate) fn became(&self) -> Option<(ItemId, Timestamp)> {
        let item = match self.stage {
            Stage::Homeless(item) => Some(item),
            _ => self.item(),
        };
        Some((item?, self.began?))
    }

    /// Whether nothing more is done for it, whatever a person does.
    pub fn is_over(&self) -> bool {
        self.item().is_some() || self.is_homeless()
    }

    /// Whether it arrived and was put in no context, since its own was gone.
    pub fn is_homeless(&self) -> bool {
        matches!(self.stage, Stage::Homeless(_))
    }

    /// Whether it didn't come where it was to go, by no wish of the person's.
    pub fn has_failed(&self) -> bool {
        matches!(self.stage, Stage::Failed(_)) || self.is_homeless()
    }

    /// Whether nobody knows if the service has made an item of it: it stopped after all of it was sent, and no answer has
    /// come to that. What was refused since may have been the question, and not the file. Going on with it finds out, and
    /// makes no second one.
    pub fn may_be_there(&self) -> bool {
        matches!(
            (&self.stage, &self.order.reached),
            (Stage::Failed(_), Reached::Sent(_))
        )
    }

    /// What is known of one that the service has as an item, and that stopped before it was known to be in its context. Going
    /// on with it places it, and does so once.
    fn unplaced(&self) -> Option<&'static str> {
        let (Stage::Failed(why), Reached::Arrived(_)) = (&self.stage, &self.order.reached) else {
            return None;
        };
        // The answer to its placing may be all that was lost.
        let may_be_placed = Trouble::Failed(why.clone()).may_be_done();
        Some(if may_be_placed {
            "arrived, but may not be in the context yet"
        } else {
            "arrived, but isn't in the context yet"
        })
    }

    /// What a person is told of its failure, if it failed.
    pub(crate) fn failure(&self) -> Option<String> {
        let name = &self.name;
        let why = match &self.stage {
            Stage::Failed(why) => why,
            Stage::Homeless(_) => {
                return Some(format!(
                    "{name} {HOMELESS}. Choosing the file again for another context puts it there."
                ));
            }
            _ => return None,
        };
        Some(if let Some(unplaced) = self.unplaced() {
            format!("{name} {unplaced}: {why}. Trying again places it.")
        } else if self.may_be_there() {
            format!("No answer came to all of {name}, so it may have arrived: {why}.")
        } else {
            format!("{name} wasn't uploaded: {why}.")
        })
    }

    /// Whether going on with it is for the person to say.
    pub fn is_stopped(&self) -> bool {
        matches!(self.stage, Stage::Paused | Stage::Failed(_))
    }

    /// Where it is, or is to go.
    pub(crate) fn place(&self) -> Location {
        let context = self.order.context;
        match self.item() {
            Some(item) => Location::Item { context, item },
            None => Location::Context(context),
        }
    }
}

/// What becomes of it, which only the uploads' own [model](super::Model) says.
impl Upload {
    /// Puts it in `stage`, with the work for that beginning from what is known now.
    pub(super) fn begin(&mut self, stage: Stage, turn: u64) {
        self.from = self.order.clone();
        self.turn = turn;
        self.stage = stage;
    }

    /// Takes when the work began. One that goes on after a pause began before it.
    pub(super) fn begins(&mut self, at: Timestamp) {
        self.began = self.began.or(Some(at));
    }

    /// Takes how far the work came.
    pub(super) fn reach(&mut self, now: Now) {
        self.order.reached = now.reached.clone();
        self.now = Some(now);
    }

    /// Ends the work in `stage`.
    pub(super) fn end(&mut self, stage: Stage) {
        self.stage = stage;
    }

    /// Forgets what is shown of the work so far, and all that was reached where the file has changed since.
    pub(super) fn rewind(&mut self) {
        if let Stage::Failed(Error::Service(ServiceError::FileChanged)) = self.stage {
            self.order.reached = Reached::Nothing;
            self.began = None;
        }
        self.now = None;
    }

    /// Says which folder its file is in, or that nobody needs to know.
    pub(super) fn is_in(&mut self, folder: Option<String>) {
        self.folder = folder;
    }

    /// What is to be on disk of it: nothing once a person has nothing to do about it. The next client finds out anew that
    /// its context is gone, for a person who hasn't seen it.
    pub(super) fn to_note(&self) -> Option<Noted> {
        self.item().is_none().then(|| Noted {
            order: self.order.clone(),
            is_paused: self.stage == Stage::Paused,
        })
    }

    /// The work under way on it.
    pub(super) fn listen(&self) -> Option<Listen> {
        let (id, order) = (self.id, self.from.clone());
        let source = match self.stage {
            Stage::Going => Source::Upload(id, order),
            Stage::Cancelling => Source::Cancel(id, order),
            _ => return None,
        };
        Some(Listen {
            turn: self.turn,
            source,
        })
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
            Stage::Failed(error) => match self.unplaced() {
                Some(unplaced) => write!(f, "It {unplaced}: {error}. Try again places it"),
                None if self.may_be_there() => write!(f, "It may have arrived: {error}"),
                None => write!(f, "Not uploaded: {error}"),
            },
            Stage::Done {
                was_there: true, ..
            } => f.write_str("Already in this context"),
            Stage::Done { .. } => f.write_str("Uploaded"),
            Stage::Homeless(_) => write!(
                f,
                "It {HOMELESS}. Choose the file again for another context to put it there"
            ),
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
