//! A request as plain data: where it goes, what it may do, what makes a write safe to send again, and what its
//! answer is read as. Sending it is a transport's.
//!
//! A [`Request`] is made by one operation for each thing that is asked, and by nothing else, so every header is
//! written here. Those that write take their [`Write`]; an upload's say why they need none.

use std::fmt;
use std::net::IpAddr;

use serde::de::{DeserializeOwned, Visitor};
use serde::{Deserializer, Serialize};

use crate::error::Error;
use crate::escape::escape;
use crate::events::EVENT_STREAM;

/// What an answer that is JSON may be, a refusal's problem document among them.
const JSON: &str = "application/json, application/problem+json";

/// The same, where the answer may be events instead.
const EVENTS_OR_JSON: &str = "text/event-stream, application/json, application/problem+json";

/// The header that names one intended write across its attempts, after the IETF HTTPAPI working group's
/// draft, "The Idempotency-Key HTTP Header Field".
pub const IDEMPOTENCY_KEY: &str = "idempotency-key";

/// The header that sends a write only while the resource still has the entity tag it names, RFC 9110 §13.1.1.
pub const IF_MATCH: &str = "if-match";

/// One request, whole: a method, a target that [`Base::target`] made, headers, and a body.
///
/// Its fields are private, so that no caller writes a header or leaves one out. The operations that write a
/// resource take its [`Write`]; an upload's take none, and say why. They take any target: their
/// caller alone keeps them to an upload's.
pub struct Request {
    verb: Verb,
    target: String,
    headers: Vec<(&'static str, String)>,
    body: Vec<u8>,
}

/// Requests that read.
impl Request {
    /// Reads the resource at `target`.
    pub fn get(target: String) -> Self {
        Self::new(Verb::Get, target, JSON)
    }

    /// Reads the content at `target`, whatever its type.
    pub fn download(target: String) -> Self {
        Self::new(Verb::Get, target, "*/*")
    }

    /// Follows the events at `target`, after the one whose cursor is `after` when there is one.
    pub fn events(target: String, after: Option<&str>) -> Self {
        let request = Self::new(Verb::Get, target, EVENT_STREAM);
        match after {
            Some(id) => request.with("last-event-id", id),
            None => request,
        }
    }
}

/// Requests that write, each an attempt at a [`Write`]. A body is sent as JSON, and `&()` sends none.
impl Request {
    /// Posts `body` to `target`.
    pub fn post(
        target: String,
        body: &(impl Serialize + ?Sized),
        write: &Write,
    ) -> Result<Self, Error> {
        let request = Self::new(Verb::Post, target, JSON);
        Ok(request.json(body)?.attempt(write))
    }

    /// Posts `body` to `target`, to be answered with events or with JSON.
    pub fn post_for_events(
        target: String,
        body: &(impl Serialize + ?Sized),
        write: &Write,
    ) -> Result<Self, Error> {
        let request = Self::new(Verb::Post, target, EVENTS_OR_JSON);
        Ok(request.json(body)?.attempt(write))
    }

    /// Puts `body` at `target`.
    pub fn put(
        target: String,
        body: &(impl Serialize + ?Sized),
        write: &Write,
    ) -> Result<Self, Error> {
        let request = Self::new(Verb::Put, target, JSON);
        Ok(request.json(body)?.attempt(write))
    }

    /// Deletes the resource at `target`.
    pub fn delete(target: String, write: &Write) -> Self {
        Self::new(Verb::Delete, target, JSON).attempt(write)
    }
}

/// An upload's requests, by draft-ietf-httpbis-resumable-upload-16. None carries a [`Write`]: the service takes a
/// piece only at the offset it names, a second creation leaves an empty upload that expires, and an upload that is
/// cancelled twice is gone.
impl Request {
    /// Has the service make room for `file`, and sends nothing of it.
    pub fn create_upload(target: String, file: &Uploaded<'_>) -> Self {
        let name = format!("attachment; filename*=UTF-8''{}", escape(file.name));
        Self::new(Verb::Post, target, JSON)
            .with("upload-complete", "?0")
            .with("upload-length", file.length.to_string())
            .with("repr-digest", file.digest)
            .with("content-type", file.media_type)
            .with("content-disposition", name)
    }

    /// Sends a piece of the file to the upload at `target`.
    pub fn append_upload(target: String, piece: Piece<'_>) -> Self {
        let request = Self::new(Verb::Patch, target, JSON)
            .with("content-type", "application/partial-upload")
            .with("upload-offset", piece.offset.to_string())
            .with("upload-complete", if piece.is_last { "?1" } else { "?0" })
            .with("content-digest", piece.digest);
        Self {
            body: piece.bytes,
            ..request
        }
    }

    /// Asks how much of the upload at `target` the service holds.
    pub fn upload_offset(target: String) -> Self {
        Self::new(Verb::Head, target, JSON)
    }

