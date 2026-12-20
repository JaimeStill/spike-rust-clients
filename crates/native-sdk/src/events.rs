//! Server-sent events: one stream read as it arrives, and a stream followed across reconnects.
//!
//! [`EventStream`] is the answer to one request. [`Follow`] keeps a resumable stream going, by the
//! contract a relay over go-web-sdk's `EventStream` serves: every event's id is its cursor, and a
//! request that carries the last one as `Last-Event-ID` reads on after it.

use std::collections::VecDeque;
use std::time::{Duration, Instant};

use crate::client::Client;
use crate::error::Error;
use crate::runtime::{until, within};
use crate::transport::Answer;

pub(crate) const EVENT_STREAM: &str = "text/event-stream";

const UNKNOWN_CURSOR: &str = "urn:standards-lab:problem:unknown-cursor";

/// One event of a stream.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Event {
    /// The event's name, `message` when the stream gives none.
    pub name: String,
    /// What the event carries, its lines joined with `\n`.
    pub data: String,
    /// The last id the stream has set, by this event or an earlier one.
    pub id: Option<String>,
}

/// The events one request is answered with. Dropping it closes the connection, which is how a person
/// stops an answer.
#[derive(Debug)]
pub struct EventStream {
    answer: Option<Box<Answer>>,
    idle: Duration,
    parser: Parser,
}

impl EventStream {
    pub(crate) fn new(answer: Answer, idle: Duration) -> Self {
        Self {
            answer: Some(Box::new(answer)),
            idle,
            parser: Parser::default(),
        }
    }

