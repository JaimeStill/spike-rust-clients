//! This experiment's own Mikoshi, and an app on it.

use native_fixture::server::once;
use std::io::ErrorKind::{TimedOut, WouldBlock};
use std::io::{Read, Write};
use std::net::{Shutdown, TcpStream};
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use mikoshi_domain::contexts::{Contexts, Name, NewContext};
use mikoshi_domain::error::Error;
use mikoshi_domain::id::{ContextId, ItemId};
use mikoshi_domain::items::Items;
use mikoshi_domain::time::Zone;
use mikoshi_fixture::own::own;
use mikoshi_fixture::server::{Received, Service, runtime, write};
use mikoshi_state::app::App;
use mikoshi_state::command::Command;
use mikoshi_state::disk::Disk;
use mikoshi_state::service::Options;
use mikoshi_state::state::Start;
use native_core::request::Access;
use native_http::cache::Cache;
use native_http::client::Client;
use native_http::folders::Folders;
use native_http::runtime::Runtime;

const LONG: Duration = Duration::from_secs(30);

pub fn client(access: Access) -> Client {
    Client::new(
        &format!("http://{}/api", own()),
        access,
        native_http::client::Options::default(),
    )
    .unwrap()
}

pub fn app(access: Access) -> App {
    app_on(client(access))
}

/// An app on `client`, which reaches this experiment's own Mikoshi by some way.
pub fn app_on(client: Client) -> App {
    app_as(client, Options::default())
}

/// The same, by these options.
pub fn app_as(client: Client, options: Options) -> App {
    let runtime = Arc::new(runtime());
    let folder = concat!(env!("CARGO_TARGET_TMPDIR"), "/live-content");
    let mut disk = Disk::none(client);
    disk.cache = Some(Cache::new(folder, 1 << 28));
    app_with(disk, Start::in_zone(Zone::UTC), runtime, options)
}

/// An app on what `folder` keeps, as a client is after a restart. It listens to no events, and is on its way at once.
pub fn app_in(folder: &Path, client: Client) -> App {
    let folders = Folders {
        settings: folder.join("settings"),
        state: folder.join("state"),
        data: folder.join("data"),
        cache: folder.join("cache"),
    };
    let (disk, left) = Disk::open(&folders, client);
    let start = Start {
        is_live: false,
        left,
        ..Start::in_zone(Zone::UTC)
    };
    App::new(disk, Arc::new(runtime()), start, Options::default(), || {})
}

