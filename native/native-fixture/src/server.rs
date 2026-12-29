//! A service on loopback that a test scripts, and that keeps what it was asked.
//!
//! [`Service::answering`] gives whole answers in order, [`Service::routed`] decides each from its request,
//! [`Service::handled`] gets its connection too, and [`Service::scripted`] goes down to the bytes of each write. Every connection has a thread of its own,
//! so one that a test holds back doesn't hold back the others. What fails there fails the test, as it lets go of the service.

use std::io::{Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use native_core::request::{Access, IdempotencyKey, Write as Attempt};
use native_http::client::{Client, Options};
use native_http::runtime::Runtime;

/// A write that a test sends once, with a key that no other write has, of this test process or of another: the
/// process's id and the time it first made one name its writes, as a client's random origin does.
pub fn once() -> Attempt {
    static WRITES: AtomicU64 = AtomicU64::new(0);
    static ORIGIN: OnceLock<u128> = OnceLock::new();
    let origin = ORIGIN.get_or_init(|| {
        let since = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default();
        u128::from(std::process::id()) << 96 | since.as_nanos()
    });
    Attempt::new(IdempotencyKey::new(
        *origin,
        WRITES.fetch_add(1, Ordering::Relaxed),
    ))
}

/// The longest a test waits for something that should happen at once.
pub const SOON: Duration = Duration::from_secs(5);

/// A request, byte for byte as it arrived, but for the HTTP version its first line ended in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Received {
    /// The method and the target, such as `GET /api/items`.
    pub line: String,
    /// The headers, in order.
    pub headers: Vec<(String, String)>,
    /// The body as text, with what isn't UTF-8 replaced.
    pub body: String,
    /// The body.
    pub bytes: Vec<u8>,
}

impl Received {
    /// The value of the header `name`, whose case doesn't matter.
    pub fn header(&self, name: &str) -> Option<&str> {
        let mut headers = self.headers.iter();
        let found = headers.find(|(header, _)| header.eq_ignore_ascii_case(name));
        found.map(|(_, value)| value.as_str())
    }
}

/// What becomes of a connection once its request was answered.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Connection {
    /// It ends.
    Closes,
    /// It waits for another request, as [`respond_and_stay`] lets the client know. A system has only so many ports to
    /// give, Windows about 16,000, and holds one for minutes after its connection has closed, so a test that asks tens
    /// of thousands of times uses them up for itself and for those that run after it.
    Stays,
}

/// What the service does with a connection once it has read its request.
pub type Script = fn(&mut TcpStream);

/// A service on loopback, whose API is under `/api`.
#[derive(Debug)]
pub struct Service {
    address: SocketAddr,
    requests: Receiver<Received>,
    endings: Receiver<()>,
    failure: Arc<Mutex<Option<String>>>,
    runtime: OnceLock<Runtime>,
}

impl Service {
    /// Gives `answers`, each a status and a body, in order, and the last one to every request after it.
    pub fn answering<B: Into<String>>(answers: impl IntoIterator<Item = (u16, B)>) -> Self {
        let answers: Vec<(u16, String)> = answers
            .into_iter()
            .map(|(status, body)| (status, body.into()))
            .collect();
        Self::reading(move |index, _, stream| {
            let (status, body) = &answers[index.min(answers.len() - 1)];
            respond(stream, *status, body);
        })
    }

    /// Gives each request the status and body that `answer` makes for it. Requests are answered side by
    /// side, so an answer that blocks holds back its own request alone.
    pub fn routed(answer: impl Fn(&Received) -> (u16, String) + Send + Sync + 'static) -> Self {
        Self::handled(move |request, stream| {
            let (status, body) = answer(request);
            respond(stream, status, &body);
        })
    }

    /// Runs `answer` on each request and its connection, side by side. One that writes nothing leaves its
    /// request without an answer.
    pub fn handled(answer: impl Fn(&Received, &mut TcpStream) + Send + Sync + 'static) -> Self {
        Self::reading(move |_, request, stream| answer(request, stream))
    }

    /// As [`handled`](Self::handled), but a request `tears` names is cut within its body, after as many bytes
    /// as it says, and the connection with it. `answer` says what becomes of the connection.
    pub fn tearing(
        tears: impl Fn(&Received) -> Option<usize> + Send + Sync + 'static,
        answer: impl Fn(&Received, &mut TcpStream) -> Connection + Send + Sync + 'static,
    ) -> Self {
        Self::serve(move |_, stream, requests| {
            let mut is_answered = false;
            while let Some(mut request) = read_head(stream) {
                let length = request.header("content-length").unwrap_or("0");
                let length: usize = length.parse().unwrap();
                let torn = tears(&request);
                request.bytes = vec![0; torn.unwrap_or(length).min(length)];
                if stream.read_exact(&mut request.bytes).is_err() {
                    break;
                }
                request.body = String::from_utf8_lossy(&request.bytes).into_owned();
                _ = requests.send(request.clone());
                is_answered = true;
                if torn.is_some() || answer(&request, stream) == Connection::Closes {
                    break;
                }
            }
            is_answered
        })
    }

