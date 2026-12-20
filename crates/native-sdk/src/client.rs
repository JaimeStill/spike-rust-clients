//! Typed requests to one service, and the answers they get.

use std::fmt::Write as _;
use std::sync::Arc;
use std::time::Duration;

use serde::Serialize;
use serde::de::DeserializeOwned;

use crate::error::Error;
use crate::events::{EVENT_STREAM, EventStream, Follow, Reconnect};
use crate::page::Pages;
use crate::problem::Problem;
use crate::runtime::within;
use crate::transport::{Answer, Outgoing, Transport, Verb, base};

const JSON: &str = "application/json, application/problem+json";

/// Whether a client may change what the service holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Access {
    /// Only requests that read are sent, which are those made with `GET`. Any other is refused with
    /// [`Error::ReadOnly`] before it reaches the network, a `POST` that only reads among them.
    ReadOnly,
    /// Every request is sent.
    ReadWrite,
}

/// How long a client waits.
#[derive(Debug, Clone, Copy)]
pub struct Options {
    /// The longest a request may take, from connecting to its answer's last byte, or to its headers
    /// when the answer is an event stream.
    pub request_timeout: Duration,
    /// The longest an event stream may go without a byte before it counts as broken. A service that
    /// sends keepalives has to send them more often than this.
    pub idle_timeout: Duration,
}

impl Default for Options {
    /// 30 seconds for a request, and 45 for a silent stream: go-web-sdk's `EventStream` sends a
    /// keepalive after 15 quiet seconds, so this is two of them missed.
    fn default() -> Self {
        Self {
            request_timeout: Duration::from_secs(30),
            idle_timeout: Duration::from_secs(45),
        }
    }
}

/// What a request that may be answered with events was answered with.
#[derive(Debug)]
pub enum Reply<T> {
    /// The events, as they arrive.
    Events(EventStream),
    /// One answer, and no events.
    Answer(T),
}

/// A client of the service at one base URL. A clone shares its connections.
///
/// A path is a list of segments, each sent percent-encoded, so an id can't change the route. A
/// request is never sent twice, and a redirect isn't followed: it arrives as a refusal.
///
/// # Panics
///
/// Its futures panic when they are polled outside a [`Runtime`](crate::runtime::Runtime).
#[derive(Debug, Clone)]
pub struct Client {
    shared: Arc<Shared>,
}

#[derive(Debug)]
struct Shared {
    transport: Transport,
    base: String,
    access: Access,
    options: Options,
}

impl Client {
    /// Makes a client for the service at `base_url`, such as `https://example.com/api`. It reads the
    /// operating system's trust store, and connects to nothing yet.
    pub fn new(base_url: &str, access: Access, options: Options) -> Result<Self, Error> {
        Ok(Self {
            shared: Arc::new(Shared {
                base: base(base_url)?,
                transport: Transport::new()?,
                access,
                options,
            }),
        })
    }

    /// Reads the resource at `path`.
    pub async fn get<T: DeserializeOwned>(
        &self,
        path: &[&str],
        query: &[(&str, &str)],
    ) -> Result<T, Error> {
        let target = self.target(path, query)?;
        self.call(Verb::Get, target, None).await
    }

    /// Posts `body` as JSON. `&()` sends no body, and an empty answer reads as `()`.
    pub async fn post<T: DeserializeOwned>(
        &self,
        path: &[&str],
        body: &(impl Serialize + ?Sized),
    ) -> Result<T, Error> {
        let target = self.target(path, &[])?;
        self.call(Verb::Post, target, encode(body)?).await
    }

    /// Puts `body` as JSON. `&()` sends no body, and an empty answer reads as `()`.
    pub async fn put<T: DeserializeOwned>(
        &self,
        path: &[&str],
        body: &(impl Serialize + ?Sized),
    ) -> Result<T, Error> {
        let target = self.target(path, &[])?;
        self.call(Verb::Put, target, encode(body)?).await
    }

    /// Deletes the resource at `path`. An empty answer reads as `()`.
    pub async fn delete<T: DeserializeOwned>(
        &self,
        path: &[&str],
        query: &[(&str, &str)],
    ) -> Result<T, Error> {
        let target = self.target(path, query)?;
        self.call(Verb::Delete, target, None).await
    }

    /// Reads the list at `path` a page at a time, by cursor. Nothing is sent until the first page is
    /// asked for.
    pub fn pages<T: DeserializeOwned>(&self, path: &[&str], query: &[(&str, &str)]) -> Pages<T> {
        Pages::new(self.clone(), path, query)
    }

