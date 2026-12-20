//! What happens in the service, as it happens, whoever did it.
//!
//! An [`Event`] says what changed and not how it is now, so a client takes it as a reason to read again. That
//! makes one that comes twice, late, or out of order harmless.

use std::collections::VecDeque;
use std::time::{Duration, Instant};

use native_sdk::client::Client;
use native_sdk::error::Error as ServiceError;
use native_sdk::events::{Event as Sent, Follow, Reconnect, Step};
use native_sdk::runtime::pause;
use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::value::RawValue;

use crate::digest::Sha256;
use crate::entry::{Entry, Unreadable};
use crate::error::Error;
use crate::id::{ContextId, ItemId, SessionId};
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
    /// A session has another turn.
    Turn {
        /// The context it is in.
        context: ContextId,
        /// The session.
        session: SessionId,
    },
    /// Someone decided on the calls a session waited with.
    Decided(SessionId),
    /// A rule was added to a context, or removed from it.
    Rules(ContextId),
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
pub const KNOWN_TYPES: [&str; 16] = [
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
    "mikoshi.chat.turn.committed",
    "mikoshi.chat.interaction.decided",
    "mikoshi.chat.rule.added",
    "mikoshi.chat.rule.removed",
];

impl Event {
    /// Reads one as the service sends it.
    fn read(json: &str) -> Entry<Self, String> {
        #[derive(Deserialize)]
        struct Envelope {
            id: String,
            #[serde(rename = "type")]
            kind: String,
            #[serde(default)]
            subject: Option<String>,
            #[serde(default)]
            time: Option<Timestamp>,
            #[serde(default)]
            data: Option<Box<RawValue>>,
        }
        #[derive(Deserialize)]
        struct Named {
            id: Option<String>,
        }
        let unreadable = |error: serde_json::Error| Unreadable {
            id: serde_json::from_str::<Named>(json)
                .ok()
                .and_then(|named| named.id),
            reason: error.to_string(),
        };
        let envelope: Envelope = serde_json::from_str(json).map_err(unreadable)?;
        let data = envelope.data.as_deref().map_or("null", RawValue::get);
        let subject = envelope.subject.unwrap_or_default();
        Ok(Self {
            what: happening(envelope.kind, &subject, data).map_err(unreadable)?,
            id: envelope.id,
            time: envelope.time,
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
        "mikoshi.chat.interaction.decided" => Happening::Decided(of::<InSession>(data)?.session_id),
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
        Ok(Feed {
            follow: follow(&self.client, reconnect)?,
            client: self.client.clone(),
            reconnect,
            seen: VecDeque::new(),
            resting: None,
        })
    }
}

fn follow(client: &Client, reconnect: Reconnect) -> Result<Follow, Error> {
    let types = KNOWN_TYPES.map(|it| ("type", it));
    let query: Vec<(&str, &str)> = types.into_iter().chain([("start", "end")]).collect();
    Ok(client.follow(&["events"], &query, None, reconnect)?)
}

/// What a [`Feed`] hears.
#[derive(Debug, Clone, PartialEq)]
pub enum Heard {
    /// It is connected. With `missed`, things may have happened that it never tells of, so what was read
    /// before has to be read again. That is so the first time, and after a break with nothing to resume from.
    Connected {
        /// Whether something may be missing.
        missed: bool,
    },
    /// Something happened. One that can't be read still says that something did.
    Event(Entry<Event, String>),
    /// It can't connect, and goes on trying at longer intervals.
    Lost(Error),
}

/// What happens in the service, across every break.
#[derive(Debug)]
pub struct Feed {
    client: Client,
    reconnect: Reconnect,
    follow: Follow,
    seen: VecDeque<String>,
    resting: Option<(Instant, Duration)>,
}

impl Feed {
    /// What it hears next. Cancelling this loses nothing.
    ///
    /// An event that comes again is left out. After [`Heard::Lost`] it waits for the longest delay before it
    /// tries again, from where it was when it can, and from now when the service doesn't know that place any
    /// more or can't get past it.
    pub async fn next(&mut self) -> Heard {
        loop {
            if let Some((since, rest)) = self.resting {
                pause(rest.saturating_sub(since.elapsed())).await;
                self.resting = None;
            }
            match self.follow.step().await {
                Ok(Step::Opened) => {
                    let missed = self.follow.cursor().is_none();
                    return Heard::Connected { missed };
                }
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
                    if is_stuck && let Ok(follow) = follow(&self.client, self.reconnect) {
                        self.follow = follow;
                    }
                    // A cursor the service forgot is ordinary, so a new read starts at once. Anything else
                    // could come again as fast as it is asked for.
                    if matches!(error, ServiceError::UnknownCursor(_)) {
                        continue;
                    }
                    self.resting = Some((Instant::now(), self.reconnect.longest_delay));
                    return Heard::Lost(error.into());
                }
            }
        }
    }

    fn hear(&mut self, sent: &Sent) -> Option<Entry<Event, String>> {
        let event = Event::read(&sent.data);
        let id = match &event {
            Ok(event) => Some(&event.id),
            Err(unreadable) => unreadable.id.as_ref(),
        };
        if let Some(id) = id {
            if self.seen.contains(id) {
                return None;
            }
            if self.seen.len() == REMEMBERED {
                self.seen.pop_front();
            }
            self.seen.push_back(id.clone());
        }
        Some(event)
    }
}