    /// Runs one of `scripts` on each connection, in order, and the last one on every connection after it.
    pub fn scripted(scripts: &'static [Script]) -> Self {
        Self::reading(move |index, _, stream| scripts[index.min(scripts.len() - 1)](stream))
    }

    /// Answers the first request on each connection with the JSON `body`, and closes the connection
    /// once it has read a second one.
    pub fn dying_on_reuse(body: &'static str) -> Self {
        Self::serve(move |_, stream, requests| {
            let Some(first) = read(stream) else {
                return false;
            };
            _ = requests.send(first);
            json_and_stay(stream, body);
            if let Some(second) = read(stream) {
                _ = requests.send(second);
            }
            true
        })
    }

    fn reading(answer: impl Fn(usize, &Received, &mut TcpStream) + Send + Sync + 'static) -> Self {
        Self::serve(move |index, stream, requests| {
            let Some(request) = read(stream) else {
                return false;
            };
            _ = requests.send(request.clone());
            answer(index, &request, stream);
            true
        })
    }

    fn serve(
        connection: impl Fn(usize, &mut TcpStream, &Sender<Received>) -> bool + Send + Sync + 'static,
    ) -> Self {
        let connection = Arc::new(connection);
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let (sender, requests) = channel();
        let (ended, endings) = channel();
        let failure = Arc::new(Mutex::new(None));
        let failed = Arc::clone(&failure);
        thread::spawn(move || {
            for (index, stream) in listener.incoming().enumerate() {
                let mut stream = stream.unwrap();
                // An answer goes out in pieces, and each would wait some 40 ms for the one before to be acknowledged.
                _ = stream.set_nodelay(true);
                let connection = Arc::clone(&connection);
                let (sender, ended) = (sender.clone(), ended.clone());
                let failed = Arc::clone(&failed);
                thread::spawn(move || {
                    let answered = || connection(index, &mut stream, &sender);
                    match catch_unwind(AssertUnwindSafe(answered)) {
                        Ok(true) => _ = ended.send(()),
                        Ok(false) => {}
                        // It is noted before the stream is let go of, so whoever sees the connection end finds it.
                        Err(panic) => {
                            let said = panic.downcast_ref::<String>().cloned();
                            let said = said
                                .or_else(|| panic.downcast_ref().map(|it: &&str| (*it).to_owned()));
                            let mut failed = failed.lock().unwrap_or_else(PoisonError::into_inner);
                            failed.get_or_insert(said.unwrap_or_default());
                        }
                    }
                });
            }
        });
        Self {
            address,
            requests,
            endings,
            failure,
            runtime: OnceLock::new(),
        }
    }

    /// The API's base URL.
    pub fn url(&self) -> String {
        format!("http://{}/api", self.address)
    }

    /// Where it listens.
    pub fn address(&self) -> SocketAddr {
        self.address
    }

    /// A client that may write, with the default options.
    pub fn client(&self) -> Client {
        self.client_with(Access::ReadWrite, Options::default())
    }

    /// A client with `access` and `options`.
    pub fn client_with(&self, access: Access, options: Options) -> Client {
        Client::new(&self.url(), access, options).unwrap()
    }

    /// Runs `work` to its end on a runtime of the service's own.
    pub fn wait<F: Future>(&self, work: F) -> F::Output {
        self.runtime.get_or_init(runtime).block_on(work)
    }

    /// The next request, waiting for one that is on its way.
    pub fn received(&self) -> Received {
        self.requests.recv_timeout(SOON).unwrap()
    }

    /// The next request's first line, without the HTTP version.
    pub fn line(&self) -> String {
        self.received().line
    }

    /// Every request that has arrived and wasn't taken yet.
    pub fn arrived(&self) -> Vec<Received> {
        self.requests.try_iter().collect()
    }

    /// Whether every request was taken. An operation that has returned sent all it ever will.
    pub fn is_done(&self) -> bool {
        self.requests.try_recv().is_err()
    }

    /// Whether a connection is still being answered, such as by a script in [`wait_for_close`].
    pub fn is_serving(&self) -> bool {
        self.endings.try_recv().is_err()
    }

    /// Waits until a connection was answered.
    pub fn served(&self) {
        self.endings.recv_timeout(SOON).unwrap();
    }

    /// Whether nothing more arrives in a while. It waits on a clock, so it can pass when it should
    /// not, if a request comes later than that. It can't fail when it should pass.
    pub fn is_quiet(&self) -> bool {
        let wait = Duration::from_millis(200);
        self.requests.recv_timeout(wait).is_err()
    }
}

/// What a connection's thread asserts holds for the test that owns the service, or that would fail where nobody looks.
impl Drop for Service {
    fn drop(&mut self) {
        let failure = self
            .failure
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take();
        if let Some(said) = failure.filter(|_| !thread::panicking()) {
            panic!("a connection of the service failed: {said}");
        }
    }
}

/// A runtime for a test.
pub fn runtime() -> Runtime {
    Runtime::new().unwrap()
}

