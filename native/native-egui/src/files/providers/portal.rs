//! The desktop's own dialog to pick files, by its portal (`org.freedesktop.portal.FileChooser`), over the zbus that
//! AccessKit brings. `rfd` does the same and can't close the dialog, doesn't say that there is no portal, and waits for
//! ever for one that is gone (decision 0013).

use super::uri_list;
use crate::activation;
use crate::window::Handles;
use native_toolkit::{FileList, NoFiles};
use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::Duration;
use zbus::blocking::connection::Builder;
use zbus::blocking::fdo::DBusProxy;
use zbus::blocking::{Connection, MessageIterator};
use zbus::message::Type;
use zbus::zvariant::{OwnedValue, Value};
use zbus::{MatchRule, Message};

const DESKTOP: &str = "org.freedesktop.portal.Desktop";
const PATH: &str = "/org/freedesktop/portal/desktop";
const REQUEST: &str = "org.freedesktop.portal.Request";

/// How long each call may take, which may be what starts the portal: what D-Bus's own library gives a call. The dialog
/// itself has no limit, since a person is at it: it ends by them, by [`Dialog`]'s end, or with the portal.
const CALL: Duration = Duration::from_secs(25);

/// Opens dialogs for one window. Dropped, it closes the one that is open.
#[derive(Default)]
pub struct Picker {
    open: Option<Dialog>,
    /// The window's name for other programs, asked for once.
    name: Option<String>,
}

impl Picker {
    /// Opens one by this title, in the place of one that is open. The window of `handles` is the one it stands over, where
    /// it has some.
    pub fn open(
        &mut self,
        title: &str,
        handles: Option<Handles>,
        tell: impl FnOnce(Result<FileList, NoFiles>) + Send + Clone + 'static,
    ) {
        if let (None, Some(handles)) = (&self.name, handles) {
            // Without a name the dialog stands by itself.
            self.name = activation::name(handles)
                .inspect_err(|why| eprintln!("the file dialog stands by itself: {why}"))
                .ok();
        }
        let name = self.name.clone().unwrap_or_default();
        match open_on(None, title, name, tell.clone()) {
            Ok(dialog) => self.open = Some(dialog),
            Err(why) => tell(Err(why)),
        }
    }

    /// Closes the one that is open.
    pub fn close(&mut self) {
        self.open = None;
    }
}

/// The connection it goes over, once there is one, and whether it is over.
#[derive(Default)]
struct At {
    bus: Option<Connection>,
    is_over: bool,
}

fn lock(at: &Mutex<At>) -> MutexGuard<'_, At> {
    at.lock().unwrap_or_else(PoisonError::into_inner)
}

/// A dialog that is open, or about to be. Dropped, it closes, and answers nothing.
struct Dialog(Arc<Mutex<At>>);

impl Drop for Dialog {
    /// Closes the connection, which is the dialog's owner: the portal closes the dialogs of whoever leaves the bus, as
    /// it does for a program that ends. It also ends the wait for the answer.
    fn drop(&mut self) {
        let mut at = lock(&self.0);
        at.is_over = true;
        if let Some(bus) = at.bus.take() {
            _ = bus.close();
        }
    }
}

/// Opens one by this title over the window of this name, `parent`, where it isn't empty, on `builder`'s connection or the
/// session bus's. `tell` is called once, on another thread, unless the [`Dialog`] is dropped before.
fn open_on(
    builder: Option<Builder<'static>>,
    title: &str,
    parent: String,
    tell: impl FnOnce(Result<FileList, NoFiles>) + Send + 'static,
) -> Result<Dialog, NoFiles> {
    let at = Arc::new(Mutex::new(At::default()));
    let (own, title) = (Arc::clone(&at), title.to_owned());
    let wait = move || {
        let answer = ask(builder, &title, &parent, &own);
        if !lock(&own).is_over {
            tell(answer);
        }
    };
    let started = thread::Builder::new().name("pick".to_owned()).spawn(wait);
    started.map_err(|why| NoFiles::Failed(why.to_string()))?;
    Ok(Dialog(at))
}

