//! HTTP over TCP and TLS.
//!
//! This is the one module that names the HTTP and TLS libraries. It sends what it is given: which
//! requests may be sent is `client`'s to decide.

use std::convert::Infallible;
use std::error::Error as StdError;
use std::io;
use std::pin::Pin;
use std::sync::Arc;
use std::task::{Context, Poll};
use std::time::Duration;

use http_body_util::BodyExt;
use hyper::Method;
use hyper::body::{Body, Bytes, Frame, Incoming, SizeHint};
use hyper::header::{CONTENT_TYPE, HeaderMap, HeaderValue};
use hyper_rustls::{HttpsConnector, HttpsConnectorBuilder};
use hyper_util::client::legacy::Client;
use hyper_util::client::legacy::connect::HttpConnector;
use hyper_util::rt::{TokioExecutor, TokioTimer};
use rustls::CertificateError;

use native_core::error::{Distrust, Error, Unlogged};
use native_core::request::{Request, Verb};

/// How much of a body is handed over at once, and so how finely its progress is told.
const FRAME: usize = 64 << 10;

/// What a request carries, handed to the connection a frame at a time.
struct Content {
    rest: Bytes,
    taken: Option<Taken>,
}

/// Told how many more bytes the connection took. They are on their way then, and not yet with the service.
pub(crate) type Taken = Box<dyn Fn(usize) + Send + Sync>;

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

/// Whether what the system trusts is read once, as a client is made, so that an authority added since counts only for the
/// next. Elsewhere the system itself is asked at every connection.
pub(crate) const TRUST_IS_READ_ONCE: bool = cfg!(all(
    unix,
    not(target_vendor = "apple"),
    not(target_os = "android")
));

/// How long a connection that nothing uses is kept. The library's own is 90 s, by when a proxy at its usual 60 or 75 s may
/// have closed it, just as the next request goes into it: that one is lost, and nobody can say whether it arrived.
const KEPT_FOR: Duration = Duration::from_secs(50);

#[derive(Debug)]
pub(crate) struct Transport {
    client: Client<HttpsConnector<HttpConnector>, Content>,
}

impl Transport {
    /// Reads the operating system's trust store, and connects to nothing yet.
    pub(crate) fn new() -> Result<Self, Error> {
        // By hand, for the builder can't turn the delay off. It is what `build()` of hyper-rustls 0.27 makes, which leaves the
        // scheme to be checked by what is around it: whoever raises that version looks at `build()` again.
        let mut plain = HttpConnector::new();
        plain.enforce_http(false);
        // Else the end of a long body can wait some 40 ms for what went before it to be acknowledged.
        plain.set_nodelay(true);
        let connector = HttpsConnectorBuilder::new()
            .with_provider_and_platform_verifier(Arc::new(
                rustls::crypto::aws_lc_rs::default_provider(),
            ))
            .map_err(|error| Error::Setup(error.to_string()))?
            .https_or_http()
            .enable_http1()
            .wrap_connector(plain);
        let client = Client::builder(TokioExecutor::new())
            .pool_timer(TokioTimer::new())
            .pool_idle_timeout(KEPT_FOR)
            .build(connector);
        Ok(Self { client })
    }

