//! Chat: a context's sessions, what is said in them, and the answers that stream.
//!
//! [`Sessions`] holds the operations. [`Thread`](thread::Thread) keeps a session as a person reads it: it starts
//! from a [`Transcript`] and takes each [`Update`](answer::Update) of an answer, so a window, a command line, and
//! a test all show the same.

pub mod answer;
mod conversation;
mod given;
mod kept;
mod line;
mod said;
mod session;
pub mod thread;
pub mod turn;

use std::sync::Arc;

use native_core::error::Error as ServiceError;
use native_core::page::{At, Page, PageRequest};
use native_core::request::Write;
use native_http::client::{Client, Reply as Answered};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize, Serializer};

use crate::entry::{Entry, Listed, entries, rows};
use crate::error::{Error, Lack};
use crate::id::{ContextId, InteractionId, ItemId, MessageId, SessionId, SubagentId};
use crate::items::Item;
use crate::rules::{Effect, NewRule, TARGET, Tool};
use crate::time::Timestamp;
use crate::word::words;
use answer::AnswerStream;
use given::Given;
use turn::{CallId, SubagentStatus, Turn};

pub use conversation::{Conversation, Place, Sought};
pub use said::{Said, SaidId};
pub use session::{Lasts, Session, SessionName};

/// A session with everything in it.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Transcript {
    /// The session.
    #[serde(flatten)]
    pub session: Session,
    /// The main agent's turns, the oldest first.
    #[serde(deserialize_with = "rows")]
    pub turns: Vec<Entry<Turn, u32>>,
    /// The messages that wait, the oldest first. One that an answer has just taken is in neither list until
    /// its turn is kept.
    #[serde(deserialize_with = "rows")]
    pub queued: Vec<Entry<Queued, MessageId>>,
    /// The calls that wait for a decision, and then those decided that wait for their turn.
    #[serde(deserialize_with = "rows")]
    pub pending: Vec<Entry<Pending, String>>,
    /// Its sub-agents, in the order they were started.
    #[serde(rename = "children", default, deserialize_with = "rows")]
    pub subagents: Vec<Entry<Subagent, SubagentId>>,
}

impl Transcript {
    /// Whether a call in it waits for a person's decision, its own or a sub-agent's. One that can't be read may.
    pub fn waits(&self) -> bool {
        let mut calls = self.pending.iter();
        calls.any(|it| it.as_ref().map_or(true, |it| it.decided.is_none()))
    }
}

/// A message that waits to be taken.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Queued {
    /// Its id.
    pub id: MessageId,
    /// Its text.
    pub text: String,
    /// Whether it joins the answer under way, or waits for its end.
    #[serde(rename = "interrupt")]
    pub interrupts: bool,
}

impl Listed for Queued {
    type Id = MessageId;
}

/// A call that waits for a person's decision. It is only read: nobody changes a field of one in place, since what was read of
/// its arguments goes with it, and [a copy](Pending::is_copy_of) is known by that alone.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(from = "Written")]
pub struct Pending {
    /// What names it.
    pub id: InteractionId,
    /// The call.
    pub call: turn::Call,
    /// What was decided, when it only waits for its turn.
    pub decided: Option<Verdict>,
    given: Arc<Given>,
}

#[derive(Deserialize)]
struct Written {
    id: InteractionId,
    #[serde(flatten)]
    call: turn::Call,
    #[serde(default, rename = "decision")]
    decided: Option<Verdict>,
}

impl From<Written> for Pending {
    fn from(it: Written) -> Self {
        let given = Arc::new(Given::read(&it.call.arguments));
        Self {
            id: it.id,
            call: it.call,
            decided: it.decided,
            given,
        }
    }
}

impl Listed for Pending {
    type Id = String;
    const ID: &'static str = "call_id";
}

/// Why the service adds no rule for a call.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NoRule {
    /// It has no value for this, which a rule on its tool goes by.
    NoValue(String),
    /// This key stands twice in its arguments, so the service reads no value of them.
    Twice(String),
}

impl Pending {
    /// Whether it is this very one as it was read, or a copy of it, which costs the same however long it is. One that was
    /// read again is none, though it be equal. It rests on nobody changing a field of either.
    pub fn is_copy_of(&self, other: &Self) -> bool {
        self.id == other.id && Arc::ptr_eq(&self.given, &other.given)
    }

    /// The context that it names as its target, by which a call that waits names it whatever the model wrote.
    pub fn target(&self) -> Option<ContextId> {
        self.given.value(TARGET)?.parse().ok()
    }

    /// Whether it names a target, though that may be no [context's id](Self::target).
    pub fn names_target(&self) -> bool {
        self.given.value(TARGET).is_some()
    }

