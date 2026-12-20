//! HTTP over TCP and TLS.
//!
//! This is the one module that names the HTTP and TLS libraries. It sends what it is given: which
//! requests may be sent is `client`'s to decide.

use std::convert::Infallible;
use std::fmt;
use std::net::IpAddr;
use std::pin::Pin;
use std::sync::Arc;
use std::task::{Context, Poll};

use http_body_util::BodyExt;
use hyper::body::{Body, Bytes, Frame, Incoming, SizeHint};
use hyper::header::{ACCEPT, CONTENT_TYPE, HeaderMap, HeaderValue};
use hyper::{Method, Request, Uri};
use hyper_rustls::{HttpsConnector, HttpsConnectorBuilder};
use hyper_util::client::legacy::Client;
use hyper_util::client::legacy::connect::HttpConnector;
use hyper_util::rt::{TokioExecutor, TokioTimer};

use crate::error::Error;

/// How much of a body is handed over at once, and so how finely its progress is told.
const FRAME: usize = 64 << 10;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Verb {
    Get,
    Head,
    Post,
    Put,
    Patch,
    Delete,
}

/// One request, with everything it carries already encoded.
#[derive(Debug)]
pub(crate) struct Outgoing<'a> {
    pub(crate) verb: Verb,
    pub(crate) target: String,
    pub(crate) accept: &'static str,
    pub(crate) headers: Vec<(&'static str, &'a str)>,
    pub(crate) body: Content,
}

/// What a request carries, handed to the connection a frame at a time.
#[derive(Default)]
pub(crate) struct Content {
    rest: Bytes,
    taken: Option<Taken>,
}

/// Told how many more bytes the connection took. They are on their way then, and not yet with the service.
pub(crate) type Taken = Box<dyn Fn(usize) + Send + Sync>;

impl Content {
    pub(crate) fn new(bytes: Vec<u8>) -> Self {
        Self {
            rest: bytes.into(),
            taken: None,
        }
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.rest.is_empty()
    }

    pub(crate) fn told(bytes: Vec<u8>, taken: Taken) -> Self {
        Self {
            rest: bytes.into(),
            taken: Some(taken),
        }
    }
}

impl fmt::Debug for Content {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Content({} bytes)", self.rest.len())
    }
}

impl Body for Content {
    type Data = Bytes;
    type Error = Infallible;

    fn poll_frame(
        mut self: Pin<&mut Self>,
        _: &mut Context<'_>,
    ) -> Poll<Option<Result<Frame<Bytes>, Infallible>>> {
        if self.rest.is_empty() {
            return Poll::Ready(None);
        }
        let length = self.rest.len().min(FRAME);
        let frame = self.rest.split_to(length);
        if let Some(taken) = &self.taken {
            taken(length);
        }
        Poll::Ready(Some(Ok(Frame::data(frame))))
    }

    fn is_end_stream(&self) -> bool {
        self.rest.is_empty()
    }

    fn size_hint(&self) -> SizeHint {
        SizeHint::with_exact(self.rest.len() as u64)
    }
}

#[derive(Debug)]
pub(crate) struct Transport {
    client: Client<HttpsConnector<HttpConnector>, Content>,
}

impl Transport {
    /// Reads the operating system's trust store, and connects to nothing yet.
    pub(crate) fn new() -> Result<Self, Error> {
        let connector = HttpsConnectorBuilder::new()
            .with_provider_and_platform_verifier(Arc::new(
                rustls::crypto::aws_lc_rs::default_provider(),
            ))
            .map_err(|error| Error::Setup(error.to_string()))?
            .https_or_http()
            .enable_http1()
            .build();
        let client = Client::builder(TokioExecutor::new())
            .pool_timer(TokioTimer::new())
            .build(connector);
        Ok(Self { client })
    }

    /// Sends `outgoing` and resolves once the answer's headers are here.
    pub(crate) async fn send(&self, outgoing: Outgoing<'_>) -> Result<Answer, Error> {
        let method = match outgoing.verb {
            Verb::Get => Method::GET,
            Verb::Head => Method::HEAD,
            Verb::Post => Method::POST,
            Verb::Put => Method::PUT,
            Verb::Patch => Method::PATCH,
            Verb::Delete => Method::DELETE,
        };
        let mut request = Request::builder()
            .method(method)
            .uri(outgoing.target)
            .header(ACCEPT, outgoing.accept);
        for (name, value) in outgoing.headers {
            request = request.header(name, value.as_bytes());
        }
        let request = request
            .body(outgoing.body)
            .map_err(|error| Error::Request(error.to_string()))?;
        let response = self.client.request(request).await.map_err(network)?;
        Ok(Answer {
            status: response.status().as_u16(),
            reason: response
                .status()
                .canonical_reason()
                .unwrap_or_default()
                .to_owned(),
            media_type: media_type(response.headers().get(CONTENT_TYPE)),
            headers: response.headers().clone(),
            body: response.into_body(),
        })
    }
}