    /// Has the service drop the upload at `target`.
    pub fn cancel_upload(target: String) -> Self {
        Self::new(Verb::Delete, target, JSON)
    }
}

/// What a transport reads of it to send it.
impl Request {
    /// Its method, by which [`Access::allows`] lets it pass.
    pub fn verb(&self) -> Verb {
        self.verb
    }

    /// Its URL.
    pub fn target(&self) -> &str {
        &self.target
    }

    /// Its headers, in the order they are sent, but for those that a connection adds.
    pub fn headers(&self) -> impl Iterator<Item = (&'static str, &str)> {
        self.headers
            .iter()
            .map(|(name, value)| (*name, value.as_str()))
    }

    /// What it carries.
    pub fn into_body(self) -> Vec<u8> {
        self.body
    }
}

impl Request {
    fn new(verb: Verb, target: String, accept: &str) -> Self {
        Self {
            verb,
            target,
            headers: vec![("accept", accept.to_owned())],
            body: Vec::new(),
        }
    }

    fn with(mut self, name: &'static str, value: impl Into<String>) -> Self {
        self.headers.push((name, value.into()));
        self
    }

    fn json(self, body: &(impl Serialize + ?Sized)) -> Result<Self, Error> {
        let body = serde_json::to_vec(body).map_err(|error| Error::Request(error.to_string()))?;
        if body == b"null" {
            return Ok(self);
        }
        let request = self.with("content-type", "application/json");
        Ok(Self { body, ..request })
    }

    fn attempt(self, write: &Write) -> Self {
        let headers = write.headers().into_iter();
        headers.fold(self, |request, (name, value)| request.with(name, value))
    }
}

/// It shows how long the body is, and not what a person wrote in it.
impl fmt::Debug for Request {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Request")
            .field("verb", &self.verb)
            .field("target", &self.target)
            .field("headers", &self.headers)
            .field("body", &format_args!("{} bytes", self.body.len()))
            .finish()
    }
}

/// The file that an upload is of.
#[derive(Debug, Clone, Copy)]
pub struct Uploaded<'a> {
    /// Its name.
    pub name: &'a str,
    /// Its media type.
    pub media_type: &'a str,
    /// Its length in bytes.
    pub length: u64,
    /// Its digest, as RFC 9530 writes one in a field.
    pub digest: &'a str,
}

/// A piece of an upload.
pub struct Piece<'a> {
    /// Where in the file it starts.
    pub offset: u64,
    /// Whether the file ends with it.
    pub is_last: bool,
    /// Its own digest, as RFC 9530 writes one in a field.
    pub digest: &'a str,
    /// What is in it.
    pub bytes: Vec<u8>,
}

/// The method of a request.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verb {
    /// `GET`.
    Get,
    /// `HEAD`.
    Head,
    /// `POST`.
    Post,
    /// `PUT`.
    Put,
    /// `PATCH`.
    Patch,
    /// `DELETE`.
    Delete,
}

impl Verb {
    /// Whether it only reads, as RFC 9110 §9.2.1 calls `GET` and `HEAD` safe.
    pub fn is_safe(self) -> bool {
        matches!(self, Self::Get | Self::Head)
    }
}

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

impl Access {
    /// Refuses a request that this access doesn't send. [`Verb::is_safe`] names what may pass, so a new verb is
    /// refused until someone decides it reads.
    pub fn allows(self, verb: Verb) -> Result<(), Error> {
        if self == Self::ReadWrite || verb.is_safe() {
            return Ok(());
        }
        Err(Error::ReadOnly)
    }
}

/// Names one write a person meant, across every attempt to send it: made once, when the write is decided, and
/// sent again unchanged with each attempt, so that a service that keeps the keys it saw applies the write once.
///
/// It is the client's run, which `origin` names at random, and the write's number in that run, which the
/// caller counts. Two runs never share an origin, so two writes never share a key.
///
/// It is held as it is sent, quotes and all: the IETF HTTPAPI draft makes the header a Structured Field, RFC 8941,
/// whose value must be a String.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct IdempotencyKey(String);

impl IdempotencyKey {
    /// The key of the write numbered `write` in the run named `origin`.
    pub fn new(origin: u128, write: u64) -> Self {
        Self(format!("\"{origin:032x}-{write}\""))
    }

    /// The key as it is sent.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for IdempotencyKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// An entity tag, RFC 9110 §8.8.3, as the service wrote it in an `ETag`, quotes and all: the version of a
/// resource that a write expects to change.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct EntityTag(String);

impl EntityTag {
    /// The tag in an `ETag` header's value, or `None` when it isn't one. A weak tag is none, since `If-Match`
    /// compares strongly.
    pub fn parse(value: &str) -> Option<Self> {
        let value = value.trim();
        let inner = value.strip_prefix('"')?.strip_suffix('"')?;
        let is_etagc = |byte: u8| byte == 0x21 || (0x23..=0x7E).contains(&byte) || byte >= 0x80;
        inner.bytes().all(is_etagc).then(|| Self(value.to_owned()))
    }

