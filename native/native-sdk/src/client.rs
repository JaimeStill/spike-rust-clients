//! Typed requests to one service, and the answers they get.

use std::sync::Arc;
use std::time::Duration;

use serde::de::{DeserializeOwned, Visitor};
use serde::{Deserializer, Serialize};

use crate::digest::Digest;
use crate::error::Error;
use crate::escape::escape;
use crate::events::{EVENT_STREAM, EventStream, Follow, Reconnect};
use crate::page::{Page, PageRequest, Pages};
use crate::problem::Problem;
use crate::runtime::within;
use crate::transport::{Answer, Content, Outgoing, Transport, Verb, address, base};

pub(crate) const JSON: &str = "application/json, application/problem+json";

/// Whether a client may change what the service holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Access {
    /// Only requests that read are sent, which are those made with `GET` and `HEAD`. Any other is refused
    /// with [`Error::ReadOnly`] before it reaches the network, a `POST` that only reads among them.
    ///
    /// `HEAD` asks how far an upload got. HTTP calls it safe, and go-web-sdk's `upload/handler.go` holds to
    /// that: its `head` reads the upload's record and writes nothing, its expiry included.
    ReadOnly,
    /// Every request is sent.
    ReadWrite,
}

/// How long a client waits, how much it reads, and whether it goes without TLS.
#[derive(Debug, Clone, Copy)]
pub struct Options {
    /// The longest a request may take, from connecting to its answer's last byte, or to its headers
    /// when the answer is an event stream.
    pub request_timeout: Duration,
    /// The longest an event stream may go without a byte before it counts as broken. A service that
    /// sends keepalives has to send them more often than this.
    pub idle_timeout: Duration,
    /// The most bytes of a successful answer. A larger one is [`Error::TooLarge`].
    pub answer_limit: usize,
    /// The most bytes of a refusal's body that are read. A longer body is cut there, and the refusal
    /// is reported by its status when what is left isn't a problem document.
    pub refusal_limit: usize,
    /// The most bytes of one event. A stream with a larger one fails with [`Error::TooLarge`].
    pub event_limit: usize,
    /// Whether `http://` may reach another machine, where anyone on the way can read and change what
    /// is sent. Without it, only this machine is reached so.
    pub allow_plain_http: bool,
}

