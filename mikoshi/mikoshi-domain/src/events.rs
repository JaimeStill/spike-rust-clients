//! What happens in the service, as it happens, whoever did it.
//!
//! An [`Event`] says what changed and not how it is now, so a client takes it as a reason to read again. That
//! makes one that comes twice, late, or out of order harmless.

use std::collections::VecDeque;

use native_core::error::Error as ServiceError;
use native_core::events::{Event as Told, Reconnect, Step};
use native_http::client::Client;
use native_http::events::Follow;
use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::value::RawValue;

use crate::digest::Sha256;
use crate::entry::{Entry, Unreadable};
use crate::error::Error;
use crate::id::{ContextId, ItemId, RuleId, SessionId};
use crate::signals::Signal;
use crate::stages::{Progress, STAGE_TYPES};
use crate::time::Timestamp;
use crate::word::UnknownWord;

/// How many event ids a feed remembers, to leave out one that comes again.
const REMEMBERED: usize = 1024;

/// One thing that happened.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Event {
    /// Its id, the same each time it comes.
    pub id: String,
    /// When.
    pub time: Option<Timestamp>,
    /// What.
    pub what: Happening,
}

/// What an event says happened.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Happening {
    /// A context was made, renamed, or moved, and is in this one now.
    ContextPut {
        /// The context.
        context: ContextId,
        /// The one it is in, or `None` for the root.
        parent: Option<ContextId>,
        /// Which of the three it was.
        how: Put,
    },
    /// A context was deleted.
    ContextDeleted(ContextId),
    /// An item was placed in a context, or taken out of it.
    Placed {
        /// The item.
        item: ItemId,
        /// The context.
        context: ContextId,
    },
    /// An item was made.
    ItemMade(ItemId),
    /// An item was deleted.
    ItemDeleted(ItemId),
    /// The ingest of a content came further, ended, or was started again.
    Ingest(Sha256),
    /// A session was made, or was renamed by a person. The name that its first message gives it no event tells.
    SessionPut {
        /// The context it is in.
        context: ContextId,
        /// The session.
        session: SessionId,
    },
    /// A session was deleted. One that goes with its context no event tells.
    SessionDeleted {
        /// The context it was in.
        context: ContextId,
        /// The session.
        session: SessionId,
    },
    /// A session has another turn.
    Turn {
        /// The context it is in.
        context: ContextId,
        /// The session.
        session: SessionId,
    },
    /// A session waits for a person's decision, or did when this was told.
    Asks(SessionId),
    /// Someone decided on the calls a session waited with.
    Decided {
        /// The session.
        session: SessionId,
        /// The rules that were added for the calls that were allowed for always. The service sends no
        /// [`Rules`](Self::Rules) for these, and doesn't say on which contexts they are.
        rules: Vec<RuleId>,
    },
    /// A rule was added to a context, or removed from it.
    Rules(ContextId),
    /// All that the service held was put back to its beginning.
    Reset,
    /// Something this client has no name for.
    Unknown(UnknownWord),
}

/// What put a context where it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Put {
    /// It was made there.
    Made,
    /// It was given another name.
    Renamed,
    /// It was moved there.
    Moved,
}

/// The types of the events this client has names for. Asking for these alone leaves out the jobs' own, which
/// are far more.
pub const KNOWN_TYPES: [&str; 21] = [
    "mikoshi.context.created",
    "mikoshi.context.renamed",
    "mikoshi.context.moved",
    "mikoshi.context.deleted",
    "mikoshi.context.item.added",
    "mikoshi.context.item.removed",
    "mikoshi.item.created",
    "mikoshi.item.deleted",
    "mikoshi.content.batch.committed",
    "mikoshi.content.ingested",
    "mikoshi.content.ingest.ended",
    "mikoshi.content.ingest.retried",
    "mikoshi.chat.session.created",
    "mikoshi.chat.session.renamed",
    "mikoshi.chat.session.deleted",
    "mikoshi.chat.turn.committed",
    "mikoshi.chat.interaction.required",
    "mikoshi.chat.interaction.decided",
    "mikoshi.chat.rule.added",
    "mikoshi.chat.rule.removed",
    "mikoshi.database.reset",
];

/// An event as the service writes one, around what its type makes of it.
pub(crate) struct Sent<'a> {
    pub(crate) kind: &'a str,
    pub(crate) subject: &'a str,
    pub(crate) time: Option<Timestamp>,
    pub(crate) correlation: Option<&'a str>,
    pub(crate) data: &'a str,
}