/// Asks, and waits for the answer.
fn ask(
    builder: Option<Builder<'static>>,
    title: &str,
    parent: &str,
    at: &Mutex<At>,
) -> Result<FileList, NoFiles> {
    let none = |why: zbus::Error| NoFiles::NoPicker(why.to_string());
    let failed = |why: zbus::Error| NoFiles::Failed(why.to_string());
    // zbus has no limit for connecting: a bus that never authenticates holds this thread until the program ends, and
    // nothing else, since the person can cancel.
    let builder = builder.map_or_else(Builder::session, Ok).map_err(none)?;
    let bus = builder.method_timeout(CALL).build().map_err(none)?;
    {
        let mut at = lock(at);
        if at.is_over {
            return Err(NoFiles::Cancelled);
        }
        at.bus = Some(bus.clone());
    }
    let name = bus.unique_name().map(|it| it.as_str().to_owned());
    let name = name.unwrap_or_else(|| "none".to_owned());
    let name = name.trim_start_matches(':').replace('.', "_");
    // Known before the dialog opens, so that no answer is missed.
    let request = format!("{PATH}/request/{name}/pick");
    let heard = MessageIterator::from(&bus);
    listen(&bus, &request).map_err(failed)?;
    let options = HashMap::from([
        ("handle_token", Value::from("pick")),
        ("multiple", Value::from(true)),
    ]);
    let chooser = Some("org.freedesktop.portal.FileChooser");
    let asked = (parent, title, options);
    bus.call_method(Some(DESKTOP), PATH, chooser, "OpenFile", &asked)
        .map_err(|why| match why {
            // The portal didn't answer in time, or went as it was asked.
            zbus::Error::InputOutput(_) => failed(why),
            _ => none(why),
        })?;
    for message in heard {
        let message = message.map_err(failed)?;
        if let Some(answer) = answer(&message, &request) {
            return answer;
        }
    }
    Err(NoFiles::Failed("the session bus is gone".to_owned()))
}

/// Asks the bus for the request's answer, and for word that the portal is gone, whose dialog never answers then.
fn listen(bus: &Connection, request: &str) -> zbus::Result<()> {
    let signal = || MatchRule::builder().msg_type(Type::Signal);
    let response = signal()
        .sender(DESKTOP)?
        .interface(REQUEST)?
        .path(request)?;
    let gone = signal()
        .sender("org.freedesktop.DBus")?
        .member("NameOwnerChanged")?
        .arg(0, DESKTOP)?;
    let names = DBusProxy::new(bus)?;
    for rule in [response.build(), gone.build()] {
        names.add_match_rule(rule)?;
    }
    Ok(())
}

