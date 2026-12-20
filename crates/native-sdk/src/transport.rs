//! HTTP over TCP and TLS.
//!
//! This is the one module that names the HTTP and TLS libraries. It sends what it is given: which
//! requests may be sent is `client`'s to decide.

use std::net::IpAddr;
use std::sync::Arc;

use http_body_util::{BodyExt, Full};
use hyper::body::{Bytes, Incoming};
use hyper::header::{ACCEPT, CONTENT_TYPE, HeaderName, HeaderValue};
use hyper::{Method, Request, Uri};
use hyper_rustls::{HttpsConnector, HttpsConnectorBuilder};
use hyper_util::client::legacy::Client;
use hyper_util::client::legacy::connect::HttpConnector;
use hyper_util::rt::{TokioExecutor, TokioTimer};

use crate::error::Error;

const LAST_EVENT_ID: HeaderName = HeaderName::from_static("last-event-id");

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Verb {
    Get,
    Post,
    Put,
    Delete,
}

/// One request, with everything it carries already encoded.
#[derive(Debug)]
pub(crate) struct Outgoing<'a> {
    pub(crate) verb: Verb,
    pub(crate) target: String,
    pub(crate) accept: &'static str,
    pub(crate) last_event_id: Option<&'a str>,
    pub(crate) json: Option<Vec<u8>>,
}

#[derive(Debug)]
pub(crate) struct Transport {
    client: Client<HttpsConnector<HttpConnector>, Full<Bytes>>,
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
            Verb::Post => Method::POST,
            Verb::Put => Method::PUT,
            Verb::Delete => Method::DELETE,
        };
        let mut request = Request::builder()
            .method(method)
            .uri(outgoing.target)
            .header(ACCEPT, outgoing.accept);
        if let Some(id) = outgoing.last_event_id {
            request = request.header(LAST_EVENT_ID, id.as_bytes());
        }
        if outgoing.json.is_some() {
            request = request.header(CONTENT_TYPE, "application/json");
        }
        let request = request
            .body(Full::from(outgoing.json.unwrap_or_default()))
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
    body: Incoming,
}

impl Answer {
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