    /// Sends `request` and resolves once the answer's headers are here. `taken` is told as its body goes.
    pub(crate) async fn send(
        &self,
        request: Request,
        taken: Option<Taken>,
    ) -> Result<Answer, Error> {
        let method = match request.verb() {
            Verb::Get => Method::GET,
            Verb::Head => Method::HEAD,
            Verb::Post => Method::POST,
            Verb::Put => Method::PUT,
            Verb::Patch => Method::PATCH,
            Verb::Delete => Method::DELETE,
        };
        let mut outgoing = hyper::Request::builder()
            .method(method)
            .uri(request.target());
        for (name, value) in request.headers() {
            outgoing = outgoing.header(name, value.as_bytes());
        }
        let body = Content {
            rest: request.into_body().into(),
            taken,
        };
        let outgoing = outgoing
            .body(body)
            .map_err(|error| Error::Request(error.to_string()))?;
        let response = self.client.request(outgoing).await.map_err(unanswered)?;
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
            if let Ok(bytes) = frame.map_err(broke)?.into_data() {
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

fn media_type(value: Option<&HeaderValue>) -> String {
    value
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.split(';').next())
        .unwrap_or_default()
        .trim()
        .to_ascii_lowercase()
}

/// Why a request got no answer, by whether the service was reached.
fn unanswered(error: hyper_util::client::legacy::Error) -> Error {
    if let Some(refused) = refused_certificate(&error) {
        return Error::Untrusted {
            why: distrust(refused),
            detail: Unlogged(format!("invalid peer certificate: {}", words(refused))),
        };
    }
    let what = if error.is_connect() {
        "can't connect to the service"
    } else {
        BROKE
    };
    // The library's own message names only its step, so its causes are told alone.
    told(
        what,
        error.source().map(ToString::to_string),
        error.source(),
    )
}

/// What the system's verifier said of the service's certificate, where that is why there is no connection. An I/O error
/// gives the causes of what it wraps and not that itself, so each is looked into.
fn refused_certificate<'e>(error: &'e (dyn StdError + 'static)) -> Option<&'e CertificateError> {
    if let Some(rustls::Error::InvalidCertificate(why)) = error.downcast_ref() {
        return Some(why);
    }
    let wrapped = error
        .downcast_ref::<io::Error>()
        .and_then(io::Error::get_ref);
    let cause = match wrapped {
        Some(wrapped) => wrapped as &(dyn StdError + 'static),
        None => error.source()?,
    };
    refused_certificate(cause)
}

/// What the library says, or the system where the library only passes that on.
fn words(why: &CertificateError) -> String {
    match why {
        CertificateError::Other(said) => said.to_string(),
        _ => why.to_string(),
    }
}

fn distrust(why: &CertificateError) -> Distrust {
    match why {
        CertificateError::UnknownIssuer => Distrust::UnknownAuthority,
        CertificateError::NotValidForName | CertificateError::NotValidForNameContext { .. } => {
            Distrust::WrongName
        }
        // Windows has one code for both sides (CERT_E_EXPIRED), and macOS says that it expired of both.
        CertificateError::Expired | CertificateError::ExpiredContext { .. } if cfg!(windows) => {
            Distrust::OutOfDate
        }
        CertificateError::Expired | CertificateError::ExpiredContext { .. } => Distrust::Expired,
        CertificateError::NotValidYet | CertificateError::NotValidYetContext { .. } => {
            Distrust::NotYetValid
        }
        CertificateError::Other(said) => apples(&said.to_string()),
        _ => Distrust::Other,
    }
}

/// Security.framework's reasons that rustls-platform-verifier gives no type to: it ends its words with the system's code.
/// See `SecBase.h`: errSecNotTrusted, errSecCertificateExpired and errSecCertificateNotValidYet. macOS 26 gives the second
/// for a certificate that isn't valid yet too, so it doesn't say which.
fn apples(said: &str) -> Distrust {
    match said.rsplit(": ").next() {
        Some("-67843") => Distrust::UnknownAuthority,
        Some("-67818") => Distrust::OutOfDate,
        Some("-67819") => Distrust::NotYetValid,
        _ => Distrust::Other,
    }
}

/// Why an answer broke off.
fn broke(error: hyper::Error) -> Error {
    told(BROKE, Some(error.to_string()), Some(&error))
}

const BROKE: &str = "the connection to the service broke";

/// What failed in plain words, then what the library says of it, down to its last cause.
fn told(what: &str, first: Option<String>, from: Option<&(dyn StdError + 'static)>) -> Error {
    let Some(mut detail) = first else {
        return Error::Network(what.to_owned());
    };
    let mut cause = from.and_then(StdError::source);
    while let Some(error) = cause {
        let text = error.to_string();
        if !detail.ends_with(&text) {
            detail = format!("{detail}: {text}");
        }
        cause = error.source();
    }
    Error::Network(format!("{what} ({detail})"))
}
