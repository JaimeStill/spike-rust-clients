//! Items: the files, records, and analyses that contexts hold.

use std::collections::HashSet;
use std::num::{NonZeroU32, NonZeroUsize};
use std::time::Duration;

use native_core::error::Error as ServiceError;
use native_core::page::{Page, PageRequest};
use native_core::request::Write;
use native_http::client::Client;
use native_http::gather::{gather, gather_within};
use native_http::runtime::Bench;
use serde::{Deserialize, Deserializer};
use serde_json::value::RawValue;

use crate::content::pdf::Pdfs;
use crate::content::recording::Recordings;
use crate::contexts::Path;
use crate::digest::Sha256;
use crate::entry::{Entry, Listed, entries};
use crate::error::{Error, Lack};
use crate::id::{ContextId, DecisionId, ItemId, SessionId, SubagentId};
use crate::occurrence::Occurrence;
use crate::story::Story;
use crate::time::Timestamp;
use crate::word::words;

const READS_AT_ONCE: NonZeroUsize = NonZeroUsize::new(8).unwrap();

/// The routes, the way an item goes as it is read, as the web client lists them at `ce3a365`, after those of the service's
/// own reader of documents (docproc v0.12.0). It is a copy that nothing checks against
/// the service. A filter by another route is sent all the same.
pub const ROUTES: [&str; 11] = [
    "document",
    "office",
    "vision",
    "vision-converted",
    "nested",
    "onenote",
    "archive",
    "audio",
    "video",
    "text",
    "unrouted",
];

words! {
    /// What made an item.
    pub enum ItemType {
        /// An upload.
        File = "file",
        /// JSON that was posted.
        Record = "record",
        /// The chat, which keeps its [`Origin`].
        Analysis = "analysis",
    }
}

words! {
    /// How far the reading of an item's content into searchable text has come.
    pub enum IngestState {
        /// It waits to start.
        Pending = "pending",
        /// It is under way.
        Running = "running",
        /// All of it is searchable.
        Completed = "completed",
        /// It ended with parts missing.
        Incomplete = "incomplete",
        /// It ended in an error.
        Failed = "failed",
        /// It was stopped.
        Cancelled = "cancelled",
    }
}

impl IngestState {
    /// Whether it is over, unless it is retried. A state this client doesn't know isn't known to
    /// be, so it answers no.
    pub fn is_ended(&self) -> bool {
        matches!(
            self,
            Self::Completed | Self::Incomplete | Self::Failed | Self::Cancelled
        )
    }

    /// Whether the service takes a [retry](Items::retry) from it. A state this client doesn't know isn't
    /// known to be retryable, so it answers no.
    pub fn is_retryable(&self) -> bool {
        matches!(self, Self::Incomplete | Self::Failed | Self::Cancelled)
    }
}

/// A length in bytes in words, as in "6.8 MB": in steps of a thousand, to a tenth, as the web client says it. No line
/// breaks between the number and its unit.
pub fn size_in_words(bytes: u64) -> String {
    const STEPS: [&str; 5] = ["kB", "MB", "GB", "TB", "PB"];
    if bytes < 1000 {
        return format!("{bytes}\u{a0}byte{}", if bytes == 1 { "" } else { "s" });
    }
    let mut unit = 1000_u64;
    let mut step = 0;
    while step + 1 < STEPS.len() && bytes / unit >= 1000 {
        (unit, step) = (unit * 1000, step + 1);
    }
    // Halves go up.
    let tenths = (u128::from(bytes) * 10 + u128::from(unit) / 2) / u128::from(unit);
    let (whole, tenth) = (tenths / 10, tenths % 10);
    let whole = if whole >= 1000 {
        format!("{},{:03}", whole / 1000, whole % 1000)
    } else {
        whole.to_string()
    };
    let tenth = if tenth == 0 {
        String::new()
    } else {
        format!(".{tenth}")
    };
    format!("{whole}{tenth}\u{a0}{}", STEPS[step])
}

/// One item, as every list has it.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Item {
    /// Its id.
    pub id: ItemId,
    /// What made it.
    #[serde(rename = "type")]
    pub item_type: ItemType,
    /// Its name, such as a file's.
    pub name: String,
    /// Its content's media type.
    pub media_type: String,
    /// Its content's SHA-256. Items with the same content share it.
    pub sha256: Sha256,
    /// Its content's length in bytes.
    pub size: u64,
    /// The way its content is processed, such as `document` or `audio`.
    pub route: String,
    /// The format its content shows itself to be, such as `pdf`, when it shows one.
    pub kind: Option<String>,
    /// How long it plays, for a recording whose ingest is complete.
    #[serde(deserialize_with = "seconds")]
    pub duration: Option<Duration>,
    /// When it was made.
    #[serde(rename = "created_at")]
    pub created: Timestamp,
    /// The contexts it is placed in, the earliest placement first. One that only selects it by a
    /// filter isn't among them.
    #[serde(rename = "contexts")]
    pub placements: Vec<ContextId>,
    /// How far its content's ingest is. An item sent without one has no ingest yet.
    #[serde(default = "pending")]
    pub ingest: IngestState,
}