    /// A key that stands twice in one object of its arguments.
    pub fn twice(&self) -> Option<&str> {
        self.given.twice.as_deref()
    }

    /// The rule that [always allowing](Decision::Approve) it adds, where the service has `tool` as what it is a call of:
    /// for the calls with the same value of the tool's key, or for every one where the tool has none.
    ///
    /// The rule goes on the context that the agent works over whose call it is. The order is that of `always` in Mikoshi's
    /// `domain/chat/interactions.go`, and the value that of `argument` in its `sdk/agent/policy.go`.
    pub fn always(&self, tool: &Tool) -> Result<NewRule, NoRule> {
        let only = match &tool.key {
            None => None,
            Some(key) => {
                if let Some(twice) = self.twice() {
                    return Err(NoRule::Twice(twice.to_owned()));
                }
                let value = self.given.value(key);
                let value = value.ok_or_else(|| NoRule::NoValue(key.clone()))?;
                Some((key.clone(), vec![value.to_owned()]))
            }
        };
        Ok(NewRule {
            tool: self.call.name.clone(),
            only,
            effect: Effect::Allow,
        })
    }
}

words! {
    /// What a person decided on a call.
    pub enum Verdict {
        /// It may run.
        Approved = "approve",
        /// It may not.
        Denied = "deny",
    }
}

/// An agent the main agent started to work over a context.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Subagent {
    /// Its id.
    pub id: SubagentId,
    /// The main agent's call that started it.
    #[serde(rename = "call_id")]
    pub call: CallId,
    /// The context it works over.
    pub target: ContextId,
    /// Its name.
    pub name: Option<String>,
    /// How it stands.
    pub status: SubagentStatus,
    /// The analysis it saved last.
    #[serde(rename = "item_id")]
    pub item: Option<ItemId>,
    /// When it ended, as a read says it. Unknown while it is only heard of.
    #[serde(rename = "ended_at")]
    pub ended: Option<Timestamp>,
}

impl Listed for Subagent {
    type Id = SubagentId;
}

/// What a sub-agent did.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct SubagentTranscript {
    /// The sub-agent.
    #[serde(flatten)]
    pub subagent: Subagent,
    /// Its turns, the oldest first.
    #[serde(deserialize_with = "rows")]
    pub turns: Vec<Entry<Turn, u32>>,
}

/// A message to send. It is never blank.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize)]
pub struct NewMessage {
    text: String,
    interrupt: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    to: Option<SubagentId>,
}

impl NewMessage {
    /// `text` as a message to the main agent, which waits for the answer under way, if there is one.
    pub fn new(text: impl Into<String>) -> Result<Self, Error> {
        let text = text.into();
        if Self::is_blank(&text) {
            return Err(Error::Invalid("a message needs some text".to_owned()));
        }
        Ok(Self {
            text,
            interrupt: false,
            to: None,
        })
    }

    /// Whether `text` holds nothing that could be a message.
    pub fn is_blank(text: &str) -> bool {
        text.trim().is_empty()
    }

    /// The same message, to `agent`, or to the main agent.
    pub fn to(self, agent: Option<SubagentId>) -> Self {
        Self { to: agent, ..self }
    }

    /// The same message, which joins the answer under way. It denies every call that waits for a decision.
    pub fn interrupting(self) -> Self {
        Self {
            interrupt: true,
            ..self
        }
    }

    /// Its text.
    pub fn text(&self) -> &str {
        &self.text
    }

    /// The sub-agent it is for.
    pub fn agent(&self) -> Option<SubagentId> {
        self.to
    }

    /// Whether it joins the answer under way.
    pub fn interrupts(&self) -> bool {
        self.interrupt
    }
}

/// What a person decides on one call.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Decision {
    /// It may run.
    Approve {
        /// Whether a rule allows the [same](Pending::always) from now on.
        always: bool,
    },
    /// It may not.
    Deny {
        /// What the agent is told about it. It may be empty.
        note: String,
    },
}

/// A decision and its call.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Decided {
    /// The very ask that was answered. It isn't sent, since the service takes a call's name alone; it keeps a decision from
    /// being taken for one on another ask of the same name.
    pub ask: InteractionId,
    /// The call.
    pub call: CallId,
    /// The decision.
    pub decision: Decision,
}

impl Serialize for Decided {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        #[derive(Serialize)]
        struct Sent<'a> {
            call_id: &'a CallId,
            decision: &'static str,
            #[serde(skip_serializing_if = "Option::is_none")]
            note: Option<&'a str>,
            #[serde(skip_serializing_if = "Option::is_none")]
            always: Option<bool>,
        }
        let (decision, note, always) = match &self.decision {
            Decision::Approve { always } => ("approve", None, always.then_some(true)),
            Decision::Deny { note } => {
                let note = (!note.trim().is_empty()).then_some(note.as_str());
                ("deny", note, None)
            }
        };
        Sent {
            call_id: &self.call,
            decision,
            note,
            always,
        }
        .serialize(serializer)
    }
}