fn app_with(disk: Disk, start: Start, runtime: Arc<Runtime>, options: Options) -> App {
    let mut app = App::new(disk, runtime, start, options, || {});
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

/// The connection on which `request` went to this experiment's own Mikoshi, as it came.
fn sent_on(request: &Received) -> TcpStream {
    let address = own().parse().unwrap();
    let mut upstream = TcpStream::connect_timeout(&address, LONG).unwrap();
    upstream.set_write_timeout(Some(LONG)).unwrap();
    let mut head = format!("{} HTTP/1.1\r\n", request.line);
    for (name, value) in &request.headers {
        if !name.eq_ignore_ascii_case("connection") {
            head.push_str(&format!("{name}: {value}\r\n"));
        }
    }
    head.push_str("connection: close\r\n\r\n");
    upstream.write_all(head.as_bytes()).unwrap();
    upstream.write_all(&request.bytes).unwrap();
    upstream
}

/// This experiment's own Mikoshi's answer to `request`, byte for byte, which it is handed as it came. The service
/// has [`LONG`] for all of it.
fn passed_on(request: &Received) -> Vec<u8> {
    let until = Instant::now() + LONG;
    let mut upstream = sent_on(request);
    let mut answer = Vec::new();
    let mut part = vec![0; 1 << 16];
    loop {
        // Each read has what is left, so that an answer that trickles ends as one that never comes does.
        let left = until.saturating_duration_since(Instant::now());
        assert!(!left.is_zero(), "no whole answer to {}", request.line);
        upstream.set_read_timeout(Some(left)).unwrap();
        match upstream.read(&mut part).unwrap() {
            0 => return answer,
            count => answer.extend_from_slice(&part[..count]),
        }
    }
}

/// A way to this experiment's own Mikoshi that loses the answer to the first request `cut` names: the request
/// reaches the service whole, and its answer never comes back, as when a connection breaks after a write was sent.
/// Every other request and answer passes through as it is.
pub fn breaking(cut: impl Into<String>) -> Service {
    let cut = cut.into();
    let is_cut = AtomicBool::new(false);
    Service::handled(move |request, stream| {
        let answer = passed_on(request);
        if request.line == cut && !is_cut.swap(true, Ordering::SeqCst) {
            return;
        }
        write(stream, answer);
    })
}

/// A way to this experiment's own Mikoshi on which what the relay sends comes as it is sent, and only while `is_open`: once
/// that ends the connection breaks, and each that is tried breaks too. Everything else passes through as it is.
pub fn relayed(is_open: Arc<AtomicBool>) -> Service {
    /// How long until it is seen that the way was closed.
    const LOOK: Duration = Duration::from_millis(50);
    Service::handled(move |request, stream| {
        if !request.line.starts_with("GET /api/events") {
            write(stream, passed_on(request));
            return;
        }
        let until = Instant::now() + 10 * LONG;
        let mut upstream = is_open.load(Ordering::SeqCst).then(|| sent_on(request));
        let mut part = vec![0; 1 << 16];
        while let Some(from) = &mut upstream {
            from.set_read_timeout(Some(LOOK)).unwrap();
            let is_over = match from.read(&mut part) {
                Ok(0) => true,
                Ok(count) => stream.write_all(&part[..count]).is_err(),
                Err(error) => !matches!(error.kind(), WouldBlock | TimedOut),
            };
            if is_over || !is_open.load(Ordering::SeqCst) || Instant::now() > until {
                upstream = None;
            }
        }
        _ = stream.shutdown(Shutdown::Both);
    })
}

/// A way to this experiment's own Mikoshi on which a file goes in pieces of `size` bytes, since each answer names that
/// as the most it takes, and which carries `room` pieces: any after them never gets there, nor an answer to it.
pub fn in_pieces(size: usize, room: Arc<AtomicUsize>) -> Service {
    Service::handled(move |request, stream| {
        let is_piece = request.line.starts_with("PATCH");
        let one_less = |room: usize| room.checked_sub(1);
        if is_piece
            && room
                .try_update(Ordering::SeqCst, Ordering::SeqCst, one_less)
                .is_err()
        {
            return;
        }
        let answer = passed_on(request);
        let end = answer.windows(4).position(|it| it == b"\r\n\r\n").unwrap();
        let head = str::from_utf8(&answer[..end]).unwrap().lines();
        let head = head.map(|line| match line.split_once(": ") {
            Some((name, _)) if name.eq_ignore_ascii_case("upload-limit") => {
                format!("{name}: max-append-size={size}\r\n")
            }
            _ => format!("{line}\r\n"),
        });
        write(
            stream,
            [head.collect::<String>().as_bytes(), &answer[end + 2..]].concat(),
        );
    })
}

/// Gives up what a test that failed has sent of its uploads, which the folder's notes know, by the client that sent it.
pub struct HalfSent<'a>(pub &'a Path, pub Client);

impl Drop for HalfSent<'_> {
    fn drop(&mut self) {
        if !std::thread::panicking() {
            return;
        }
        let mut app = app_in(self.0, self.1.clone());
        let uploads = app.state().uploads().iter();
        let uploads: Vec<_> = uploads.map(|it| it.id()).collect();
        for id in uploads {
            _ = app.run(Command::Cancel(id));
        }
        app.finish(LONG);
        println!("left: {:?}", app.state().uploads());
    }
}

/// Deletes the item a test made, which is known by its id alone.
pub struct ItemCleanup(pub ItemId);

impl Drop for ItemCleanup {
    fn drop(&mut self) {
        let items = Items::new(client(Access::ReadWrite));
        _ = runtime().block_on(items.delete(self.0, &once()));
    }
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

/// Makes a context in the root, which its test deletes by its id.
pub fn new_context(name: &str) -> ContextId {
    let contexts = Contexts::new(client(Access::ReadWrite));
    let new = NewContext {
        parent: ContextId::ROOT,
        name: Name::new(name).unwrap_or_else(|error| panic!("{error:?}")),
        filter: None,
    };
    let made = runtime().block_on(contexts.create(&new, &once()));
    made.unwrap_or_else(|error| panic!("{error:?}")).id()
}