/// Reads one request, or nothing when the client closes its side first.
pub fn read(stream: &mut TcpStream) -> Option<Received> {
    let mut request = read_head(stream)?;
    let length = request.header("content-length").unwrap_or("0");
    request.bytes = vec![0; length.parse().unwrap()];
    stream.read_exact(&mut request.bytes).ok()?;
    request.body = String::from_utf8_lossy(&request.bytes).into_owned();
    Some(request)
}

/// Reads one request as far as its body, which is left for the caller.
pub fn read_head(stream: &mut TcpStream) -> Option<Received> {
    let mut head = Vec::new();
    let mut byte = [0];
    while !head.ends_with(b"\r\n\r\n") {
        if stream.read(&mut byte).ok()? == 0 {
            return None;
        }
        head.push(byte[0]);
    }
    let head = String::from_utf8(head).unwrap();
    let mut lines = head.lines();
    let line = lines.next().unwrap().strip_suffix(" HTTP/1.1").unwrap();
    Some(Received {
        line: line.to_owned(),
        headers: lines
            .filter_map(|line| line.split_once(": "))
            .map(|(name, value)| (name.to_owned(), value.to_owned()))
            .collect(),
        body: String::new(),
        bytes: Vec::new(),
    })
}

/// Writes `bytes` at once. A client that has gone is no error.
pub fn write(stream: &mut TcpStream, bytes: impl AsRef<[u8]>) {
    _ = stream.write_all(bytes.as_ref());
    _ = stream.flush();
}

/// Answers with `body` as JSON, or as a problem document from status 400 on, and ends the connection.
pub fn respond(stream: &mut TcpStream, status: u16, body: &str) {
    answer(stream, &format!("{status} T"), media_type(status), body);
}

/// The same, on a connection that [stays](Connection::Stays).
pub fn respond_and_stay(stream: &mut TcpStream, status: u16, body: &str) -> Connection {
    let (media_type, length) = (media_type(status), body.len());
    let head = format!("HTTP/1.1 {status} T\r\ncontent-type: {media_type}");
    write(
        stream,
        format!("{head}\r\ncontent-length: {length}\r\n\r\n{body}"),
    );
    Connection::Stays
}

fn media_type(status: u16) -> &'static str {
    if status < 400 {
        "application/json"
    } else {
        "application/problem+json"
    }
}

/// Answers with a status line's end, such as `200 OK`, a media type, and a body, and ends the connection.
pub fn answer(stream: &mut TcpStream, status: &str, media_type: &str, body: &str) {
    let length = body.len();
    let head = format!(
        "HTTP/1.1 {status}\r\ncontent-type: {media_type}\r\ncontent-length: {length}\r\nconnection: close\r\n\r\n"
    );
    write(stream, head + body);
}

/// Answers with `headers` and `body`, and ends the connection.
pub fn reply(stream: &mut TcpStream, status: u16, headers: &[(&str, &str)], body: &[u8]) {
    let mut head = format!("HTTP/1.1 {status} T\r\n");
    for (name, value) in headers {
        head.push_str(&format!("{name}: {value}\r\n"));
    }
    if status != 204 && !headers.iter().any(|(name, _)| *name == "Content-Length") {
        head.push_str(&format!("Content-Length: {}\r\n", body.len()));
    }
    let mut bytes = (head + "Connection: close\r\n\r\n").into_bytes();
    bytes.extend_from_slice(body);
    write(stream, bytes);
}

/// Answers with the JSON `body` and leaves the connection open for another request, which [`read`] waits for.
pub fn json_and_stay(stream: &mut TcpStream, body: &str) {
    let length = body.len();
    let head = "HTTP/1.1 200 OK\r\ncontent-type: application/json";
    write(
        stream,
        format!("{head}\r\ncontent-length: {length}\r\n\r\n{body}"),
    );
}

/// Opens an event stream that goes on until [`end`], or breaks when the connection closes first. It says that the connection
/// ends with it, as it does: a client that kept it would lose its next request there now and then.
pub fn open_events(stream: &mut TcpStream) {
    let head = "HTTP/1.1 200 OK\r\ncontent-type: text/event-stream\r\ntransfer-encoding: chunked\r\nconnection: close\r\n\r\n";
    write(stream, head);
}

/// Sends `bytes` as the next piece of an event stream.
pub fn send(stream: &mut TcpStream, bytes: impl AsRef<[u8]>) {
    let bytes = bytes.as_ref();
    write(stream, format!("{:x}\r\n", bytes.len()));
    write(stream, bytes);
    write(stream, "\r\n");
}

/// Ends an event stream, as the service does when it has nothing more to say.
pub fn end(stream: &mut TcpStream) {
    write(stream, "0\r\n\r\n");
}

/// Sends one event named `name`.
pub fn event(stream: &mut TcpStream, name: &str, data: &str) {
    send(stream, format!("event: {name}\ndata: {data}\n\n"));
}

/// Sends one event a reader can resume after, by its cursor.
pub fn resumable(stream: &mut TcpStream, cursor: &str, data: &str) {
    send(stream, format!("id: {cursor}\ndata: {data}\n\n"));
}

/// Blocks until the client has read what it wanted and closed its side.
pub fn wait_for_close(stream: &mut TcpStream) {
    _ = stream.read(&mut [0]);
}