/// What a message came to.
#[derive(Debug)]
pub enum Reply {
    /// Its answer, which streams. The message may not be the first it takes.
    Answer(AnswerStream),
    /// It waits: another answer is under way, calls wait for a decision, or its sub-agent works.
    Queued(Queued),
}

/// The operations on sessions.
#[derive(Debug, Clone)]
pub struct Sessions {
    client: Client,
}

impl Sessions {
    /// Makes the service over `client`.
    pub fn new(client: Client) -> Self {
        Self { client }
    }
}

/// Queries, which change nothing.
impl Sessions {
    /// Reads one page of a context's sessions, the newest first.
    pub async fn page(
        &self,
        context: ContextId,
        page: &PageRequest,
    ) -> Result<Page<Entry<Session, SessionId>>, Error> {
        let path = ["contexts", &context.to_string(), "sessions"];
        Ok(entries(self.client.page(&path, &[], page).await?))
    }

    /// Reads one page of every context's sessions, the latest active first, or of those that are sought. A service that can list
    /// them and not look for some says so by [`Lack::FindConversations`].
    ///
    /// One that becomes active while the pages after are read goes ahead of them: no page repeats it, and one that wasn't read
    /// yet is missing until the list is read from its start.
    pub async fn all(
        &self,
        sought: &Sought,
        page: &PageRequest,
    ) -> Result<Page<Entry<Conversation, SessionId>>, Error> {
        let read = self.sought(&["sessions"], sought, page).await;
        // On a later page the cursor may be what is refused.
        let may_lack = !sought.is_all() && page.at == At::First;
        let read = read.map_err(|error| {
            let error = Error::from(error).or_lacks(Lack::Conversations);
            if may_lack {
                error.or_unknown(Lack::FindConversations)
            } else {
                error
            }
        });
        Ok(entries(read?))
    }

    /// Reads one page of what is sought at `path`.
    async fn sought<T: DeserializeOwned>(
        &self,
        path: &[&str],
        sought: &Sought,
        page: &PageRequest,
    ) -> Result<Page<T>, ServiceError> {
        let context = sought.context().map(|it| it.to_string());
        let context = context.as_deref().map(|it| ("context", it));
        let words = Some(sought.words()).filter(|it| !it.is_empty());
        let words = words.map(|it| ("q", it));
        let query: Vec<_> = context.into_iter().chain(words).collect();
        self.client.page(path, &query, page).await
    }

    /// Reads one page of the turns of every context's sessions in which the words that are sought were said, or of those of the
    /// context that is sought and of all beneath it: the latest first, and a session once for each of its turns. How many there
    /// are the service doesn't say. It searches what a person wrote and what the agent answered, and not what a tool or a
    /// sub-agent gave.
    ///
    /// Words among which [none is long enough](Sought::finds_said) aren't sent. A service that can't search what was said says so
    /// by [`Lack::FindSaid`], and one that can may [give up](Error::took_too_long).
    pub async fn said(
        &self,
        sought: &Sought,
        page: &PageRequest,
    ) -> Result<Page<Entry<Said, SaidId>>, Error> {
        if !sought.finds_said() {
            let why = "what was said is looked for by a word of two characters or more";
            return Err(Error::Invalid(why.to_owned()));
        }
        let read = self.sought(&["sessions", "said"], sought, page).await;
        let read = read.map_err(|error| Error::from(error).or_lacks(Lack::FindSaid));
        Ok(entries(read?))
    }

    /// Reads a session with everything in it.
    pub async fn find(&self, context: ContextId, session: SessionId) -> Result<Transcript, Error> {
        let [context, session] = [context.to_string(), session.to_string()];
        let path = ["contexts", &context, "sessions", &session];
        Ok(self.client.get(&path, &[]).await?)
    }

    /// Reads what a sub-agent of a session did.
    pub async fn subagent(
        &self,
        context: ContextId,
        session: SessionId,
        agent: SubagentId,
    ) -> Result<SubagentTranscript, Error> {
        let [context, session] = [context.to_string(), session.to_string()];
        let agent = agent.to_string();
        let path = [
            "contexts", &context, "sessions", &session, "children", &agent,
        ];
        Ok(self.client.get(&path, &[]).await?)
    }
}