impl Default for Options {
    /// The defaults come from what Mikoshi at `ce3a365` can send:
    ///
    /// - **A request** gets 30 seconds, and **a silent stream** 45: go-web-sdk's `eventstream.go`
    ///   sends a keepalive after 15 quiet seconds, so this is two of them missed.
    /// - **An answer** gets 64 MiB. The largest is a chat session, which `domain/chat/service.go`'s
    ///   `Find` reads whole with no limit of its own, so this is a judgement and not a bound.
    /// - **A refusal** gets 64 KiB, far above a problem document's few lines.
    /// - **An event** gets 8 MiB. The largest is the output of chat's `history` tool: up to 100 events
    ///   (`reads.max_size`), where the body that caused one is at most 64 KiB
    ///   (`domain/contexts/handler.go`), so about 6.4 MiB.
    fn default() -> Self {
        Self {
            request_timeout: Duration::from_secs(30),
            idle_timeout: Duration::from_secs(45),
            answer_limit: 64 << 20,
            refusal_limit: 64 << 10,
            event_limit: 8 << 20,
            allow_plain_http: false,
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
/// request the service may have seen is never sent again, and a redirect isn't followed: it arrives as
/// a refusal. Asking for `()` takes any success as the answer, and leaves its body unread.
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
                base: base(base_url, options.allow_plain_http)?,
                transport: Transport::new()?,
                access,
                options,
            }),
        })
    }

    /// What it may do at the service, as it was made.
    pub fn access(&self) -> Access {
        self.shared.access
    }

    /// What names the service among others, for what a program keeps apart for each. It is the same for every
    /// way of writing its address, and it doesn't show that. Two addresses of one service are two.
    pub fn service(&self) -> String {
        Digest::of(address(&self.shared.base).as_bytes()).hex()
    }

    /// Reads the resource at `path`.
    pub async fn get<T: DeserializeOwned>(
        &self,
        path: &[&str],
        query: &[(&str, &str)],
    ) -> Result<T, Error> {
        let target = self.target(path, query)?;
        self.call(Verb::Get, target, Content::default()).await
    }

    /// Posts `body` as JSON. `&()` sends no body.
    pub async fn post<T: DeserializeOwned>(
        &self,
        path: &[&str],
        body: &(impl Serialize + ?Sized),
    ) -> Result<T, Error> {
        let target = self.target(path, &[])?;
        self.call(Verb::Post, target, encode(body)?).await
    }

    /// Puts `body` as JSON. `&()` sends no body.
    pub async fn put<T: DeserializeOwned>(
        &self,
        path: &[&str],
        body: &(impl Serialize + ?Sized),
    ) -> Result<T, Error> {
        let target = self.target(path, &[])?;
        self.call(Verb::Put, target, encode(body)?).await
    }

    /// Deletes the resource at `path`.
    pub async fn delete<T: DeserializeOwned>(
        &self,
        path: &[&str],
        query: &[(&str, &str)],
    ) -> Result<T, Error> {
        let target = self.target(path, query)?;
        self.call(Verb::Delete, target, Content::default()).await
    }

    /// Reads one page of the list at `path`.
    pub async fn page<T: DeserializeOwned>(
        &self,
        path: &[&str],
        query: &[(&str, &str)],
        page: &PageRequest,
    ) -> Result<Page<T>, Error> {
        let page = page.query();
        let page = page.iter().map(|(name, value)| (*name, value.as_str()));
        let query: Vec<(&str, &str)> = query.iter().copied().chain(page).collect();
        self.get(path, &query).await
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
        let body = encode(body)?;
        let outgoing = Outgoing {
            verb: Verb::Post,
            target: self.target(path, &[])?,
            accept: "text/event-stream, application/json, application/problem+json",
            headers: content_type(&body),
            body,
        };
        within(self.shared.options.request_timeout, async {
            let answer = self.open(outgoing).await?;
            if answer.media_type == EVENT_STREAM {
                return Ok(Reply::Events(self.events(answer)));
            }
            self.decode(answer).await.map(Reply::Answer)
        })
        .await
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
        reconnect.check()?;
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
            headers: after.map(|id| ("last-event-id", id)).into_iter().collect(),
            body: Content::default(),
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
        let Options {
            idle_timeout,
            event_limit,
            ..
        } = self.shared.options;
        EventStream::new(answer, idle_timeout, event_limit)
    }

    async fn call<T: DeserializeOwned>(
        &self,
        verb: Verb,
        target: String,
        body: Content,
    ) -> Result<T, Error> {
        let outgoing = Outgoing {
            verb,
            target,
            accept: JSON,
            headers: content_type(&body),
            body,
        };
        within(self.shared.options.request_timeout, async {
            self.decode(self.open(outgoing).await?).await
        })
        .await
    }

    /// Every request goes through here, so this is where a read-only client stops the ones that could
    /// write. It names what may pass, so a new verb is refused until someone decides it reads.
    pub(crate) async fn exchange(&self, outgoing: Outgoing<'_>) -> Result<Answer, Error> {
        match (self.shared.access, outgoing.verb) {
            (Access::ReadWrite, _) | (Access::ReadOnly, Verb::Get | Verb::Head) => {}
            (Access::ReadOnly, _) => return Err(Error::ReadOnly),
        }
        self.shared.transport.send(outgoing).await
    }

    /// Sends a request, and takes any answer but a success as an error.
    pub(crate) async fn open(&self, outgoing: Outgoing<'_>) -> Result<Answer, Error> {
        let mut answer = self.exchange(outgoing).await?;
        if answer.is_success() {
            return Ok(answer);
        }
        Err(self.refusal(&mut answer).await)
    }

    pub(crate) async fn refusal(&self, answer: &mut Answer) -> Error {
        let body = answer.start(self.shared.options.refusal_limit).await;
        Error::Refused(Problem::from_answer(
            answer.status,
            &answer.reason,
            &answer.media_type,
            &body,
        ))
    }

    pub(crate) fn options(&self) -> &Options {
        &self.shared.options
    }

    pub(crate) async fn decode<T: DeserializeOwned>(&self, mut answer: Answer) -> Result<T, Error> {
        if let Ok(unit) = T::deserialize(Unread) {
            return Ok(unit);
        }
        let body = answer.bytes(self.shared.options.answer_limit).await?;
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

    pub(crate) fn target(&self, path: &[&str], query: &[(&str, &str)]) -> Result<String, Error> {
        let mut target = self.shared.base.clone();
        for segment in path {
            if matches!(*segment, "" | "." | "..") {
                return Err(Error::Request(format!(
                    "{segment:?} can't be part of a path"
                )));
            }
            target.push('/');
            target.push_str(&escape(segment));
        }
        for (index, (name, value)) in query.iter().enumerate() {
            target.push(if index == 0 { '?' } else { '&' });
            target.push_str(&escape(name));
            target.push('=');
            target.push_str(&escape(value));
        }
        Ok(target)
    }
}

fn encode(body: &(impl Serialize + ?Sized)) -> Result<Content, Error> {
    let json = serde_json::to_vec(body).map_err(|error| Error::Request(error.to_string()))?;
    Ok(if json == b"null" {
        Content::default()
    } else {
        Content::new(json)
    })
}

fn content_type(body: &Content) -> Vec<(&'static str, &'static str)> {
    let json = ("content-type", "application/json");
    (!body.is_empty()).then_some(json).into_iter().collect()
}

/// Reads a `()` without looking at what was sent, and nothing else.
struct Unread;

impl<'de> Deserializer<'de> for Unread {
    type Error = serde::de::value::Error;

    fn deserialize_unit<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Self::Error> {
        visitor.visit_unit()
    }

    fn deserialize_any<V: Visitor<'de>>(self, _: V) -> Result<V::Value, Self::Error> {
        Err(serde::de::Error::custom("the answer has to be read"))
    }

    serde::forward_to_deserialize_any! {
        bool i8 i16 i32 i64 i128 u8 u16 u32 u64 u128 f32 f64 char str string bytes byte_buf option
        unit_struct newtype_struct seq tuple tuple_struct map struct enum identifier ignored_any
    }
}