    /// Posts `body` as JSON, to be answered with events or with one `T`. The events are this
    /// request's own: a stream that breaks isn't resumed, since that would post again.
    pub async fn post_for_events<T: DeserializeOwned>(
        &self,
        path: &[&str],
        body: &(impl Serialize + ?Sized),
    ) -> Result<Reply<T>, Error> {
        let outgoing = Outgoing {
            verb: Verb::Post,
            target: self.target(path, &[])?,
            accept: "text/event-stream, application/json, application/problem+json",
            last_event_id: None,
            json: encode(body)?,
        };
        let limit = self.shared.options.request_timeout;
        let mut answer = within(limit, self.open(outgoing)).await?;
        if answer.media_type == EVENT_STREAM {
            return Ok(Reply::Events(self.events(answer)));
        }
        within(limit, decode(&mut answer)).await.map(Reply::Answer)
    }

    /// Follows the event stream at `path`, after the event whose cursor is `after` when there is one,
    /// and resumes it when it breaks. Nothing is sent until the first event is asked for.
    pub fn follow(
        &self,
        path: &[&str],
        query: &[(&str, &str)],
        after: Option<&str>,
        reconnect: Reconnect,
    ) -> Result<Follow, Error> {
        let target = self.target(path, query)?;
        Ok(Follow::new(self.clone(), target, after, reconnect))
    }

    pub(crate) async fn open_events(
        &self,
        target: &str,
        after: Option<&str>,
    ) -> Result<EventStream, Error> {
        let outgoing = Outgoing {
            verb: Verb::Get,
            target: target.to_owned(),
            accept: EVENT_STREAM,
            last_event_id: after,
            json: None,
        };
        let answer = within(self.shared.options.request_timeout, self.open(outgoing)).await?;
        if answer.media_type != EVENT_STREAM {
            return Err(Error::Decode {
                status: answer.status,
                detail: format!("{:?} isn't {EVENT_STREAM}", answer.media_type),
            });
        }
        Ok(self.events(answer))
    }

    fn events(&self, answer: Answer) -> EventStream {
        EventStream::new(answer, self.shared.options.idle_timeout)
    }

    async fn call<T: DeserializeOwned>(
        &self,
        verb: Verb,
        target: String,
        json: Option<Vec<u8>>,
    ) -> Result<T, Error> {
        let outgoing = Outgoing {
            verb,
            target,
            accept: JSON,
            last_event_id: None,
            json,
        };
        within(self.shared.options.request_timeout, async {
            decode(&mut self.open(outgoing).await?).await
        })
        .await
    }

    /// Every request goes through here, so this is where a read-only client stops the ones that could
    /// write. It names what may pass, so a new verb is refused until someone decides it reads.
    async fn open(&self, outgoing: Outgoing<'_>) -> Result<Answer, Error> {
        match (self.shared.access, outgoing.verb) {
            (Access::ReadWrite, _) | (Access::ReadOnly, Verb::Get) => {}
            (Access::ReadOnly, _) => return Err(Error::ReadOnly),
        }
        let mut answer = self.shared.transport.send(outgoing).await?;
        if (200..300).contains(&answer.status) {
            return Ok(answer);
        }
        let body = answer.bytes().await?;
        Err(Error::Refused(Problem::from_answer(
            answer.status,
            &answer.reason,
            &answer.media_type,
            &body,
        )))
    }

    fn target(&self, path: &[&str], query: &[(&str, &str)]) -> Result<String, Error> {
        let mut target = self.shared.base.clone();
        for segment in path {
            if matches!(*segment, "" | "." | "..") {
                return Err(Error::Request(format!(
                    "{segment:?} can't be part of a path"
                )));
            }
            target.push('/');
            escape(&mut target, segment);
        }
        for (index, (name, value)) in query.iter().enumerate() {
            target.push(if index == 0 { '?' } else { '&' });
            escape(&mut target, name);
            target.push('=');
            escape(&mut target, value);
        }
        Ok(target)
    }
}

/// Percent-encodes every byte but RFC 3986's unreserved characters.
fn escape(target: &mut String, text: &str) {
    for byte in text.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => {
                target.push(char::from(byte));
            }
            // Writing to a String can't fail.
            _ => _ = write!(target, "%{byte:02X}"),
        }
    }
}

fn encode(body: &(impl Serialize + ?Sized)) -> Result<Option<Vec<u8>>, Error> {
    let json = serde_json::to_vec(body).map_err(|error| Error::Request(error.to_string()))?;
    Ok((json != b"null").then_some(json))
}

async fn decode<T: DeserializeOwned>(answer: &mut Answer) -> Result<T, Error> {
    let body = answer.bytes().await?;
    let undecodable = |detail| Error::Decode {
        status: answer.status,
        detail,
    };
    let json = if body.is_empty() {
        b"null"
    } else if answer.media_type == "application/json" || answer.media_type.ends_with("+json") {
        body.as_slice()
    } else {
        return Err(undecodable(format!(
            "{:?} isn't application/json",
            answer.media_type
        )));
    };
    serde_json::from_slice(json).map_err(|error| undecodable(error.to_string()))
}