fn seconds<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Option<Duration>, D::Error> {
    let seconds = Option::<f64>::deserialize(deserializer)?;
    let duration = seconds.map(Duration::try_from_secs_f64).transpose();
    duration.map_err(serde::de::Error::custom)
}

fn pending() -> IngestState {
    IngestState::Pending
}

impl Listed for Item {
    type Id = ItemId;
}

impl Item {
    /// Where a list of everything `context` covers should say this item is: the first of its
    /// placements among `paths` that lies below `context`. `None` when it is placed in `context`
    /// itself, and when only a filter selects it.
    pub fn placed_below<'a>(&self, context: ContextId, paths: &'a [Path]) -> Option<&'a Path> {
        if self.placements.contains(&context) {
            return None;
        }
        self.placements.iter().find_map(|placement| {
            paths.iter().find(|path| {
                let end = path.contexts().last();
                end.is_some_and(|end| end.id() == *placement) && path.passes(context)
            })
        })
    }
}

/// One item, as its own read has it.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct ItemDetail {
    /// What every list has of it.
    #[serde(flatten)]
    pub item: Item,
    /// Where it came from.
    #[serde(default)]
    pub origin: Provenance,
}

/// What an item's own read says of where the item came from.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(from = "Option<Box<RawValue>>")]
pub enum Provenance {
    /// Nothing, as for every item but an analysis.
    #[default]
    None,
    /// An analysis's origin.
    Known(Box<Origin>),
    /// Something this client can't read. The item still reads.
    Unreadable,
}

impl From<Option<Box<RawValue>>> for Provenance {
    fn from(json: Option<Box<RawValue>>) -> Self {
        json.map_or(Self::None, |json| {
            serde_json::from_str(json.get()).map_or(Self::Unreadable, Self::Known)
        })
    }
}

/// Where an analysis came from. What it names may have been deleted since.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(from = "SentOrigin")]
pub struct Origin {
    /// The context of the chat that made it.
    pub context: ContextId,
    /// The chat session that made it.
    pub session: SessionId,
    /// The model that wrote it.
    pub model: String,
    /// The texts it cites.
    pub citations: Vec<Citation>,
    /// How it was made.
    pub making: Making,
}

/// How an analysis was made.
#[derive(Debug, Clone, PartialEq)]
pub enum Making {
    /// It is the answer of one turn of the chat.
    Answer {
        /// The turn's number, counted from 1.
        turn: NonZeroU32,
        /// The person's messages it answers.
        messages: Vec<String>,
        /// The agent's system prompt.
        system_prompt: String,
    },
    /// It was extracted from the context's items.
    Extraction {
        /// What to extract.
        instruction: String,
        /// The JSON Schema it follows, as JSON text.
        schema: String,
    },
    /// It is a sub-agent's answer about another context.
    Bound {
        /// The context the sub-agent worked over.
        target: ContextId,
        /// What it was asked.
        instruction: String,
        /// Its system prompt.
        system_prompt: String,
        /// The person's approval that let it run, or `None` when a rule allowed it.
        approval: Option<Approval>,
        /// The sub-agent, when the service kept it.
        subagent: Option<Subagent>,
    },
    /// In a way this client can't read.
    Unreadable,
}

impl Making {
    /// The system prompt it was made with, where the service keeps one.
    pub fn system_prompt(&self) -> Option<&str> {
        match self {
            Self::Answer { system_prompt, .. } | Self::Bound { system_prompt, .. } => {
                Some(system_prompt)
            }
            Self::Extraction { .. } | Self::Unreadable => None,
        }
    }
}

/// The sub-agent an analysis came from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Subagent {
    /// Its id, which is that of its own session.
    pub id: SubagentId,
    /// The analysis it made before this one, when it was resumed after making one.
    pub continues: Option<ItemId>,
}

/// A person's approval of a tool call.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Approval {
    /// The decision that gave it.
    #[serde(rename = "decision_id")]
    pub decision: DecisionId,
    /// When it was given.
    pub decided_at: Timestamp,
    /// The request that carried it, when that had an id.
    #[serde(default)]
    pub request_id: Option<String>,
}

/// A text an analysis cites.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Citation {
    /// The handle its content cites it by.
    pub handle: String,
    /// Every place the text occurs.
    pub occurrences: Vec<Occurrence>,
}

impl Listed for Citation {
    type Id = String;
    const ID: &'static str = "handle";
}