    /// The next event, or `None` once the service has ended the stream. An event the end cuts short
    /// is dropped. Cancelling this loses no event.
    pub async fn next(&mut self) -> Result<Option<Event>, Error> {
        loop {
            if let Some(event) = self.parser.events.pop_front() {
                return Ok(Some(event));
            }
            let Some(answer) = &mut self.answer else {
                return Ok(None);
            };
            match within(self.idle, answer.chunk()).await {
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

/// How a broken stream is taken up again.
#[derive(Debug, Clone, Copy)]
pub struct Reconnect {
    /// How many failures in a row end the read. A stream that opens starts the count again.
    pub attempts: u32,
    /// The wait before each new request, until the stream sets its own with `retry`.
    pub delay: Duration,
}

impl Default for Reconnect {
    /// Five failures, a second apart.
    fn default() -> Self {
        Self {
            attempts: 5,
            delay: Duration::from_secs(1),
        }
    }
}

/// An event stream read across reconnects, with no gap and no event twice.
///
/// It resumes after the last event's id when the network fails, when the stream goes silent, when the
/// service ends it, and when the service answers 429 or 5xx. Until the first event there is no id to
/// resume after, so a stream that starts at its end can miss what happens while it reconnects.
#[derive(Debug)]
pub struct Follow {
    client: Client,
    target: String,
    cursor: Option<String>,
    reconnect: Reconnect,
    stream: Option<EventStream>,
    failures: u32,
    resume_at: Option<Instant>,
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
            resume_at: None,
        }
    }

    /// The cursor of the last event read, or the one the read began after.
    pub fn cursor(&self) -> Option<&str> {
        self.cursor.as_deref()
    }

    /// The next event. The stream has no end, so this waits until there is one or the read fails.
    /// Cancelling it loses no event.
    ///
    /// After an error, another call tries again from the same cursor. That is of no use after
    /// [`Error::UnknownCursor`], which needs a new read.
    pub async fn next(&mut self) -> Result<Event, Error> {
        loop {
            if let Some(moment) = self.resume_at {
                until(moment).await;
                self.resume_at = None;
            }
            let failure = match self.step().await {
                Ok(Some(event)) => return Ok(event),
                Ok(None) => continue,
                Err(failure) => failure,
            };
            self.stream = None;
            self.failures += 1;
            if !failure.is_transient() || self.failures >= self.reconnect.attempts {
                self.failures = 0;
                return Err(failure);
            }
            self.resume_at = Instant::now().checked_add(self.reconnect.delay);
        }
    }

    /// Opens the stream, or reads an event from the open one.
    async fn step(&mut self) -> Result<Option<Event>, Error> {
        let Some(stream) = &mut self.stream else {
            let opened = self
                .client
                .open_events(&self.target, self.cursor.as_deref())
                .await;
            self.stream = Some(opened.map_err(|error| self.refused(error))?);
            self.failures = 0;
            return Ok(None);
        };
        let read = stream.next().await;
        if let Some(delay) = stream.parser.retry {
            self.reconnect.delay = delay;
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
        Ok(Some(event))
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

/// The WHATWG HTML standard's event stream, parsed as its bytes arrive. A line is decoded only once it
/// is whole, so a character split between two chunks survives.
#[derive(Debug, Default)]
struct Parser {
    events: VecDeque<Event>,
    retry: Option<Duration>,
    line: Vec<u8>,
    past_first_line: bool,
    after_cr: bool,
    name: String,
    data: Option<String>,
    id: Option<String>,
}

impl Parser {
    fn push(&mut self, bytes: &[u8]) {
        for &byte in bytes {
            let after_cr = std::mem::take(&mut self.after_cr);
            match byte {
                b'\n' if after_cr => {}
                b'\r' | b'\n' => {
                    self.after_cr = byte == b'\r';
                    self.end_line();
                }
                _ => self.line.push(byte),
            }
        }
    }

    fn end_line(&mut self) {
        let mut line = std::mem::take(&mut self.line);
        if !std::mem::replace(&mut self.past_first_line, true) && line.starts_with(b"\xEF\xBB\xBF")
        {
            line.drain(..3);
        }
        if line.is_empty() {
            self.dispatch();
        } else {
            self.field(&String::from_utf8_lossy(&line));
        }
        line.clear();
        self.line = line;
    }

    fn field(&mut self, line: &str) {
        let (field, value) = line.split_once(':').unwrap_or((line, ""));
        let value = value.strip_prefix(' ').unwrap_or(value);
        match field {
            "event" => value.clone_into(&mut self.name),
            "data" => match &mut self.data {
                Some(data) => {
                    data.push('\n');
                    data.push_str(value);
                }
                None => self.data = Some(value.to_owned()),
            },
            "id" if !value.contains('\0') => {
                self.id = (!value.is_empty()).then(|| value.to_owned());
            }
            "retry" if value.bytes().all(|byte| byte.is_ascii_digit()) => {
                if let Ok(milliseconds) = value.parse::<u32>() {
                    self.retry = Some(Duration::from_millis(milliseconds.into()));
                }
            }
            _ => {}
        }
    }

    fn dispatch(&mut self) {
        let name = std::mem::take(&mut self.name);
        if let Some(data) = self.data.take() {
            self.events.push_back(Event {
                name: if name.is_empty() {
                    "message".to_owned()
                } else {
                    name
                },
                data,
                id: self.id.clone(),
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Duration, Event, Parser};

    fn parse<'a>(chunks: impl IntoIterator<Item = &'a [u8]>) -> Parser {
        let mut parser = Parser::default();
        for chunk in chunks {
            parser.push(chunk);
        }
        parser
    }

    fn data(text: &[u8]) -> Vec<String> {
        let events = parse([text]).events;
        events.into_iter().map(|event| event.data).collect()
    }

    #[test]
    fn every_way_to_split_a_stream_reads_the_same() {
        let text = "\u{FEFF}event: a\r\ndata: é😀\r\rid: 1\ndata:  two\n:x\ndata\r\n\r\nretry: 5\n\ndata: z\n\n"
            .as_bytes();
        let whole = parse([text]);
        let event = |name: &str, data: &str, id: Option<&str>| Event {
            name: name.into(),
            data: data.into(),
            id: id.map(str::to_owned),
        };
        assert_eq!(
            whole.events,
            [
                event("a", "é😀", None),
                event("message", " two\n", Some("1")),
                event("message", "z", Some("1")),
            ]
        );
        assert_eq!(whole.retry, Some(Duration::from_millis(5)));
        for first in 0..=text.len() {
            for second in first..=text.len() {
                let split = parse([&text[..first], &text[first..second], &text[second..]]);
                assert_eq!(split.events, whole.events, "split at {first} and {second}");
            }
        }
    }

    #[test]
    fn a_byte_order_mark_is_dropped_once_and_only_first() {
        assert_eq!(data(b"\xEF\xBB\xBFdata: a\n\n"), ["a"]);
        assert_eq!(data(b"\n\xEF\xBB\xBFdata: a\n\ndata: b\n\n"), ["b"]);
    }

    #[test]
    fn bytes_that_are_not_utf8_are_replaced() {
        assert_eq!(data(b"data: a\xFFb\xE2\x82\n\n"), ["a\u{FFFD}b\u{FFFD}"]);
    }

    #[test]
    fn an_empty_data_field_is_an_event_and_none_is_not() {
        assert_eq!(
            data(b"data\n\nevent: x\nid: 4\n\ndata:\ndata:\n\n"),
            ["", "\n"]
        );
    }

    #[test]
    fn an_id_is_cleared_by_an_empty_one_and_kept_by_one_with_nul() {
        let parser = parse([&b"id: 1\ndata: a\n\nid: 2\0\ndata: b\n\nid\ndata: c\n\n"[..]]);
        let ids: Vec<_> = parser
            .events
            .iter()
            .map(|event| event.id.as_deref())
            .collect();
        assert_eq!(ids, [Some("1"), Some("1"), None]);
    }

    #[test]
    fn a_retry_that_is_not_a_time_is_ignored() {
        for value in ["", "-1", "+5", "1.5", "99999999999999999999"] {
            let text = format!("retry: {value}\n\n");
            assert_eq!(parse([text.as_bytes()]).retry, None, "{value:?}");
        }
    }
}
