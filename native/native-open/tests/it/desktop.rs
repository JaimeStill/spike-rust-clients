//! A bus of the test's own with a made-up portal on it, which says what it is asked to open and answers as it is told to.

use std::collections::HashMap;
use std::io::Read;
use std::os::unix::net::UnixListener;
use std::path::Path;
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

/// What the portal was asked to open: what is in it, the window it was given, whether the file is given to be written, and
/// the request's name.
pub struct Asked {
    pub bytes: Vec<u8>,
    pub window: String,
    pub is_writable: bool,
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
pub struct Desktop {
    pub address: String,
    pub asked: Receiver<Asked>,
    bus: Receiver<Connection>,
}

impl Desktop {
    /// One in `folder`, which takes one ask. Its bus has a portal that opens files, where it `has_portal`.
    pub fn new(folder: &Path, has_portal: bool) -> Self {
        let socket = folder.join("bus");
        _ = std::fs::remove_file(&socket);
        let listener = UnixListener::bind(&socket).unwrap();
        let (ask, asked) = mpsc::channel();
        let (serve, bus) = mpsc::channel();
        thread::spawn(move || {
            let (stream, _) = listener.accept().unwrap();
            let builder = Builder::async_io_unix_stream(stream).server(zbus::Guid::generate());
            let builder = builder.unwrap().p2p();
            let mut builder = builder.serve_at("/org/freedesktop/DBus", Bus).unwrap();
            if has_portal {
                builder = builder.serve_at(PATH, Portal(ask)).unwrap();
            }
            _ = serve.send(builder.build().unwrap());
        });
        Self {
            address: format!("unix:path={}", socket.display()),
            asked,
            bus,
        }
    }

    /// Answers the request of this name, as the portal does.
    pub fn answer(&self, request: &str, code: u32) {
        let bus = self.bus.recv_timeout(BOUND).unwrap();
        let signal = Message::signal(request, "org.freedesktop.portal.Request", "Response");
        let signal = signal.unwrap().sender(PORTAL).unwrap();
        let results: HashMap<&str, Value<'_>> = HashMap::new();
        bus.send(&signal.build(&(code, results)).unwrap()).unwrap();
        // It lasts until the other side leaves.
        thread::spawn(move || zbus::blocking::MessageIterator::from(&bus).last());
    }

    /// Whether anybody ever came to the bus.
    pub fn was_reached(&self) -> bool {
        self.bus.try_recv().is_ok() || self.asked.try_recv().is_ok()
    }
}