    /// The tag as it is sent.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// What a request that writes carries so that sending it again is safe: the key of the write it is an attempt
/// at, and the version it expects to change, when the service gave one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Write {
    /// The write this is an attempt at.
    pub key: IdempotencyKey,
    /// The version of the resource it expects to change. A resource changed meanwhile is left alone, and the
    /// service refuses with 412, which [`Error::is_stale`] tells.
    pub expected: Option<EntityTag>,
}

impl Write {
    /// A write with `key` that expects no version.
    pub fn new(key: IdempotencyKey) -> Self {
        Self {
            key,
            expected: None,
        }
    }

    /// The same write, sent only while the resource is still at `version`. One tried again with a newer version,
    /// after a 412, is a new write with a key of its own: a service that keeps keys answers this one with the same
    /// 412 for as long as it keeps it.
    #[must_use]
    pub fn expecting(self, version: Option<EntityTag>) -> Self {
        Self {
            expected: version,
            ..self
        }
    }

    /// The headers that carry it.
    pub fn headers(&self) -> Vec<(&'static str, &str)> {
        let key = (IDEMPOTENCY_KEY, self.key.as_str());
        let expected = self.expected.as_ref().map(|tag| (IF_MATCH, tag.as_str()));
        std::iter::once(key).chain(expected).collect()
    }
}

/// The base URL of a service, in the form requests are appended to, without a trailing slash.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Base(String);

impl Base {
    /// Checks `url`. Without `allow_plain_http`, only this machine is reached without TLS.
    pub fn new(url: &str, allow_plain_http: bool) -> Result<Self, Error> {
        // Not the URL itself, which may hold what is secret wherever a mistake in it put that.
        let refuse =
            |why: &str| Error::Setup(format!("the service's address isn't a base URL: {why}"));
        let uri: http::Uri = url.parse().map_err(|_| refuse("it can't be parsed"))?;
        if !matches!(uri.scheme_str(), Some("http" | "https")) {
            return Err(refuse("it needs http:// or https://"));
        }
        if uri.authority().is_some_and(|it| it.as_str().contains('@')) {
            return Err(refuse("it can't carry credentials"));
        }
        if uri.query().is_some() || url.contains('#') {
            return Err(refuse("it can't have a query or a fragment"));
        }
        let is_plain = uri.scheme_str() == Some("http");
        if is_plain && !allow_plain_http && !uri.host().is_some_and(is_loopback) {
            return Err(refuse("it needs https://, as it isn't on this machine"));
        }
        Ok(Self(url.trim_end_matches('/').to_owned()))
    }

    /// The base as one address is always written: with its scheme and its host in lowercase, and without a
    /// port that goes without saying.
    pub fn address(&self) -> String {
        let (scheme, rest) = self.0.split_once("://").unwrap_or(("", &self.0));
        let scheme = scheme.to_ascii_lowercase();
        let (host, path) = rest.split_at(rest.find('/').unwrap_or(rest.len()));
        let usual = if scheme == "http" { ":80" } else { ":443" };
        let host = host.strip_suffix(usual).unwrap_or(host);
        format!("{scheme}://{}{path}", host.to_ascii_lowercase())
    }

    /// The URL of `path` with `query`. Each segment and each name and value is percent-encoded, so an id can't
    /// change the route, and a segment that would climb or stay is refused.
    pub fn target(&self, path: &[&str], query: &[(&str, &str)]) -> Result<String, Error> {
        let mut target = self.0.clone();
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

fn is_loopback(host: &str) -> bool {
    let address = host.trim_start_matches('[').trim_end_matches(']');
    host.eq_ignore_ascii_case("localhost")
        || address
            .parse()
            .is_ok_and(|address: IpAddr| address.is_loopback())
}

/// The `T` that takes any success as its answer, without reading it: `()`, and nothing else.
pub fn unread<T: DeserializeOwned>() -> Option<T> {
    T::deserialize(Unread).ok()
}

/// A successful answer's `body` as a `T`. An empty body is JSON's `null`, and any other has to be JSON.
pub fn decode<T: DeserializeOwned>(status: u16, media_type: &str, body: &[u8]) -> Result<T, Error> {
    let undecodable = |detail| Error::Decode { status, detail };
    let json = if body.is_empty() {
        b"null"
    } else if media_type == "application/json" || media_type.ends_with("+json") {
        body
    } else {
        return Err(undecodable(format!(
            "{media_type:?} isn't application/json"
        )));
    };
    serde_json::from_slice(json).map_err(|error| undecodable(error.to_string()))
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
