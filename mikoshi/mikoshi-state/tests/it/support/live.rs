//! This experiment's own Mikoshi, and an app on it.

use native_fixture::server::once;
use std::io::{Read, Write};
use std::net::TcpStream;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use mikoshi_domain::contexts::Contexts;
use mikoshi_domain::error::Error;
use mikoshi_domain::id::ContextId;
use mikoshi_domain::time::Zone;
use mikoshi_fixture::server::{Service, runtime, write};
use mikoshi_state::app::App;
use mikoshi_state::command::Command;
use mikoshi_state::disk::Disk;
use mikoshi_state::service::Options;
use mikoshi_state::state::Start;
use native_core::request::Access;
use native_http::cache::Cache;
use native_http::client::Client;

/// Its address is fixed, so that no test can write to another.
const OWN: &str = "http://127.0.0.1:18080/api";
const OWN_ADDRESS: &str = "127.0.0.1:18080";
const LONG: Duration = Duration::from_secs(30);

pub fn client(access: Access) -> Client {
    Client::new(OWN, access, native_http::client::Options::default()).unwrap()
}

pub fn app(access: Access) -> App {
    app_on(client(access))
}

/// An app on `client`, which reaches this experiment's own Mikoshi by some way.
pub fn app_on(client: Client) -> App {
    let runtime = Arc::new(runtime());
    let folder = concat!(env!("CARGO_TARGET_TMPDIR"), "/live-content");
    let mut disk = Disk::none(client);
    disk.cache = Some(Cache::new(folder, 1 << 28));
    let start = Start::in_zone(Zone::UTC);
    let mut app = App::new(disk, runtime, start, Options::default(), || {});
    finish(&mut app);
    app
}

pub fn finish(app: &mut App) -> Vec<String> {
    let taken = super::finished(app, LONG);
    assert!(app.state().waits_for().is_empty());
    taken.told
}

pub fn run(app: &mut App, command: Command) -> Vec<String> {
    assert_eq!(app.run(command), Ok(()));
    finish(app)
}

/// A way to this experiment's own Mikoshi that loses the answer to the first request `cut` names: the request
/// reaches the service whole, and its answer never comes back, as when a connection breaks after a write was sent.
/// Every other request and answer passes through as it is.
pub fn breaking(cut: &'static str) -> Service {
    let is_cut = AtomicBool::new(false);
    Service::handled(move |request, stream| {
        let mut upstream = TcpStream::connect(OWN_ADDRESS).unwrap();
        let mut head = format!("{} HTTP/1.1\r\n", request.line);
        for (name, value) in &request.headers {
            if !name.eq_ignore_ascii_case("connection") {
                head.push_str(&format!("{name}: {value}\r\n"));
            }
        }
        head.push_str("connection: close\r\n\r\n");
        upstream.write_all(head.as_bytes()).unwrap();
        upstream.write_all(&request.bytes).unwrap();
        let mut answer = Vec::new();
        upstream.read_to_end(&mut answer).unwrap();
        if request.line == cut && !is_cut.swap(true, Ordering::SeqCst) {
            return;
        }
        write(stream, answer);
    })
}

/// Deletes the context a test made, with what is in it, when it ends early.
pub struct Cleanup(pub ContextId);

impl Drop for Cleanup {
    fn drop(&mut self) {
        let contexts = Contexts::new(client(Access::ReadWrite));
        runtime().block_on(async {
            if let Err(Error::Unconfirmed { descendants }) =
                contexts.delete(self.0, 0, &once()).await
            {
                _ = contexts.delete(self.0, descendants, &once()).await;
            }
        });
    }
}