#[derive(Deserialize)]
struct SentOrigin {
    context_id: ContextId,
    session_id: SessionId,
    target_context_id: Option<ContextId>,
    turn_seq: Option<NonZeroU32>,
    model: String,
    system_prompt: Option<String>,
    messages: Option<Vec<String>>,
    instruction: Option<String>,
    schema: Option<Box<RawValue>>,
    citations: Vec<Citation>,
    approval: Option<Approval>,
    subagent_session_id: Option<SubagentId>,
    continues: Option<ItemId>,
}

impl From<SentOrigin> for Origin {
    fn from(sent: SentOrigin) -> Self {
        let making = match sent {
            SentOrigin {
                target_context_id: Some(target),
                instruction: Some(instruction),
                system_prompt: Some(system_prompt),
                ..
            } => Making::Bound {
                target,
                instruction,
                system_prompt,
                approval: sent.approval,
                subagent: sent.subagent_session_id.map(|id| Subagent {
                    id,
                    continues: sent.continues,
                }),
            },
            SentOrigin {
                target_context_id: None,
                turn_seq: Some(turn),
                messages: Some(messages),
                system_prompt: Some(system_prompt),
                ..
            } => Making::Answer {
                turn,
                messages,
                system_prompt,
            },
            SentOrigin {
                target_context_id: None,
                turn_seq: None,
                instruction: Some(instruction),
                schema: Some(schema),
                ..
            } => Making::Extraction {
                instruction,
                schema: schema.get().to_owned(),
            },
            _ => Making::Unreadable,
        };
        Self {
            context: sent.context_id,
            session: sent.session_id,
            model: sent.model,
            citations: sent.citations,
            making,
        }
    }
}

/// An ingest after a retry.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Retried {
    /// The content's SHA-256.
    pub sha256: Sha256,
    /// The processing profile it is read under.
    pub profile: String,
    /// Its state now.
    pub state: IngestState,
    /// How often it has been retried.
    pub retries: u32,
}

/// The operations on items, and on their places in contexts.
#[derive(Debug, Clone)]
pub struct Items {
    client: Client,
    bench: Bench,
    pdfs: Option<Pdfs>,
    recordings: Option<Recordings>,
}

impl Items {
    /// Makes the service over `client`.
    pub fn new(client: Client) -> Self {
        Self {
            client,
            bench: Bench::default(),
            pdfs: None,
            recordings: None,
        }
    }

    /// Has it show PDFs, by what draws them. Without that it shows none.
    #[must_use]
    pub fn drawing(self, pdfs: Option<Pdfs>) -> Self {
        Self { pdfs, ..self }
    }

    /// Has it play recordings, by what plays them. Without that it plays none.
    #[must_use]
    pub fn playing(self, recordings: Option<Recordings>) -> Self {
        Self { recordings, ..self }
    }

    pub(crate) fn recordings(&self) -> Option<&Recordings> {
        self.recordings.as_ref()
    }

    pub(crate) fn pdfs(&self) -> Option<&Pdfs> {
        self.pdfs.as_ref()
    }

    pub(crate) fn client(&self) -> &Client {
        &self.client
    }

    /// Where content is decoded.
    pub(crate) fn bench(&self) -> &Bench {
        &self.bench
    }
}

/// Queries, which change nothing.
impl Items {
    /// Reads one item, with an analysis's origin.
    pub async fn find(&self, id: ItemId) -> Result<ItemDetail, Error> {
        Ok(self.client.get(&["items", &id.to_string()], &[]).await?)
    }

    /// Reads what happened to an item's content.
    pub async fn story(&self, id: ItemId) -> Result<Story, Error> {
        let path = ["items", &id.to_string(), "ingest"];
        let read = self.client.get(&path, &[]).await;
        read.map_err(|error| Error::from(error).or_lacks(Lack::Story))
    }

    /// Reads each of `ids`, a few at once, and gives what became of each beside its id, in their order.
    /// One that can't be read doesn't stop the others.
    pub async fn find_each(&self, ids: &[ItemId]) -> Vec<(ItemId, Result<ItemDetail, Error>)> {
        let read = |id| async move { (id, self.find(id).await) };
        gather(READS_AT_ONCE, ids.iter().copied().map(read).collect()).await
    }

