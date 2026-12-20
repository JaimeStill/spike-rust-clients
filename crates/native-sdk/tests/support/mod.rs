//! A service on loopback that a test scripts one connection at a time, down to the bytes of each
//! write.

#![allow(
    dead_code,
    reason = "each test file compiles this module and uses its own part of it"
)]
#![allow(
    clippy::unwrap_used,
    reason = "clippy.toml allows it in test functions, which this module only serves"
)]

use std::io::{Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::sync::mpsc::{Receiver, channel};
use std::thread;
use std::time::Duration;

use native_sdk::client::{Access, Client, Options};
use native_sdk::runtime::Runtime;

/// The longest a test waits for something that should happen at once.
pub const SOON: Duration = Duration::from_secs(5);

/// A request as it arrived: its first line, its headers in lowercase, and its body.
#[derive(Debug)]
pub struct Received {
    pub line: String,
    pub headers: Vec<(String, String)>,
    pub body: String,
}

impl Received {
    pub fn header(&self, name: &str) -> Option<&str> {
        let found = self.headers.iter().find(|(header, _)| header == name);
        found.map(|(_, value)| value.as_str())
    }
}

/// What the service does with each connection, in order. The last one repeats.
pub type Script = fn(&mut TcpStream);

pub struct Service {
    address: SocketAddr,
    requests: Receiver<Received>,
    endings: Receiver<()>,
}

impl Service {
    pub fn new(scripts: &'static [Script]) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let (sender, requests) = channel();
        let (ended, endings) = channel();
        thread::spawn(move || {
            for (index, stream) in listener.incoming().enumerate() {
                let mut stream = stream.unwrap();
                let script = scripts[index.min(scripts.len() - 1)];
                let (sender, ended) = (sender.clone(), ended.clone());
                thread::spawn(move || {
                    if let Some(request) = read(&mut stream) {
                        _ = sender.send(request);
                        script(&mut stream);
                        _ = ended.send(());
                    }
                });
            }
        });
        Self {
            address,
            requests,
            endings,
        }
    }

    pub fn url(&self) -> String {
        format!("http://{}/api", self.address)
    }

    pub fn client(&self) -> Client {
        self.client_with(Options::default())
    }

    pub fn client_with(&self, options: Options) -> Client {
        Client::new(&self.url(), Access::ReadWrite, options).unwrap()
    }

    /// The next request, waiting for one that is on its way.
    pub fn received(&self) -> Received {
        self.requests.recv_timeout(SOON).unwrap()
    }

    /// Whether a script is still running, such as one in [`wait_for_close`].
    pub fn is_serving(&self) -> bool {
        self.endings.try_recv().is_err()
    }

    /// Waits for a script to end.
    pub fn served(&self) {
        self.endings.recv_timeout(SOON).unwrap();
    }

    /// Whether nothing more arrives in a while.
    pub fn is_quiet(&self) -> bool {
        let wait = Duration::from_millis(200);
        self.requests.recv_timeout(wait).is_err()
    }
}

pub fn runtime() -> Runtime {
    Runtime::new().unwrap()
}

pub fn answer(stream: &mut TcpStream, status: &str, media_type: &str, body: &str) {
    let length = body.len();
    let head = format!(
        "HTTP/1.1 {status}\r\ncontent-type: {media_type}\r\ncontent-length: {length}\r\nconnection: close\r\n\r\n"
    );
    write(stream, head + body);
}

pub fn json(stream: &mut TcpStream, body: &str) {
    answer(stream, "200 OK", "application/json; charset=utf-8", body);
}

pub fn problem(stream: &mut TcpStream, status: &str, body: &str) {
    answer(stream, status, "application/problem+json", body);
}

/// Opens an event stream that goes on until [`end`], or breaks when the connection closes first.
pub fn open_events(stream: &mut TcpStream) {
    let head =
        "HTTP/1.1 200 OK\r\ncontent-type: text/event-stream\r\ntransfer-encoding: chunked\r\n\r\n";
    write(stream, head);
}

pub fn send(stream: &mut TcpStream, bytes: impl AsRef<[u8]>) {
    let bytes = bytes.as_ref();
    write(stream, format!("{:x}\r\n", bytes.len()));
    write(stream, bytes);
    write(stream, "\r\n");
}

pub fn end(stream: &mut TcpStream) {
    write(stream, "0\r\n\r\n");
}

/// Blocks until the client closes its side.
pub fn wait_for_close(stream: &mut TcpStream) {
    _ = stream.read(&mut [0]);
}

fn write(stream: &mut TcpStream, bytes: impl AsRef<[u8]>) {
    _ = stream.write_all(bytes.as_ref());
    _ = stream.flush();
}

fn read(stream: &mut TcpStream) -> Option<Received> {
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
    let mut request = Received {
        line: lines.next().unwrap().to_owned(),
        headers: lines
            .filter_map(|line| line.split_once(": "))
            .map(|(name, value)| (name.to_ascii_lowercase(), value.to_owned()))
            .collect(),
        body: String::new(),
    };
    let length = request
        .header("content-length")
        .map_or(0, |length| length.parse().unwrap());
    let mut body = vec![0; length];
    stream.read_exact(&mut body).ok()?;
    request.body = String::from_utf8(body).unwrap();
    Some(request)
}
