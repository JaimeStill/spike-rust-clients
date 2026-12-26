//! A Linux desktop with nobody at it: a bus of the test's own with a made-up portal on it, which says what it is asked to
//! open and answers as it is told to. Nothing of it reaches the desktop of whoever runs the test.

use std::collections::HashMap;
use std::io::Read;
use std::os::linux::net::SocketAddrExt as _;
use std::os::unix::net::{SocketAddr, UnixListener};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;
use std::time::Duration;
use zbus::Message;
use zbus::blocking::Connection;
use zbus::blocking::connection::Builder;
use zbus::zvariant::{OwnedFd, OwnedObjectPath, OwnedValue, Value};

/// Far longer than the stand-in takes.
pub const BOUND: Duration = Duration::from_secs(10);
/// The portal's own name on the bus.
const PORTAL: &str = ":1.5";
const DESKTOP: &str = "org.freedesktop.portal.Desktop";
const PATH: &str = "/org/freedesktop/portal/desktop";

/// What the portal was asked to open.
#[derive(Debug)]
pub struct Asked {
    /// What is in the file, from where it was handed over.
    pub bytes: Vec<u8>,
    /// The window's name.
    pub window: String,
    /// Whether it was handed over to be written to.
    pub is_writable: bool,
    /// The request's name, for [`Desktop::answer`].
    pub request: String,
}

struct Portal(Sender<Asked>);

#[zbus::interface(name = "org.freedesktop.portal.OpenURI")]
impl Portal {
    fn open_file(
        &self,
        window: String,
        file: OwnedFd,
        options: HashMap<String, OwnedValue>,
    ) -> OwnedObjectPath {
        let token = options["handle_token"].downcast_ref::<String>().unwrap();
        let request = format!("{PATH}/request/1_7/{token}");
        let mut file = std::fs::File::from(std::os::fd::OwnedFd::from(file));
        let mut bytes = Vec::new();
        file.read_to_end(&mut bytes).unwrap();
        let is_writable = std::io::Write::write(&mut file, b"x").is_ok();
        let asked = Asked {
            bytes,
            window,
            is_writable: is_writable || options.contains_key("writable"),
            request: request.clone(),
        };
        _ = self.0.send(asked);
        request.try_into().unwrap()
    }
}

struct Bus;

#[zbus::interface(name = "org.freedesktop.DBus")]
impl Bus {
    fn hello(&self) -> &str {
        ":1.7"
    }

    fn add_match(&self, _rule: &str) {}

    fn get_name_owner(&self, name: &str) -> String {
        assert_eq!(name, DESKTOP);
        PORTAL.to_owned()
    }
}

/// The bus, and what its portal was asked.
#[derive(Debug)]
pub struct Desktop {
    /// Its D-Bus address.
    pub address: String,
    /// Each ask, as it comes.
    pub asked: Receiver<Asked>,
    bus: Receiver<Connection>,
}

impl Desktop {
    /// One with a portal that opens files, where it `has_portal`. Its socket is no file, whose path could be too long.
    pub fn new(has_portal: bool) -> Self {
        static COUNT: AtomicU64 = AtomicU64::new(0);
        let count = COUNT.fetch_add(1, Ordering::Relaxed);
        let name = format!("native-fixture-{}-{count}", std::process::id());
        let socket = SocketAddr::from_abstract_name(&name).unwrap();
        let listener = UnixListener::bind_addr(&socket).unwrap();
        let (ask, asked) = mpsc::channel();
        let (serve, bus) = mpsc::channel();
        thread::spawn(move || {
            for stream in listener.incoming() {
                let builder = Builder::async_io_unix_stream(stream.unwrap());
                let builder = builder.server(zbus::Guid::generate()).unwrap().p2p();
                let mut builder = builder.serve_at("/org/freedesktop/DBus", Bus).unwrap();
                if has_portal {
                    builder = builder.serve_at(PATH, Portal(ask.clone())).unwrap();
                }
                // One that left at once is no connection.
                let Ok(connection) = builder.build() else {
                    continue;
                };
                if serve.send(connection).is_err() {
                    return;
                }
            }
        });
        Self {
            address: format!("unix:abstract={name}"),
            asked,
            bus,
        }
    }

    /// Answers the request of this name, as the portal does: 0 where it opened, 1 where the person closed its question. Each
    /// ask is answered or [passed over](Self::pass) in its turn.
    pub fn answer(&self, request: &str, code: u32) {
        let signal = Message::signal(request, "org.freedesktop.portal.Request", "Response");
        let signal = signal.unwrap().sender(PORTAL).unwrap();
        let results: HashMap<&str, Value<'_>> = HashMap::new();
        self.tell(&signal.build(&(code, results)).unwrap());
    }

    /// The portal goes, as the bus says of it, and an ask that is open has no answer. It takes the place of one.
    pub fn end_portal(&self) {
        const BUS: &str = "org.freedesktop.DBus";
        let signal = Message::signal("/org/freedesktop/DBus", BUS, "NameOwnerChanged");
        let signal = signal.unwrap().sender(BUS).unwrap();
        self.tell(&signal.build(&(DESKTOP, PORTAL, "")).unwrap());
    }

    fn tell(&self, signal: &Message) {
        let bus = self.bus.recv_timeout(BOUND).unwrap();
        bus.send(signal).unwrap();
        // It lasts until the other side leaves.
        thread::spawn(move || zbus::blocking::MessageIterator::from(&bus).last());
    }

    /// Leaves an ask without an answer, and says whether whoever asked left the bus within [`BOUND`].
    pub fn pass(&self) -> bool {
        let bus = self.bus.recv_timeout(BOUND).unwrap();
        let (tell, told) = mpsc::channel();
        thread::spawn(move || {
            _ = zbus::blocking::MessageIterator::from(&bus).last();
            _ = tell.send(());
        });
        told.recv_timeout(BOUND).is_ok()
    }

    /// Whether anybody ever came to the bus.
    pub fn was_reached(&self) -> bool {
        self.bus.try_recv().is_ok() || self.asked.try_recv().is_ok()
    }
}
