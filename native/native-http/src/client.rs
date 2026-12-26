//! Typed requests to one service, and the answers they get.

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use aws_lc_rs::rand::{SecureRandom, SystemRandom};
use native_core::error::Error;
use native_core::events::EVENT_STREAM;
use native_core::page::{Page, PageRequest};
use native_core::problem::Problem;
use native_core::request::{
    Access, Base, EntityTag, IdempotencyKey, Request, Write, decode, unread,
};
use serde::Serialize;
use serde::de::DeserializeOwned;

use crate::digest::Digest;
use native_core::events::Reconnect;

use crate::events::{EventStream, Follow};
use crate::page::Pages;
use crate::presence::{Presence, Rest};
use crate::runtime::within;
use crate::transport::{Answer, Taken, Transport};

/// Whether a client goes by what the system trusted as it was made, so that an authority added since counts only for the
/// next client: on Linux. Elsewhere the system is asked at every connection.
pub const TRUST_IS_READ_ONCE: bool = crate::transport::TRUST_IS_READ_ONCE;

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
    presence: Presence,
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
                presence: Presence::default(),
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

    /// A rest before a read is sent again that failed with `error`: `wait`, or what the service asks for by
    /// `Retry-After` where that is longer, and a little by chance. It ends sooner once the service was away and answers
    /// a request again, any of this client's or its clones', but not before `least` is over. One that the service asked for,
    /// whatever its status, ends sooner by [`try_again`](Self::try_again) alone. A write isn't sent again by any of this.
    pub fn rest(&self, error: &Error, wait: Duration, least: Duration) -> Rest {
        self.shared.presence.rest(error, wait, least)
    }

    /// Waits until `rest` is over. Cancelling this loses nothing: another call waits for what is left.
    pub async fn is_over(&self, rest: &mut Rest) {
        self.shared.presence.is_over(rest).await;
    }

    /// Ends every rest now, since a person asked to try again.
    pub fn try_again(&self) {
        self.shared.presence.ask();
    }

    /// Reads the resource at `path`.
    pub async fn get<T: DeserializeOwned>(
        &self,
        path: &[&str],
        query: &[(&str, &str)],
    ) -> Result<T, Error> {
        Ok(self.get_tagged(path, query).await?.value)
    }

    /// Reads the resource at `path`, with the version the service gave it.
    pub async fn get_tagged<T: DeserializeOwned>(
        &self,
        path: &[&str],
        query: &[(&str, &str)],
    ) -> Result<Tagged<T>, Error> {
        let request = Request::get(self.target(path, query)?);
        self.call(request).await
    }

    /// Posts `body` as JSON, as an attempt at `write`. `&()` sends no body.
    pub async fn post<T: DeserializeOwned>(
        &self,
        path: &[&str],
        body: &(impl Serialize + ?Sized),
        write: &Write,
    ) -> Result<T, Error> {
        let request = Request::post(self.target(path, &[])?, body, write)?;
        Ok(self.call(request).await?.value)
    }

    /// Puts `body` as JSON, as an attempt at `write`. `&()` sends no body.
    pub async fn put<T: DeserializeOwned>(
        &self,
        path: &[&str],
        body: &(impl Serialize + ?Sized),
        write: &Write,
    ) -> Result<T, Error> {
        let request = Request::put(self.target(path, &[])?, body, write)?;
        Ok(self.call(request).await?.value)
    }

    /// Deletes the resource at `path`, as an attempt at `write`.
    pub async fn delete<T: DeserializeOwned>(
        &self,
        path: &[&str],
        query: &[(&str, &str)],
        write: &Write,
    ) -> Result<T, Error> {
        let request = Request::delete(self.target(path, query)?, write);
        Ok(self.call(request).await?.value)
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
        let request = Request::post_for_events(self.target(path, &[])?, body, write)?;
        let limit = self.shared.options.request_timeout;
        let answer = within(limit, async {
            let answer = self.open(request).await?;
            if answer.media_type == EVENT_STREAM {
                return Ok(Reply::Events(self.events(answer)));
            }
            self.decode(answer).await.map(|it| Reply::Answer(it.value))
        });
        self.noting(answer.await)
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
        let request = Request::events(target.to_owned(), after);
        let answer = within(self.shared.options.request_timeout, self.open(request)).await;
        let answer = self.noting(answer)?;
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

    async fn call<T: DeserializeOwned>(&self, request: Request) -> Result<Tagged<T>, Error> {
        let answer = within(self.shared.options.request_timeout, async {
            self.decode(self.open(request).await?).await
        });
        self.noting(answer.await)
    }

    /// Notes where no answer came, or not all of it.
    fn noting<T>(&self, answer: Result<T, Error>) -> Result<T, Error> {
        answer.inspect_err(|error| self.shared.presence.failed(error))
    }

    /// Every request goes through here, so this is where a read-only client stops the ones that could
    /// write. It names what may pass, so a new verb is refused until someone decides it reads.
    pub(crate) async fn exchange(
        &self,
        request: Request,
        taken: Option<Taken>,
    ) -> Result<Answer, Error> {
        self.shared.access.allows(request.verb())?;
        let answer = self.noting(self.shared.transport.send(request, taken).await)?;
        self.shared.presence.answered(answer.status);
        Ok(answer)
    }

    /// Sends a request, and takes any answer but a success as an error.
    pub(crate) async fn open(&self, request: Request) -> Result<Answer, Error> {
        let mut answer = self.exchange(request, None).await?;
        if answer.is_success() {
            return Ok(answer);
        }
        Err(self.refusal(&mut answer).await)
    }

    pub(crate) async fn refusal(&self, answer: &mut Answer) -> Error {
        let body = answer.start(self.shared.options.refusal_limit).await;
        let retry_after = answer.header("retry-after").and_then(seconds);
        let mut problem =
            Problem::from_answer(answer.status, &answer.reason, &answer.media_type, &body);
        problem.retry_after = retry_after;
        Error::Refused(problem)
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

/// The delay of a `Retry-After` in seconds (RFC 9110, 10.2.3). Its other form, a date, is left aside, as the clocks of two
/// machines may differ by more than the wait: then the read waits as it does without one.
fn seconds(text: &str) -> Option<u16> {
    let digits = text.trim();
    let is_number = !digits.is_empty() && digits.bytes().all(|it| it.is_ascii_digit());
    is_number.then(|| digits.parse().unwrap_or(u16::MAX))
}