/// Reads one, and what `of` makes of it.
pub(crate) fn read_event<T>(
    json: &str,
    of: impl FnOnce(&str, Sent<'_>) -> serde_json::Result<T>,
) -> (Option<String>, Entry<T, String>) {
    #[derive(Deserialize)]
    struct Envelope {
        id: String,
        #[serde(rename = "type")]
        kind: String,
        #[serde(default)]
        subject: String,
        #[serde(default)]
        time: Option<Timestamp>,
        #[serde(default, rename = "correlationid")]
        correlation: Option<String>,
        #[serde(default)]
        data: Option<Box<RawValue>>,
    }
    #[derive(Deserialize)]
    struct Named {
        id: Option<String>,
    }
    let read = serde_json::from_str(json).and_then(|envelope: Envelope| {
        let sent = Sent {
            kind: &envelope.kind,
            subject: &envelope.subject,
            time: envelope.time,
            correlation: envelope.correlation.as_deref(),
            data: envelope.data.as_deref().map_or("null", RawValue::get),
        };
        of(&envelope.id, sent)
    });
    let named = serde_json::from_str::<Named>(json).ok();
    let id = named.and_then(|named| named.id);
    let read = read.map_err(|error| Unreadable {
        id: id.clone(),
        reason: error.to_string(),
    });
    (id, read)
}

impl Event {
    /// Reads one as the service sends it.
    fn read(json: &str) -> (Option<String>, Entry<Self, String>) {
        read_event(json, |id, sent| {
            Ok(Self {
                what: happening(sent.kind.to_owned(), sent.subject, sent.data)?,
                id: id.to_owned(),
                time: sent.time,
            })
        })
    }
}

fn happening(kind: String, subject: &str, data: &str) -> serde_json::Result<Happening> {
    #[derive(Deserialize)]
    struct Context {
        id: ContextId,
        parent_id: Option<ContextId>,
    }
    #[derive(Deserialize)]
    struct Id<T> {
        id: T,
    }
    #[derive(Deserialize)]
    struct Reference {
        context_id: ContextId,
        item_id: ItemId,
    }
    #[derive(Deserialize)]
    struct Content {
        sha256: Sha256,
    }
    #[derive(Deserialize)]
    struct InSession {
        session_id: SessionId,
    }
    #[derive(Deserialize)]
    struct Decisions {
        session_id: SessionId,
        #[serde(default)]
        calls: Vec<DecidedCall>,
    }
    #[derive(Deserialize)]
    struct DecidedCall {
        #[serde(default)]
        rule_id: Option<RuleId>,
    }
    #[derive(Deserialize)]
    struct Session {
        id: SessionId,
        context_id: ContextId,
    }
    #[derive(Deserialize)]
    struct OnContext {
        context_id: ContextId,
    }
    fn of<T: DeserializeOwned>(data: &str) -> serde_json::Result<T> {
        serde_json::from_str(data)
    }
    let put = |how| {
        let Context { id, parent_id } = of(data)?;
        Ok(Happening::ContextPut {
            context: id,
            parent: parent_id,
            how,
        })
    };
    Ok(match kind.as_str() {
        "mikoshi.context.created" => return put(Put::Made),
        "mikoshi.context.renamed" => return put(Put::Renamed),
        "mikoshi.context.moved" => return put(Put::Moved),
        "mikoshi.context.deleted" => Happening::ContextDeleted(of::<Id<ContextId>>(data)?.id),
        "mikoshi.context.item.added" | "mikoshi.context.item.removed" => {
            let Reference {
                context_id,
                item_id,
            } = of(data)?;
            Happening::Placed {
                item: item_id,
                context: context_id,
            }
        }
        "mikoshi.item.created" => Happening::ItemMade(of::<Id<ItemId>>(data)?.id),
        "mikoshi.item.deleted" => Happening::ItemDeleted(of::<Id<ItemId>>(data)?.id),
        kind if kind.starts_with("mikoshi.content.") => {
            Happening::Ingest(of::<Content>(data)?.sha256)
        }
        "mikoshi.chat.turn.committed" => Happening::Turn {
            context: serde_json::from_value(subject.into())?,
            session: of::<InSession>(data)?.session_id,
        },
        "mikoshi.chat.session.created" | "mikoshi.chat.session.renamed" => {
            let Session { id, context_id } = of(data)?;
            Happening::SessionPut {
                context: context_id,
                session: id,
            }
        }
        "mikoshi.chat.session.deleted" => {
            let Session { id, context_id } = of(data)?;
            Happening::SessionDeleted {
                context: context_id,
                session: id,
            }
        }
        "mikoshi.chat.interaction.required" => Happening::Asks(of::<InSession>(data)?.session_id),
        "mikoshi.database.reset" => Happening::Reset,
        "mikoshi.chat.interaction.decided" => {
            let Decisions { session_id, calls } = of(data)?;
            Happening::Decided {
                session: session_id,
                rules: calls.into_iter().filter_map(|call| call.rule_id).collect(),
            }
        }
        "mikoshi.chat.rule.added" | "mikoshi.chat.rule.removed" => {
            Happening::Rules(of::<OnContext>(data)?.context_id)
        }
        _ => Happening::Unknown(UnknownWord::new(kind)),
    })
}

/// The operations on events.
#[derive(Debug, Clone)]
pub struct Events {
    client: Client,
}

impl Events {
    /// Makes the service over `client`.
    pub fn new(client: Client) -> Self {
        Self { client }
    }
}

/// Queries, which change nothing.
impl Events {
    /// Reads what happens from now on, of the types this client [knows](KNOWN_TYPES). It goes on for as long
    /// as it is read, whatever breaks, and [says](Heard) when something may have been missed.
    pub fn feed(&self, reconnect: Reconnect) -> Result<Feed, Error> {
        let mut query = types(&KNOWN_TYPES);
        query.push(("start", "end".to_owned()));
        self.read(query, Event::read, reconnect)
    }

    /// Reads what became of `item`'s ingest, from the oldest event the service keeps, and then as it
    /// happens. After each [`Heard::Connected`] with `missed` it starts from the oldest again, so what was made
    /// of the events before has to be dropped.
    pub fn of_item(&self, item: ItemId, reconnect: Reconnect) -> Result<Feed<Progress>, Error> {
        let mut query = types(&STAGE_TYPES);
        query.push(("item", item.to_string()));
        self.read(query, Progress::read, reconnect)
    }

    /// Reads every event from now on, for the signal-flow view. It is a read of its own beside the [feed](Self::feed):
    /// that one lasts as long as the client and leaves the jobs' own events out, which are most of all there are.
    pub fn signals(&self, reconnect: Reconnect) -> Result<Feed<Signal>, Error> {
        let query = vec![("start", "end".to_owned())];
        self.read(query, Signal::read_named, reconnect)
    }

    fn read<T>(
        &self,
        query: Vec<(&'static str, String)>,
        read: Read<T>,
        reconnect: Reconnect,
    ) -> Result<Feed<T>, Error> {
        Ok(Feed {
            follow: follow(&self.client, &query, reconnect)?,
            read,
            seen: VecDeque::new(),
        })
    }
}

/// Reads an event from its JSON, with its id when that could be read.
type Read<T> = fn(&str) -> (Option<String>, Entry<T, String>);

fn types(types: &[&str]) -> Vec<(&'static str, String)> {
    types.iter().map(|&it| ("type", it.to_owned())).collect()
}

fn follow(
    client: &Client,
    query: &[(&'static str, String)],
    reconnect: Reconnect,
) -> Result<Follow, Error> {
    let query: Vec<(&str, &str)> = query
        .iter()
        .map(|(name, it)| (*name, it.as_str()))
        .collect();
    Ok(client.follow(&["events"], &query, None, reconnect)?)
}

/// What a [`Feed`] hears.
#[derive(Debug, Clone, PartialEq)]
pub enum Heard<T = Event> {
    /// It is connected. With `missed`, things may have happened that it never tells of, so what was read
    /// before has to be read again. That is so the first time, and after a break with nothing to resume from.
    Connected {
        /// Whether something may be missing.
        missed: bool,
    },
    /// Something happened. One that can't be read still says that something did.
    Event(Entry<T, String>),
    /// It couldn't connect, for the first time or after a break, and goes on trying. It is told once until it is connected or
    /// lost. A break that the next try mends isn't told: it is ordinary, and nothing to alarm a person with.
    Reconnecting,
    /// It still can't connect after all its tries, or the service said it is away for long, and it goes on trying at longer
    /// intervals.
    Lost(Error),
}

/// What happens in the service, across every break.
#[derive(Debug)]
pub struct Feed<T = Event> {
    read: Read<T>,
    follow: Follow,
    seen: VecDeque<String>,
}

impl<T> Feed<T> {
    /// What it hears next. Cancelling this loses nothing.
    ///
    /// An event that comes again is left out. After [`Heard::Lost`] it rests as [`Follow`] does, and tries again, from where
    /// it was when it can, and from now when the service doesn't know that place any more or can't get past it.
    pub async fn next(&mut self) -> Heard<T> {
        loop {
            match self.follow.step().await {
                Ok(Step::Opened) => {
                    let missed = self.follow.cursor().is_none();
                    if missed {
                        // What comes now may have come before, and is wanted again.
                        self.seen.clear();
                    }
                    return Heard::Connected { missed };
                }
                Ok(Step::Reconnecting) => return Heard::Reconnecting,
                Ok(Step::Event(sent)) => {
                    if let Some(event) = self.hear(&sent) {
                        return Heard::Event(event);
                    }
                }
                Err(error) => {
                    let is_stuck = matches!(
                        error,
                        ServiceError::UnknownCursor(_)
                            | ServiceError::TooLarge { .. }
                            | ServiceError::Decode { .. }
                    );
                    if is_stuck {
                        self.follow.restart();
                    }
                    // A cursor the service forgot is ordinary, so a new read starts at once.
                    if matches!(error, ServiceError::UnknownCursor(_)) {
                        continue;
                    }
                    return Heard::Lost(error.into());
                }
            }
        }
    }

    fn hear(&mut self, sent: &Told) -> Option<Entry<T, String>> {
        let (id, event) = (self.read)(&sent.data);
        if let Some(id) = id {
            if self.seen.contains(&id) {
                return None;
            }
            if self.seen.len() == REMEMBERED {
                self.seen.pop_front();
            }
            self.seen.push_back(id);
        }
        Some(event)
    }
}
