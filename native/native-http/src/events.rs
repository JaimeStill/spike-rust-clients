//! Server-sent events over a connection: one stream read as it arrives, and a stream followed across reconnects.
//! What the bytes mean is [`native_core::events`]'s.
//!
//! [`EventStream`] is the answer to one request. [`Follow`] keeps a resumable stream going, by the
//! contract a relay over go-web-sdk's `EventStream` serves: every event's id is its cursor, and a
//! request that carries the last one as `Last-Event-ID` reads on after it.

use std::time::{Duration, Instant};

use native_core::error::Error;
use native_core::events::{Event, Reconnect, Step};
use native_core::events::{FASTEST_RETRY, Parser, SLOWEST_RETRY};

use crate::client::Client;
use crate::presence::{Rest, asked_wait};
use crate::runtime::within;
use crate::transport::Answer;

const UNKNOWN_CURSOR: &str = "urn:standards-lab:problem:unknown-cursor";

/// The events one request is answered with. Dropping it closes the connection, which is how a person
/// stops an answer.
#[derive(Debug)]
pub struct EventStream {
    answer: Option<Box<Answer>>,
    idle: Duration,
    heard: Option<Instant>,
    parser: Parser,
}

impl EventStream {
    pub(crate) fn new(answer: Answer, idle: Duration, event_limit: usize) -> Self {
        Self {
            answer: Some(Box::new(answer)),
            idle,
            heard: None,
            parser: Parser::new(event_limit),
        }
    }

    /// The next event, or `None` once the service has ended the stream. An event the end cuts short
    /// is dropped. Cancelling this loses no event.
    pub async fn next(&mut self) -> Result<Option<Event>, Error> {
        loop {
            if let Some(event) = self.parser.next_event() {
                return Ok(Some(event));
            }
            if self.parser.is_overflowed() {
                let limit = self.parser.limit();
                self.answer = None;
                self.parser = Parser::new(limit);
                return Err(Error::TooLarge { limit });
            }
            let Some(answer) = &mut self.answer else {
                return Ok(None);
            };
            // Silence counts from the last bytes, whoever was reading. The first read starts it, since
            // the transport holds bytes ready only once they have been asked for. A late reader still gets
            // waiting bytes before the silence counts, because hyper keeps one chunk ready.
            let silence = self.heard.get_or_insert_with(Instant::now).elapsed();
            let read = within(self.idle.saturating_sub(silence), answer.chunk()).await;
            self.heard = Some(Instant::now());
            match read {
                Ok(Some(bytes)) => self.parser.push(&bytes),
                Ok(None) => self.answer = None,
                Err(error) => {
                    self.answer = None;
                    return Err(error);
                }
            }
        }
    }
}

/// An event stream read across reconnects, with no gap and no event twice.
///
/// It resumes after the last event's id when the network fails, when the stream goes silent, when the
/// service ends it, and when the service answers 429 or 5xx, after a [rest](Client::rest) that grows with each failure.
/// An error that ends its tries is followed by such a rest too, but for one that only a new read mends.
/// A service that asks by `Retry-After` for more than the longest of these ends the read at once. Until the first event there is no id to
/// resume after, so a stream that starts at its end can miss what happens while it reconnects.
/// [`step`](Self::step) says each time it opens, so that a reader can tell.
#[derive(Debug)]
pub struct Follow {
    client: Client,
    target: String,
    cursor: Option<String>,
    reconnect: Reconnect,
    stream: Option<(Instant, EventStream)>,
    failures: u32,
    /// Whether it was told since the stream was open last that it can't be opened. One that was given up on is still not
    /// open, so trying it again is nothing new to tell.
    is_told: bool,
    waiting: Option<Rest>,
}

impl Follow {
    pub(crate) fn new(
        client: Client,
        target: String,
        after: Option<&str>,
        reconnect: Reconnect,
    ) -> Self {
        Self {
            client,
            target,
            cursor: after.map(str::to_owned),
            reconnect,
            stream: None,
            failures: 0,
            is_told: false,
            waiting: None,
        }
    }

