//! Typed requests to one service, and the answers they get.

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use aws_lc_rs::rand::{SecureRandom, SystemRandom};
use native_core::error::Error;
use native_core::events::EVENT_STREAM;
use native_core::page::{Page, PageRequest};
use native_core::problem::Problem;
use native_core::request::Access;
use native_core::request::{
    Base, EntityTag, IdempotencyKey, JSON, Verb, Write, decode, encode, unread,
};
use serde::Serialize;
use serde::de::DeserializeOwned;

use crate::digest::Digest;
use native_core::events::Reconnect;

use crate::events::{EventStream, Follow};
use crate::page::Pages;
use crate::runtime::within;
use crate::transport::{Answer, Content, Outgoing, Transport};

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

/// A resource as it was read, with its version when the service gave one.
#[derive(Debug, Clone, PartialEq)]
pub struct Tagged<T> {
    /// The resource.
    pub value: T,
    /// Its version, from a strong `ETag`, to send back as a write's [`Write::expected`].
    pub tag: Option<EntityTag>,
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
/// Every write but an upload carries a [`Write`]: the key of the write it is an attempt at, which
/// [`write`](Self::write) makes, and the version it expects, when there is one. A caller that sends a write
/// again sends the same `Write`, so that a service that keeps the keys it saw applies it once.
/// An upload needs none: each part it sends names the offset it goes at, which the service checks.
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
    base: Base,
    access: Access,
    options: Options,
    /// Names this client's run in every key it makes, at random, so that no two runs share a key.
    origin: u128,
    /// How many writes it has made keys for.
    writes: AtomicU64,
}

impl Client {
    /// Makes a client for the service at `base_url`, such as `https://example.com/api`. It reads the
    /// operating system's trust store, and connects to nothing yet.
    pub fn new(base_url: &str, access: Access, options: Options) -> Result<Self, Error> {
        let mut origin = [0; 16];
        SystemRandom::new()
            .fill(&mut origin)
            .map_err(|_| Error::Setup("the system gave no random bytes".to_owned()))?;
        Ok(Self {
            shared: Arc::new(Shared {
                base: Base::new(base_url, options.allow_plain_http)?,
                transport: Transport::new()?,
                access,
                options,
                origin: u128::from_ne_bytes(origin),
                writes: AtomicU64::new(0),
            }),
        })
    }

    /// A new write, with a key that no other write of this client or of any other has. A caller makes one for
    /// each write it means, when it decides on it, and sends that one with every attempt.
    pub fn write(&self) -> Write {
        let number = self.shared.writes.fetch_add(1, Ordering::Relaxed);
        Write::new(IdempotencyKey::new(self.shared.origin, number))
    }

    /// What it may do at the service, as it was made.
    pub fn access(&self) -> Access {
        self.shared.access
    }

    /// What names the service among others, for what a program keeps apart for each. It is the same for every
    /// way of writing its address, and it doesn't show that. Two addresses of one service are two.
    pub fn service(&self) -> String {
        Digest::of(self.shared.base.address().as_bytes()).hex()
    }

    /// Reads the resource at `path`.
    pub async fn get<T: DeserializeOwned>(
        &self,
        path: &[&str],
        query: &[(&str, &str)],
    ) -> Result<T, Error> {
        let target = self.target(path, query)?;
        let tagged = self.call(Verb::Get, target, Content::default(), None);
        Ok(tagged.await?.value)
    }

    /// Reads the resource at `path`, with the version the service gave it.
    pub async fn get_tagged<T: DeserializeOwned>(
        &self,
        path: &[&str],
        query: &[(&str, &str)],
    ) -> Result<Tagged<T>, Error> {
        let target = self.target(path, query)?;
        self.call(Verb::Get, target, Content::default(), None).await
    }

    /// Posts `body` as JSON, as an attempt at `write`. `&()` sends no body.
    pub async fn post<T: DeserializeOwned>(
        &self,
        path: &[&str],
        body: &(impl Serialize + ?Sized),
        write: &Write,
    ) -> Result<T, Error> {
        let target = self.target(path, &[])?;
        let body = Content::new(encode(body)?);
        Ok(self
            .call(Verb::Post, target, body, Some(write))
            .await?
            .value)
    }

    /// Puts `body` as JSON, as an attempt at `write`. `&()` sends no body.
    pub async fn put<T: DeserializeOwned>(
        &self,
        path: &[&str],
        body: &(impl Serialize + ?Sized),
        write: &Write,
    ) -> Result<T, Error> {
        let target = self.target(path, &[])?;
        let body = Content::new(encode(body)?);
        Ok(self.call(Verb::Put, target, body, Some(write)).await?.value)
    }

    /// Deletes the resource at `path`, as an attempt at `write`.
    pub async fn delete<T: DeserializeOwned>(
        &self,
        path: &[&str],
        query: &[(&str, &str)],
        write: &Write,
    ) -> Result<T, Error> {
        let target = self.target(path, query)?;
        let body = Content::default();
        Ok(self
            .call(Verb::Delete, target, body, Some(write))
            .await?
            .value)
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

    /// Posts `body` as JSON, as an attempt at `write`, to be answered with events or with one `T`. The events
    /// are this request's own: a stream that breaks isn't resumed, since that would post again.
    pub async fn post_for_events<T: DeserializeOwned>(
        &self,
        path: &[&str],
        body: &(impl Serialize + ?Sized),
        write: &Write,
    ) -> Result<Reply<T>, Error> {
        let body = Content::new(encode(body)?);
        let mut headers = content_type(&body);
        headers.extend(write.headers());
        let outgoing = Outgoing {
            verb: Verb::Post,
            target: self.target(path, &[])?,
            accept: "text/event-stream, application/json, application/problem+json",
            headers,
            body,
        };
        within(self.shared.options.request_timeout, async {
            let answer = self.open(outgoing).await?;
            if answer.media_type == EVENT_STREAM {
                return Ok(Reply::Events(self.events(answer)));
            }
            self.decode(answer).await.map(|it| Reply::Answer(it.value))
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
        write: Option<&Write>,
    ) -> Result<Tagged<T>, Error> {
        let mut headers = content_type(&body);
        headers.extend(write.map(Write::headers).unwrap_or_default());
        let outgoing = Outgoing {
            verb,
            target,
            accept: JSON,
            headers,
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
        self.shared.access.allows(outgoing.verb)?;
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

    /// A success's body as a `T`, with the version the service gave it.
    pub(crate) async fn decode<T: DeserializeOwned>(
        &self,
        mut answer: Answer,
    ) -> Result<Tagged<T>, Error> {
        let tag = answer.header("etag").and_then(EntityTag::parse);
        if let Some(value) = unread() {
            return Ok(Tagged { value, tag });
        }
        let body = answer.bytes(self.shared.options.answer_limit).await?;
        let value = decode(answer.status, &answer.media_type, &body)?;
        Ok(Tagged { value, tag })
    }

    pub(crate) fn target(&self, path: &[&str], query: &[(&str, &str)]) -> Result<String, Error> {
        self.shared.base.target(path, query)
    }
}

fn content_type<'a>(body: &Content) -> Vec<(&'static str, &'a str)> {
    let json = ("content-type", "application/json");
    (!body.is_empty()).then_some(json).into_iter().collect()
}
