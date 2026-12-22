//! An answer as it arrives, one update at a time.

use native_core::error::Error as ServiceError;
use native_core::events::Event;
use native_http::events::EventStream;
use serde::Deserialize;
use serde::de::DeserializeOwned;

use super::Pending;
use super::turn::{Call, CallId, SubagentStatus};
use crate::entry::{Entry, Unreadable, rows};
use crate::error::Error;
use crate::id::{ContextId, ItemId, MessageId, SubagentId};
use crate::items::Citation;
use crate::word::words;

/// The updates of one answer. Dropping it closes the connection, and that stops the answer: the service keeps
/// the turns it had committed, and puts the messages of the one under way back in the queue.
///
/// An answer can't be resumed. What to do when one is cut off is to read the session again, never to send
/// again.
#[derive(Debug)]
pub struct AnswerStream {
    events: Option<EventStream>,
}

/// One thing an answer tells. `agent` is the sub-agent it is about, and `None` is the main agent.
#[derive(Debug, Clone, PartialEq)]
pub enum Update {
    /// The agent took a person's message.
    Took {
        /// Which.
        agent: Option<SubagentId>,
        /// The message's id, the one it had while it waited.
        message: MessageId,
        /// Its text.
        text: String,
    },
    /// The next message taken was for this sub-agent, which has ended, so the main agent takes it.
    Redirected {
        /// The sub-agent.
        agent: SubagentId,
        /// How it ended.
        status: SubagentStatus,
    },
    /// The agent said more, which goes right after what it said before.
    Text {
        /// Which.
        agent: Option<SubagentId>,
        /// What is new.
        delta: String,
    },
    /// The agent called a tool.
    Called {
        /// Which.
        agent: Option<SubagentId>,
        /// The call.
        call: Call,
    },
    /// A call gave something.
    Returned {
        /// The agent that called.
        agent: Option<SubagentId>,
        /// The call.
        call: CallId,
        /// What it gave, usually JSON.
        output: String,
    },
    /// The service keeps the turn that was under way.
    Committed {
        /// Whose.
        agent: Option<SubagentId>,
        /// What its text cites.
        citations: Vec<Entry<Citation, String>>,
    },
    /// A sub-agent started, or went on after its decisions.
    Started {
        /// Which.
        agent: SubagentId,
        /// The main agent's call that started it.
        call: CallId,
        /// The context it works over.
        target: ContextId,
        /// Its name.
        name: Option<String>,
    },
    /// A sub-agent waits for a person's decision, which can be given once the answer has ended.
    Paused {
        /// Which.
        agent: SubagentId,
        /// Its calls, as the session names them and as [`Asks`](Ending::Asks) lists them.
        calls: Vec<Entry<Pending, String>>,
    },
    /// A sub-agent ended.
    Finished {
        /// Which.
        agent: SubagentId,
        /// How.
        status: SubagentStatus,
        /// The analysis it saved.
        item: Option<ItemId>,
    },
    /// Nothing more comes.
    Ended(Ending),
    /// Something this client can't read. What it told is missing until the session is read again.
    Unreadable(Unreadable<String>),
}

/// How an answer ended.
#[derive(Debug, Clone, PartialEq)]
pub enum Ending {
    /// It is whole.
    Done,
    /// It waits for a person's decision on these calls.
    Asks(Vec<Entry<Pending, String>>),
    /// The service gave up on it.
    Failed {
        /// Why, in a word.
        reason: Reason,
        /// Why, for a person.
        message: String,
    },
    /// It stopped with no ending: the connection broke, or the service closed it. With no error, it was
    /// closed.
    Cut(Option<Error>),
}

words! {
    /// Why an answer failed.
    pub enum Reason {
        /// It made as many calls of the model as it may.
        MaxCalls = "max_calls",
        /// A call of the model failed.
        Model = "model_error",
        /// Another answer took the session over.
        LeaseLost = "lease_lost",
        /// The service is shutting down.
        Shutdown = "shutdown",
        /// The session couldn't be read or written.
        Internal = "internal",
    }
}

impl AnswerStream {
    pub(super) fn new(events: EventStream) -> Self {
        Self {
            events: Some(events),
        }
    }

