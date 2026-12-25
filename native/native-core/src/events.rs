//! Server-sent events as data: the [`Parser`] that reads a stream's bytes as they arrive, the [`Event`]s it
//! reads, and how a broken stream is taken up again. Reading the bytes off a connection is the transport's.

use std::collections::VecDeque;
use std::time::Duration;

use crate::error::Error;

/// The media type of an event stream.
pub const EVENT_STREAM: &str = "text/event-stream";

/// The shortest wait a stream's own `retry` can set.
pub const FASTEST_RETRY: Duration = Duration::from_millis(250);
/// The longest wait a stream's own `retry` can set, and the default longest wait.
pub const SLOWEST_RETRY: Duration = Duration::from_secs(30);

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

/// How a broken stream is taken up again.
#[derive(Debug, Clone, Copy)]
pub struct Reconnect {
    /// How many failures in a row end the read, at least 1. An event starts the count again, and so
    /// does a stream that stayed open for `longest_delay`, since a quiet one may have none to send.
    pub attempts: u32,
    /// The wait after the first failure, which doubles with each one after it. The stream can set its
    /// own with `retry`, which is taken as no less than 250 milliseconds and no more than 30 seconds.
    pub delay: Duration,
    /// The longest wait, but for what chance adds to it.
    pub longest_delay: Duration,
}

impl Default for Reconnect {
    /// Five failures, over the 15 seconds that waits of 1, 2, 4, and 8 add up to.
    fn default() -> Self {
        Self {
            attempts: 5,
            delay: Duration::from_secs(1),
            longest_delay: SLOWEST_RETRY,
        }
    }
}

impl Reconnect {
    /// Refuses what would never try, or would try without a pause.
    pub fn check(&self) -> Result<(), Error> {
        if self.attempts == 0 || self.delay.is_zero() || self.longest_delay < self.delay {
            return Err(Error::Request(format!("{self:?} can't be followed")));
        }
        Ok(())
    }

    /// How long to wait before the next attempt, after this many failures in a row.
    pub fn wait(&self, failures: u32) -> Duration {
        let doubled = 2_u32.saturating_pow(failures.saturating_sub(1));
        self.delay.saturating_mul(doubled).min(self.longest_delay)
    }
}

/// What following a stream came to next.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Step {
    /// The stream is open, for the first time or again. It goes on after the last event's cursor. With none it
    /// starts where a new read does, so what happened before this may be missing.
    Opened,
    /// The stream couldn't be opened, for the first time or after it broke, and that is tried again after a wait. It is told
    /// once until it is open. A break alone isn't told, since a stream that ends is ordinary: only the next
    /// [`Opened`](Self::Opened) is.
    Reconnecting,
    /// An event.
    Event(Event),
}

/// The WHATWG HTML standard's event stream, parsed as its bytes arrive. A line is decoded only once it
/// is whole, so a character split between two chunks survives.
#[derive(Debug, Default)]
pub struct Parser {
    limit: usize,
    overflowed: bool,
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
    /// Makes one that holds an event of at most `limit` bytes.
    pub fn new(limit: usize) -> Self {
        Self {
            limit,
            ..Self::default()
        }
    }

    /// The most bytes of one event.
    pub fn limit(&self) -> usize {
        self.limit
    }

    /// Whether an event passed the limit. Nothing after it is read.
    pub fn is_overflowed(&self) -> bool {
        self.overflowed
    }

    /// The wait before reconnecting that the stream set last, if it set one.
    pub fn retry(&self) -> Option<Duration> {
        self.retry
    }

    /// The next whole event read so far.
    pub fn next_event(&mut self) -> Option<Event> {
        self.events.pop_front()
    }

    /// Reads `bytes`, or stops at the one that takes an event past the limit.
    pub fn push(&mut self, bytes: &[u8]) {
        for &byte in bytes {
            let held = self.name.len() + self.data.as_ref().map_or(0, String::len);
            if held + self.line.len() > self.limit {
                self.overflowed = true;
                return;
            }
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
        let mut parser = Parser::new(1 << 10);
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

    #[test]
    fn an_event_may_fill_the_limit_and_no_more() {
        for text in [
            "data: 12345\n\n",
            "data:1\ndata:2\ndata:\n\n",
            "event: 123\ndata\n\n",
            ":1234567890\n",
        ] {
            let overflows = |limit| {
                let mut parser = Parser::new(limit);
                parser.push(text.as_bytes());
                parser.overflowed
            };
            let least = (0..64).find(|&limit| !overflows(limit)).unwrap();
            assert!((7..=12).contains(&least), "{text:?} needs {least}");
            assert!((least..64).all(|limit| !overflows(limit)));
        }
    }
}