/// What a message says of the ask, where it ends it.
fn answer(message: &Message, request: &str) -> Option<Result<FileList, NoFiles>> {
    let header = message.header();
    let is_signal = message.message_type() == Type::Signal;
    let member = header.member().filter(|_| is_signal)?;
    match member.as_str() {
        "NameOwnerChanged" => {
            let (name, _, new): (String, String, String) = message.body().deserialize().ok()?;
            let is_gone = name == DESKTOP && new.is_empty();
            is_gone.then(|| Err(NoFiles::Failed("the desktop's portal is gone".to_owned())))
        }
        "Response" if header.path().is_some_and(|path| path == request) => {
            let body = message.body();
            let Ok((code, mut results)) = body.deserialize::<(u32, HashMap<String, OwnedValue>)>()
            else {
                return Some(Err(NoFiles::Failed(
                    "the portal's answer can't be read".to_owned(),
                )));
            };
            // 1 is Cancel, and 2 "ended in some other way", which GTK's dialog says where its window was closed.
            if code != 0 {
                return Some(Err(NoFiles::Cancelled));
            }
            let picked = results.remove("uris");
            let picked = picked.and_then(|it| Vec::<String>::try_from(it).ok());
            let picked = picked.unwrap_or_default();
            let paths = picked.iter().map(|it| uri_list::path_of(it.as_bytes()));
            Some(FileList::new(paths))
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::net::UnixStream;
    use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
    use zbus::zvariant::OwnedObjectPath;

    /// Far longer than the stand-in takes.
    const BOUND: Duration = Duration::from_secs(10);
    /// The request's, where the bus gives its callers no name, as between two alone.
    const OWN: &str = "/org/freedesktop/portal/desktop/request/none/pick";

    /// Whom a signal is for, which goes to all who listen.
    const NOBODY: Option<zbus::names::BusName<'static>> = None;

    /// A desktop's portal, which says what it is asked for: the window's name, the title, and whether for several.
    struct Chooser(Sender<(String, String, bool)>);

    #[zbus::interface(name = "org.freedesktop.portal.FileChooser")]
    impl Chooser {
        fn open_file(
            &self,
            parent: String,
            title: String,
            options: HashMap<String, OwnedValue>,
        ) -> OwnedObjectPath {
            let several = options
                .get("multiple")
                .and_then(|it| bool::try_from(it).ok());
            _ = self.0.send((parent, title, several == Some(true)));
            OwnedObjectPath::try_from(OWN).unwrap()
        }
    }

    /// The bus itself, which takes what is listened to.
    struct Bus;

    #[zbus::interface(name = "org.freedesktop.DBus")]
    impl Bus {
        fn add_match(&self, _rule: &str) {}
    }

    /// The far end of a connection, the dialog asked for on it, what was asked, and what the ask came to.
    struct Desktop {
        bus: Connection,
        dialog: Option<Dialog>,
        asked: Receiver<(String, String, bool)>,
        told: Receiver<Result<FileList, NoFiles>>,
    }

    impl Desktop {
        fn new(has_chooser: bool) -> Self {
            let (here, there) = UnixStream::pair().unwrap();
            let (ask, asked) = mpsc::channel();
            let served = thread::spawn(move || {
                let builder = Builder::async_io_unix_stream(there).server(zbus::Guid::generate());
                let builder = builder.unwrap().p2p();
                let mut builder = builder.serve_at("/org/freedesktop/DBus", Bus).unwrap();
                if has_chooser {
                    builder = builder.serve_at(PATH, Chooser(ask)).unwrap();
                }
                builder.build().unwrap()
            });
            let (tell, told) = mpsc::channel();
            let builder = Builder::async_io_unix_stream(here).p2p();
            let tell = move |it| _ = tell.send(it);
            let dialog = open_on(Some(builder), "Add files", "wayland:own".to_owned(), tell);
            Self {
                bus: served.join().unwrap(),
                dialog: Some(dialog.unwrap()),
                asked,
                told,
            }
        }

        /// One whose dialog is open.
        fn open() -> Self {
            let desktop = Self::new(true);
            let asked = desktop.asked.recv_timeout(BOUND).unwrap();
            assert_eq!(
                asked,
                ("wayland:own".to_owned(), "Add files".to_owned(), true)
            );
            desktop
        }

        fn respond(&self, path: &str, code: u32, uris: &[&str]) {
            let results = HashMap::from([("uris", Value::from(uris.to_vec()))]);
            let body = (code, results);
            let sent = self
                .bus
                .emit_signal(NOBODY, path, REQUEST, "Response", &body);
            sent.unwrap();
        }

        fn change_owner(&self, name: &str, new: &str) {
            let (path, bus) = ("/org/freedesktop/DBus", "org.freedesktop.DBus");
            let body = (name, ":1.5", new);
            let sent = self
                .bus
                .emit_signal(NOBODY, path, bus, "NameOwnerChanged", &body);
            sent.unwrap();
        }

        fn told(&self) -> Result<Result<FileList, NoFiles>, RecvTimeoutError> {
            self.told.recv_timeout(BOUND)
        }
    }

    #[test]
    fn several_files_come_of_one_ask_and_what_is_for_others_is_passed_by() {
        let desktop = Desktop::open();
        desktop.respond(
            "/org/freedesktop/portal/desktop/request/other/pick",
            0,
            &["file:///no"],
        );
        desktop.change_owner("org.freedesktop.portal.Documents", "");
        desktop.change_owner(DESKTOP, ":1.6");
        desktop.respond(
            OWN,
            0,
            &[
                "file:///tmp/a%20b",
                "file:///tmp/100%25",
                "https://example.org",
            ],
        );
        let list = desktop.told().unwrap().unwrap();
        let paths = ["/tmp/a b", "/tmp/100%"].map(std::path::PathBuf::from);
        assert_eq!((list.paths(), list.refused().len()), (&paths[..], 1));
        assert_eq!(
            desktop.told(),
            Err(RecvTimeoutError::Disconnected),
            "told once"
        );
    }

    #[test]
    fn a_dialog_that_is_closed_picks_nothing() {
        for code in [1, 2] {
            let desktop = Desktop::open();
            desktop.respond(OWN, code, &[]);
            assert_eq!(desktop.told(), Ok(Err(NoFiles::Cancelled)), "{code}");
        }
    }

    #[test]
    fn an_ask_ends_with_the_portal_or_the_bus() {
        let desktop = Desktop::open();
        desktop.change_owner(DESKTOP, "");
        let gone = desktop.told();
        assert!(matches!(gone, Ok(Err(NoFiles::Failed(_)))), "{gone:?}");
        let desktop = Desktop::open();
        desktop.bus.close().unwrap();
        let gone = desktop.told.recv_timeout(BOUND);
        assert!(matches!(gone, Ok(Err(NoFiles::Failed(_)))), "{gone:?}");
    }

    #[test]
    fn a_desktop_with_no_dialog_says_so() {
        let desktop = Desktop::new(false);
        let told = desktop.told();
        assert!(matches!(told, Ok(Err(NoFiles::NoPicker(_)))), "{told:?}");
    }

    #[test]
    fn a_dialog_that_is_dropped_leaves_the_bus_and_answers_nothing() {
        let mut desktop = Desktop::open();
        let closes = MessageIterator::from(&desktop.bus);
        drop(desktop.dialog.take());
        // Its thread ends, and what it would tell by goes with it.
        assert_eq!(desktop.told(), Err(RecvTimeoutError::Disconnected));
        // The portal's side sees the connection end.
        let (tell, told) = mpsc::channel();
        thread::spawn(move || {
            _ = closes.last();
            _ = tell.send(());
        });
        assert_eq!(told.recv_timeout(BOUND), Ok(()));
    }
}