    /// The next update. [`Update::Ended`] comes exactly once, whatever happens, and `None` after it.
    /// Cancelling this loses nothing.
    pub async fn next(&mut self) -> Option<Update> {
        let update = match self.events.as_mut()?.next().await {
            Ok(Some(event)) => read(event),
            Ok(None) => Update::Ended(Ending::Cut(None)),
            Err(error) => Update::Ended(Ending::Cut(Some(error.into()))),
        };
        if matches!(update, Update::Ended(_)) {
            self.events = None;
        }
        Some(update)
    }
}

#[derive(Deserialize)]
struct Agent {
    #[serde(default)]
    agent: Option<SubagentId>,
}

#[derive(Deserialize)]
struct Took {
    id: MessageId,
    text: String,
}

#[derive(Deserialize)]
struct Ended {
    agent: SubagentId,
    status: SubagentStatus,
    #[serde(default)]
    item_id: Option<ItemId>,
}

#[derive(Deserialize)]
struct Text {
    delta: String,
}

#[derive(Deserialize)]
struct Returned {
    call_id: CallId,
    output: String,
}

#[derive(Deserialize)]
struct Committed {
    #[serde(default, deserialize_with = "rows")]
    citations: Vec<Entry<Citation, String>>,
}

#[derive(Deserialize)]
struct Started {
    agent: SubagentId,
    call_id: CallId,
    target: ContextId,
    #[serde(default)]
    name: Option<String>,
}

#[derive(Deserialize)]
struct Asked {
    #[serde(deserialize_with = "rows")]
    interactions: Vec<Entry<Pending, String>>,
}

#[derive(Deserialize)]
struct Paused {
    agent: SubagentId,
}

#[derive(Deserialize)]
struct Failed {
    reason: Reason,
    #[serde(default)]
    message: String,
}

fn read(event: Event) -> Update {
    match update(&event) {
        Ok(update) => update,
        Err(error) => {
            let reason = error.to_string();
            match event.name.as_str() {
                "interaction_required" | "error" => {
                    let detail = format!("{}: {reason}", event.name);
                    let error = ServiceError::Decode {
                        status: 200,
                        detail,
                    };
                    Update::Ended(Ending::Cut(Some(error.into())))
                }
                _ => Update::Unreadable(Unreadable {
                    id: Some(event.name),
                    reason,
                }),
            }
        }
    }
}

fn update(event: &Event) -> serde_json::Result<Update> {
    fn of<T: DeserializeOwned>(event: &Event) -> serde_json::Result<T> {
        serde_json::from_str(&event.data)
    }
    let agent = || of::<Agent>(event).map(|it| it.agent);
    Ok(match event.name.as_str() {
        "message_started" => {
            let Took { id, text } = of(event)?;
            Update::Took {
                agent: agent()?,
                message: id,
                text,
            }
        }
        "message_redirected" => {
            let Ended { agent, status, .. } = of(event)?;
            Update::Redirected { agent, status }
        }
        "text_delta" => {
            let Text { delta } = of(event)?;
            Update::Text {
                agent: agent()?,
                delta,
            }
        }
        "tool_call" => Update::Called {
            agent: agent()?,
            call: of(event)?,
        },
        "tool_result" => {
            let Returned { call_id, output } = of(event)?;
            Update::Returned {
                agent: agent()?,
                call: call_id,
                output,
            }
        }
        "turn_committed" => {
            let Committed { citations } = of(event)?;
            Update::Committed {
                agent: agent()?,
                citations,
            }
        }
        "subagent_started" => {
            let started: Started = of(event)?;
            Update::Started {
                agent: started.agent,
                call: started.call_id,
                target: started.target,
                name: started.name.filter(|name| !name.is_empty()),
            }
        }
        "subagent_paused" => {
            let Paused { agent } = of(event)?;
            let Asked { interactions } = of(event)?;
            Update::Paused {
                agent,
                calls: interactions,
            }
        }
        "subagent_finished" => {
            let Ended {
                agent,
                status,
                item_id,
            } = of(event)?;
            Update::Finished {
                agent,
                status,
                item: item_id,
            }
        }
        "done" => Update::Ended(Ending::Done),
        "interaction_required" => {
            let Asked { interactions } = of(event)?;
            Update::Ended(Ending::Asks(interactions))
        }
        "error" => {
            let Failed { reason, message } = of(event)?;
            Update::Ended(Ending::Failed { reason, message })
        }
        _ => Update::Unreadable(Unreadable {
            id: Some(event.name.clone()),
            reason: "this client doesn't know it".to_owned(),
        }),
    })
}