/// Commands, which change what the service holds.
impl Sessions {
    /// Makes a session in a context. Sending it twice makes two.
    pub async fn create(&self, context: ContextId, write: &Write) -> Result<Session, Error> {
        let path = ["contexts", &context.to_string(), "sessions"];
        Ok(self.client.post(&path, &(), write).await?)
    }

    /// Sends a message.
    ///
    /// It isn't safe to send twice. When no answer came, it may have been taken all the same: reading the
    /// session again tells, by its turns and its [queue](Transcript::queued).
    pub async fn send(
        &self,
        context: ContextId,
        session: SessionId,
        message: &NewMessage,
        write: &Write,
    ) -> Result<Reply, Error> {
        let [context, session] = [context.to_string(), session.to_string()];
        let path = ["contexts", &context, "sessions", &session, "messages"];
        Ok(
            match self.client.post_for_events(&path, message, write).await? {
                Answered::Events(events) => Reply::Answer(AnswerStream::new(events)),
                Answered::Answer(queued) => Reply::Queued(queued),
            },
        )
    }

    /// Decides every call of a session that waits for it, all at once, and gives the answer that goes on from
    /// there.
    ///
    /// It isn't safe to send twice. The service refuses it with a 409 when nothing waits any more, such as
    /// after someone else has decided.
    pub async fn decide(
        &self,
        context: ContextId,
        session: SessionId,
        decisions: &[Decided],
        write: &Write,
    ) -> Result<AnswerStream, Error> {
        #[derive(Serialize)]
        struct Decisions<'a> {
            decisions: &'a [Decided],
        }
        let [context, session] = [context.to_string(), session.to_string()];
        let path = ["contexts", &context, "sessions", &session, "decisions"];
        let body = Decisions { decisions };
        match self.client.post_for_events(&path, &body, write).await? {
            Answered::Events(events) => Ok(AnswerStream::new(events)),
            Answered::Answer(()) => Err(native_core::error::Error::Decode {
                status: 200,
                detail: "the decisions were answered with no events".to_owned(),
            }
            .into()),
        }
    }

    /// Gives a session another name, and returns it as it is then. It is safe to send twice, but for a name that somebody
    /// else gave it in between.
    pub async fn rename(
        &self,
        context: ContextId,
        session: SessionId,
        name: &SessionName,
        write: &Write,
    ) -> Result<Session, Error> {
        #[derive(Serialize)]
        struct Named<'a> {
            name: &'a SessionName,
        }
        let [context, session] = [context.to_string(), session.to_string()];
        let path = ["contexts", &context, "sessions", &session];
        let renamed = self.client.put(&path, &Named { name }, write).await;
        renamed.map_err(|error| Error::from(error).or_lacks(Lack::RenameSession))
    }

    /// Deletes a session with everything in it, saved or not. The analyses that were saved from it stay. While an answer
    /// is under way in it the service refuses that with a 409.
    ///
    /// One that is gone is refused, which after a delete whose answer was lost says that it was done:
    /// [`Operation::was_done`](crate::operation::Operation::was_done) reads from that.
    pub async fn delete(
        &self,
        context: ContextId,
        session: SessionId,
        write: &Write,
    ) -> Result<(), Error> {
        let [context, session] = [context.to_string(), session.to_string()];
        let path = ["contexts", &context, "sessions", &session];
        let deleted = self.client.delete(&path, &[], write).await;
        deleted.map_err(|error| Error::from(error).or_lacks(Lack::DeleteSession))
    }

    /// Marks a session as saved, or takes the mark away, by which an older service [lets it go](Lasts::Unsaid) after a while.
    /// It is safe to send twice.
    pub async fn set_saved(
        &self,
        context: ContextId,
        session: SessionId,
        is_saved: bool,
        write: &Write,
    ) -> Result<(), Error> {
        let [context, session] = [context.to_string(), session.to_string()];
        let path = ["contexts", &context, "sessions", &session, "saved"];
        if is_saved {
            return Ok(self.client.put(&path, &(), write).await?);
        }
        Ok(self.client.delete(&path, &[], write).await?)
    }

    /// Saves what the main agent said in one turn as an analysis, under `name` or one the service gives.
    /// Sending it twice saves two.
    pub async fn save_answer(
        &self,
        context: ContextId,
        session: SessionId,
        seq: u32,
        name: Option<&str>,
        write: &Write,
    ) -> Result<Item, Error> {
        #[derive(Serialize)]
        struct Saved<'a> {
            seq: u32,
            #[serde(skip_serializing_if = "Option::is_none")]
            name: Option<&'a str>,
        }
        let [context, session] = [context.to_string(), session.to_string()];
        let path = ["contexts", &context, "sessions", &session, "analyses"];
        Ok(self.client.post(&path, &Saved { seq, name }, write).await?)
    }
}