    /// Reads the names of `ids`, each once, such as for [`Answer::matches`](crate::search::Answer::matches).
    /// One that can't be read keeps its reason, which may be that the item is
    /// [gone](Error::is_gone). It takes `limit` in all at the most, and one that isn't read by then has timed out.
    pub async fn names(
        &self,
        ids: &[ItemId],
        limit: Duration,
    ) -> Vec<(ItemId, Result<String, Error>)> {
        let mut seen = HashSet::new();
        let ids: Vec<ItemId> = ids.iter().copied().filter(|&id| seen.insert(id)).collect();
        let reads = ids.iter().map(|&id| self.find(id)).collect();
        let found = gather_within(READS_AT_ONCE, limit, reads).await;
        let named = |(id, found): (ItemId, Option<Result<ItemDetail, Error>>)| {
            let found = found.unwrap_or(Err(Error::Service(ServiceError::Timeout)));
            (id, found.map(|found| found.item.name))
        };
        ids.into_iter().zip(found).map(named).collect()
    }

    /// Reads one page of every item, the oldest first.
    pub async fn all(&self, page: &PageRequest) -> Result<Page<Entry<Item, ItemId>>, Error> {
        Ok(entries(self.client.page(&["items"], &[], page).await?))
    }

    /// Reads one page of the items whose content is `sha256`, the oldest first.
    pub async fn of_content(
        &self,
        sha256: Sha256,
        page: &PageRequest,
    ) -> Result<Page<Entry<Item, ItemId>>, Error> {
        let sha256 = sha256.to_string();
        let query = [("sha256", sha256.as_str())];
        Ok(entries(self.client.page(&["items"], &query, page).await?))
    }

    /// Reads one page of the items `context` covers, the oldest first: those placed in it or in any
    /// context below it, and those a query context among them selects.
    pub async fn covered(
        &self,
        context: ContextId,
        page: &PageRequest,
    ) -> Result<Page<Entry<Item, ItemId>>, Error> {
        let path = ["contexts", &context.to_string(), "items"];
        Ok(entries(self.client.page(&path, &[], page).await?))
    }

    /// Whether `item` is placed in `context` itself. It isn't when either of them doesn't exist.
    pub async fn is_placed(&self, item: ItemId, context: ContextId) -> Result<bool, Error> {
        let placement = placement(item, context);
        let placement = placement.each_ref().map(String::as_str);
        match self.client.get(&placement, &[]).await.map_err(Error::from) {
            Ok(()) => Ok(true),
            Err(error) if error.is_gone() => Ok(false),
            Err(error) => Err(error),
        }
    }
}

/// Commands, which change what the service holds.
impl Items {
    /// Places `item` in `context`, which can't be a query context. Once it is there, placing it again
    /// changes nothing, so it is safe to send twice.
    ///
    /// Undoing it is a [`withdraw`](Self::withdraw), unless the item was there before, which the
    /// answer doesn't say. A caller keeps that from before, from the item's placements.
    pub async fn place(
        &self,
        item: ItemId,
        context: ContextId,
        write: &Write,
    ) -> Result<(), Error> {
        let placement = placement(item, context);
        let placement = placement.each_ref().map(String::as_str);
        Ok(self.client.put(&placement, &(), write).await?)
    }

    /// Takes `item` out of `context`, and leaves the item itself. When it isn't there, nothing
    /// changes, so it is safe to send twice.
    ///
    /// Undoing it is a [`place`](Self::place), if the item was there before, which the answer doesn't
    /// say. It then comes last among the item's placements.
    pub async fn withdraw(
        &self,
        item: ItemId,
        context: ContextId,
        write: &Write,
    ) -> Result<(), Error> {
        let placement = placement(item, context);
        let placement = placement.each_ref().map(String::as_str);
        Ok(self.client.delete(&placement, &[], write).await?)
    }

    /// Deletes an item, and takes it out of every context.
    ///
    /// It can't be undone. One sent again after a lost answer is refused where the first was done, which
    /// [`Operation::was_done`](crate::operation::Operation::was_done) reads from that.
    pub async fn delete(&self, id: ItemId, write: &Write) -> Result<(), Error> {
        let id = id.to_string();
        Ok(self.client.delete(&["items", &id], &[], write).await?)
    }

    /// Starts the ingest of an item's content again. [`Error::NotRetryable`] names the state of one
    /// that can't be, as [`IngestState::is_retryable`] says.
    ///
    /// It isn't safe to send twice. When the first did happen, the second is refused, or starts the
    /// ingest once more if it has failed again.
    pub async fn retry(&self, id: ItemId, write: &Write) -> Result<Retried, Error> {
        let path = ["items", &id.to_string(), "ingest", "retry"];
        let retried = self.client.post(&path, &(), write).await;
        retried.map_err(|error| {
            let state = match &error {
                ServiceError::Refused(problem) if problem.status == 409 => problem.member("state"),
                _ => None,
            };
            match state {
                Some(state) => Error::NotRetryable { state },
                None => error.into(),
            }
        })
    }
}

fn placement(item: ItemId, context: ContextId) -> [String; 4] {
    let [context, item] = [context.to_string(), item.to_string()];
    ["contexts".to_owned(), context, "items".to_owned(), item]
}