    /// The cursor of the last event read, or the one the read began after.
    pub fn cursor(&self) -> Option<&str> {
        self.cursor.as_deref()
    }

    /// The next event. The stream has no end, so this waits until there is one or the read fails.
    /// Cancelling it loses no event.
    ///
    /// After an error, another call tries again from the same cursor, once a rest is over that is as long as the waits had
    /// grown to. That is of no use after [`Error::UnknownCursor`], or after [`Error::TooLarge`], since the same event comes
    /// again. Both need [`restart`](Self::restart).
    pub async fn next(&mut self) -> Result<Event, Error> {
        loop {
            if let Step::Event(event) = self.step().await? {
                return Ok(event);
            }
        }
    }

    /// Forgets the cursor, so that the next stream begins where a new read does. The stream's own `retry` and a rest that
    /// goes on stay.
    pub fn restart(&mut self) {
        self.cursor = None;
        self.stream = None;
    }

    /// The next event, or that the stream opened, with [`next`](Self::next)'s promises.
    pub async fn step(&mut self) -> Result<Step, Error> {
        loop {
            if let Some(rest) = &mut self.waiting {
                self.client.is_over(rest).await;
                self.waiting = None;
            }
            let failure = match self.advance().await {
                Ok(step) => return Ok(step),
                Err(failure) => failure,
            };
            let opened = self.stream.take().map(|(opened, _)| opened);
            if opened.is_some_and(|opened| opened.elapsed() >= self.reconnect.longest_delay) {
                self.failures = 0;
            }
            self.failures += 1;
            let asked = asked_wait(&failure).unwrap_or_default();
            let Reconnect {
                attempts,
                delay,
                longest_delay,
            } = self.reconnect;
            let is_long = asked > longest_delay;
            // A certificate that is refused is no connection that broke: the next tries, soon after, would find the same.
            let is_refused = matches!(failure, Error::Untrusted { .. });
            let is_over =
                !failure.is_transient() || self.failures >= attempts || is_long || is_refused;
            if is_over {
                self.failures = attempts;
            }
            // A new read is asked for at once where the service forgot the cursor.
            if !matches!(failure, Error::UnknownCursor(_)) {
                // What refuses a certificate may last, as an authority nobody trusts, or be gone in a minute, as a
                // hotel's page that answers for every address.
                let wait = if is_refused {
                    longest_delay
                } else {
                    self.reconnect.wait(self.failures)
                };
                self.waiting = Some(self.client.rest(&failure, wait, delay));
            }
            if is_over {
                self.failures = 0;
                return Err(failure);
            }
            // A stream that ends is ordinary, as by a proxy's limit. One that can't be opened again isn't.
            if opened.is_none() && !std::mem::replace(&mut self.is_told, true) {
                return Ok(Step::Reconnecting);
            }
        }
    }

    /// Opens the stream, or reads an event from the open one.
    async fn advance(&mut self) -> Result<Step, Error> {
        let Some((_, stream)) = &mut self.stream else {
            let opened = self
                .client
                .open_events(&self.target, self.cursor.as_deref())
                .await;
            let stream = opened.map_err(|error| self.refused(error))?;
            self.stream = Some((Instant::now(), stream));
            self.is_told = false;
            return Ok(Step::Opened);
        };
        let read = stream.next().await;
        if let Some(delay) = stream.parser.retry() {
            self.reconnect.delay = delay.clamp(FASTEST_RETRY, SLOWEST_RETRY);
        }
        let Some(event) = read? else {
            return Err(Error::Network("the service ended the event stream".into()));
        };
        if event.id.is_none() || event.id == self.cursor {
            return Err(Error::Decode {
                status: 200,
                detail: "an event came without a cursor of its own".into(),
            });
        }
        self.cursor.clone_from(&event.id);
        self.failures = 0;
        Ok(Step::Event(event))
    }

    fn refused(&self, error: Error) -> Error {
        match (error, &self.cursor) {
            (Error::Refused(problem), Some(cursor)) if problem.kind == UNKNOWN_CURSOR => {
                Error::UnknownCursor(cursor.clone())
            }
            (error, _) => error,
        }
    }
}