/// An answer whose body is still arriving. Dropping it closes the connection.
#[derive(Debug)]
pub(crate) struct Answer {
    pub(crate) status: u16,
    pub(crate) reason: String,
    pub(crate) media_type: String,
    headers: HeaderMap,
    body: Incoming,
}

impl Answer {
    pub(crate) fn is_success(&self) -> bool {
        (200..300).contains(&self.status)
    }

    /// The value of the header `name`, when it is text.
    pub(crate) fn header(&self, name: &str) -> Option<&str> {
        self.headers.get(name)?.to_str().ok()
    }

    /// The next bytes of the body, or `None` at its end. Cancelling it loses none.
    pub(crate) async fn chunk(&mut self) -> Result<Option<Bytes>, Error> {
        while let Some(frame) = self.body.frame().await {
            if let Ok(bytes) = frame.map_err(network)?.into_data() {
                return Ok(Some(bytes));
            }
        }
        Ok(None)
    }

    /// The whole body, refused as soon as it passes `limit` bytes.
    pub(crate) async fn bytes(&mut self, limit: usize) -> Result<Vec<u8>, Error> {
        let mut all = Vec::new();
        while let Some(chunk) = self.chunk().await? {
            if chunk.len() > limit - all.len() {
                return Err(Error::TooLarge { limit });
            }
            all.extend_from_slice(&chunk);
        }
        Ok(all)
    }

    /// The first `limit` bytes of the body, or as many as came before it broke.
    pub(crate) async fn start(&mut self, limit: usize) -> Vec<u8> {
        let mut start = Vec::new();
        while start.len() < limit
            && let Ok(Some(chunk)) = self.chunk().await
        {
            start.extend_from_slice(&chunk[..chunk.len().min(limit - start.len())]);
        }
        start
    }
}

/// The base URL in the form requests are appended to, without a trailing slash. Without
/// `allow_plain_http`, only this machine is reached without TLS.
pub(crate) fn base(url: &str, allow_plain_http: bool) -> Result<String, Error> {
    let refuse = |why: &str| Error::Setup(format!("{url:?} isn't a base URL: {why}"));
    let uri: Uri = url.parse().map_err(|_| refuse("it can't be parsed"))?;
    if !matches!(uri.scheme_str(), Some("http" | "https")) {
        return Err(refuse("it needs http:// or https://"));
    }
    if uri.authority().is_some_and(|it| it.as_str().contains('@')) {
        return Err(Error::Setup(
            "a base URL can't carry credentials".to_owned(),
        ));
    }
    if uri.query().is_some() || url.contains('#') {
        return Err(refuse("it can't have a query or a fragment"));
    }
    if uri.scheme_str() == Some("http") && !allow_plain_http && !uri.host().is_some_and(is_loopback)
    {
        return Err(refuse("it needs https://, as it isn't on this machine"));
    }
    Ok(url.trim_end_matches('/').to_owned())
}

/// A base URL that [`base`] gave, as one address is always written: with its scheme and its host in lowercase,
/// and without a port that goes without saying.
pub(crate) fn address(base: &str) -> String {
    let (scheme, rest) = base.split_once("://").unwrap_or(("", base));
    let scheme = scheme.to_ascii_lowercase();
    let (host, path) = rest.split_at(rest.find('/').unwrap_or(rest.len()));
    let usual = if scheme == "http" { ":80" } else { ":443" };
    let host = host.strip_suffix(usual).unwrap_or(host);
    format!("{scheme}://{}{path}", host.to_ascii_lowercase())
}

fn is_loopback(host: &str) -> bool {
    let address = host.trim_start_matches('[').trim_end_matches(']');
    host.eq_ignore_ascii_case("localhost")
        || address
            .parse()
            .is_ok_and(|address: IpAddr| address.is_loopback())
}

fn media_type(value: Option<&HeaderValue>) -> String {
    value
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.split(';').next())
        .unwrap_or_default()
        .trim()
        .to_ascii_lowercase()
}

/// The library's own message names only the step that failed, so the causes are joined to it.
fn network(error: impl std::error::Error) -> Error {
    let mut detail = error.to_string();
    let mut cause = error.source();
    while let Some(error) = cause {
        let text = error.to_string();
        if !detail.ends_with(&text) {
            detail = format!("{detail}: {text}");
        }
        cause = error.source();
    }
    Error::Network(detail)
}
