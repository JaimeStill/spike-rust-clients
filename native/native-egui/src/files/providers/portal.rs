//! The desktop's own dialog to pick files, by its portal (`org.freedesktop.portal.FileChooser`), over the zbus that
//! AccessKit brings. `rfd` does the same and can't close the dialog, doesn't say that there is no portal, and waits for
//! ever for one that is gone (decision 0013).
//!
//! Any program on the bus can send a signal to ours. So the portal is known by its owner on the bus, which no other can
//! take, and what says it is an answer or an end is believed of that owner and of the bus alone.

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
use zbus::names::{BusName, OwnedUniqueName, WellKnownName};
use zbus::zvariant::{OwnedObjectPath, OwnedValue, Value};
use zbus::{MatchRule, Message};

const DESKTOP: &str = "org.freedesktop.portal.Desktop";
const PATH: &str = "/org/freedesktop/portal/desktop";
const REQUEST: &str = "org.freedesktop.portal.Request";
const CHOOSER: &str = "org.freedesktop.portal.FileChooser";
/// The bus's own name, which it gives no program.
const BUS: &str = "org.freedesktop.DBus";

/// What a system without a dialog lacks.
const INSTALL: &str = "To have one, install xdg-desktop-portal and the part of it for your desktop, such as \
                       xdg-desktop-portal-gtk";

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
        // An ask that failed leaves the bus too, so that no dialog stays open which nobody hears.
        let mut at = lock(&own);
        if let Some(bus) = at.bus.take() {
            _ = bus.close();
        }
        let is_over = at.is_over;
        drop(at);
        if !is_over {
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
    let none = |why: zbus::Error| {
        eprintln!("there is no file dialog: {why}");
        NoFiles::NoPicker(INSTALL.to_owned())
    };
    let failed = |why: zbus::Error| {
        eprintln!("the file dialog failed: {why}");
        NoFiles::Failed("the desktop's portal failed".to_owned())
    };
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
    // Known before the dialog opens, so that no answer is missed, and by nobody else.
    let token = token().map_err(NoFiles::Failed)?;
    let request = format!("{PATH}/request/{name}/{token}");
    let heard = MessageIterator::from(&bus);
    listen(&bus, &request).map_err(failed)?;
    let owner = owner(&bus).map_err(none)?;
    let options = HashMap::from([
        ("handle_token", Value::from(token)),
        ("multiple", Value::from(true)),
    ]);
    let asked = (parent, title, options);
    let opened = bus.call_method(
        Some(owner.as_str()),
        PATH,
        Some(CHOOSER),
        "OpenFile",
        &asked,
    );
    let opened = opened.map_err(|why| {
        if is_missing(&why) {
            none(why)
        } else {
            failed(why)
        }
    })?;
    let own: OwnedObjectPath = opened.body().deserialize().map_err(failed)?;
    if own.as_str() != request {
        // A portal before 0.9 names it by itself, and its answer may be gone already.
        return Err(NoFiles::Failed(
            "the portal answers to another name".to_owned(),
        ));
    }
    for message in heard {
        let message = message.map_err(failed)?;
        if let Some(answer) = answer(&message, &request, &owner) {
            return answer;
        }
    }
    Err(NoFiles::Failed("the session bus is gone".to_owned()))
}

/// A name for one ask that no other program can guess, in the letters that a path on the bus may have.
fn token() -> Result<String, String> {
    let half = || getrandom::u64().map_err(|why| why.to_string());
    Ok(format!("pick_{:016x}{:016x}", half()?, half()?))
}

/// Whether a system lacks what was called, and not that it failed.
fn is_missing(why: &zbus::Error) -> bool {
    let zbus::Error::MethodError(name, ..) = why else {
        return false;
    };
    let known = name.strip_prefix("org.freedesktop.DBus.Error.");
    known.is_some_and(|it| matches!(it, "UnknownMethod" | "UnknownInterface" | "UnknownObject"))
}

/// The portal's own name on the bus, which starts it where it doesn't run yet.
fn owner(bus: &Connection) -> zbus::Result<OwnedUniqueName> {
    let names = DBusProxy::new(bus)?;
    let desktop = || BusName::try_from(DESKTOP);
    if let Ok(owner) = names.get_name_owner(desktop()?) {
        return Ok(owner);
    }
    names.start_service_by_name(WellKnownName::try_from(DESKTOP)?, 0)?;
    Ok(names.get_name_owner(desktop()?)?)
}

/// Asks the bus for the request's answer, and for word that the portal is gone, whose dialog never answers then.
fn listen(bus: &Connection, request: &str) -> zbus::Result<()> {
    let signal = || MatchRule::builder().msg_type(Type::Signal);
    let response = signal()
        .sender(DESKTOP)?
        .interface(REQUEST)?
        .path(request)?;
    let gone = signal()
        .sender(BUS)?
        .member("NameOwnerChanged")?
        .arg(0, DESKTOP)?;
    let names = DBusProxy::new(bus)?;
    for rule in [response.build(), gone.build()] {
        names.add_match_rule(rule)?;
    }
    Ok(())
}

/// What a message says of the ask, where it ends it. The sender is what the bus says it is, and never what the message's
/// own program does.
fn answer(
    message: &Message,
    request: &str,
    owner: &OwnedUniqueName,
) -> Option<Result<FileList, NoFiles>> {
    let header = message.header();
    if message.message_type() != Type::Signal {
        return None;
    }
    let sender = header.sender()?.as_str();
    match (header.interface()?.as_str(), header.member()?.as_str()) {
        (BUS, "NameOwnerChanged") if sender == BUS => {
            let (name, old, _): (String, String, String) = message.body().deserialize().ok()?;
            // Where another takes its place, that one knows nothing of the ask.
            let is_gone = name == DESKTOP && old == owner.as_str();
            is_gone.then(|| Err(NoFiles::Failed("the desktop's portal is gone".to_owned())))
        }
        (REQUEST, "Response")
            if sender == owner.as_str() && header.path().is_some_and(|path| path == request) =>
        {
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

    /// Far longer than the stand-in takes.
    const BOUND: Duration = Duration::from_secs(10);
    /// The portal's own name, and that of another program on the same bus.
    const PORTAL: &str = ":1.5";
    const OTHER: &str = ":1.66";

    /// What the portal was asked for: the window's name, the title, whether for several, and the request's name.
    type Asked = (String, String, bool, String);

    /// A desktop's portal, which says what it is asked for.
    struct Chooser {
        asked: Sender<Asked>,
        /// What it calls each request, where it doesn't take the name it is given.
        named: Option<&'static str>,
    }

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
            let token = options["handle_token"].downcast_ref::<String>().unwrap();
            // Between two alone, a caller has no name.
            let token = self.named.unwrap_or(&token);
            let request = format!("{PATH}/request/none/{token}");
            _ = self
                .asked
                .send((parent, title, several == Some(true), request.clone()));
            request.try_into().unwrap()
        }
    }

    /// The bus itself, which takes what is listened to, and starts the portal where it is asked for, if it can.
    struct Bus {
        has_portal: bool,
        runs: bool,
    }

    #[zbus::interface(name = "org.freedesktop.DBus")]
    impl Bus {
        fn add_match(&self, _rule: &str) {}

        fn get_name_owner(&self, name: &str) -> zbus::fdo::Result<String> {
            assert_eq!(name, DESKTOP);
            let none = || zbus::fdo::Error::NameHasNoOwner("nobody".to_owned());
            self.runs.then(|| PORTAL.to_owned()).ok_or_else(none)
        }

        fn start_service_by_name(&mut self, name: &str, _flags: u32) -> zbus::fdo::Result<u32> {
            assert_eq!(name, DESKTOP);
            let none = || zbus::fdo::Error::ServiceUnknown("no such service".to_owned());
            self.runs = self.has_portal;
            self.runs.then_some(1).ok_or_else(none)
        }
    }

    /// The far end of a connection, which is the bus and all on it, the dialog asked for, what was asked, and what the
    /// ask came to.
    struct Desktop {
        bus: Connection,
        dialog: Option<Dialog>,
        asked: Receiver<Asked>,
        told: Receiver<Result<FileList, NoFiles>>,
    }

    impl Desktop {
        fn new(bus: Bus, has_chooser: bool, named: Option<&'static str>) -> Self {
            let (here, there) = UnixStream::pair().unwrap();
            let (ask, asked) = mpsc::channel();
            let served = thread::spawn(move || {
                let builder = Builder::async_io_unix_stream(there).server(zbus::Guid::generate());
                let builder = builder.unwrap().p2p();
                let mut builder = builder.serve_at("/org/freedesktop/DBus", bus).unwrap();
                if has_chooser {
                    let chooser = Chooser { asked: ask, named };
                    builder = builder.serve_at(PATH, chooser).unwrap();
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

        /// One whose portal had to be started, and whose dialog is open, with the request's name.
        fn open() -> (Self, String) {
            let bus = Bus {
                has_portal: true,
                runs: false,
            };
            let desktop = Self::new(bus, true, None);
            let (parent, title, several, request) = desktop.asked.recv_timeout(BOUND).unwrap();
            assert_eq!(
                (&*parent, &*title, several),
                ("wayland:own", "Add files", true)
            );
            (desktop, request)
        }

        /// Sends what a program on the bus sends, with the sender's name that the bus gives it.
        fn send<B>(&self, sender: &str, (path, interface, member): (&str, &str, &str), body: &B)
        where
            B: zbus::export::serde::ser::Serialize + zbus::zvariant::DynamicType,
        {
            let signal = Message::signal(path, interface, member).unwrap();
            let signal = signal.sender(sender).unwrap().build(body).unwrap();
            self.bus.send(&signal).unwrap();
        }

        fn respond(&self, sender: &str, path: &str, code: u32, uris: &[&str]) {
            let results = HashMap::from([("uris", Value::from(uris.to_vec()))]);
            self.send(sender, (path, REQUEST, "Response"), &(code, results));
        }

        fn change_owner(&self, sender: &str, name: &str, old: &str, new: &str) {
            let signal = ("/org/freedesktop/DBus", BUS, "NameOwnerChanged");
            self.send(sender, signal, &(name, old, new));
        }

        fn told(&self) -> Result<Result<FileList, NoFiles>, RecvTimeoutError> {
            self.told.recv_timeout(BOUND)
        }
    }

    #[test]
    fn several_files_come_of_one_ask_and_what_is_for_others_is_passed_by() {
        let (desktop, request) = Desktop::open();
        let other = format!("{PATH}/request/other/pick");
        desktop.respond(PORTAL, &other, 0, &["file:///no"]);
        desktop.change_owner(BUS, "org.freedesktop.portal.Documents", ":1.7", "");
        desktop.change_owner(BUS, DESKTOP, "", PORTAL);
        let uris = [
            "file:///tmp/a%20b",
            "file:///tmp/100%25",
            "https://example.org",
        ];
        desktop.respond(PORTAL, &request, 0, &uris);
        let list = desktop.told().unwrap().unwrap();
        let paths = ["/tmp/a b", "/tmp/100%"].map(std::path::PathBuf::from);
        assert_eq!((list.paths(), list.refused().len()), (&paths[..], 1));
        assert_eq!(
            desktop.told(),
            Err(RecvTimeoutError::Disconnected),
            "told once"
        );
    }

    /// Another program on the bus, which even knows the request's name, neither answers for the person nor ends the ask.
    #[test]
    fn what_another_program_sends_is_not_the_portal_s_nor_the_bus_s() {
        let (desktop, request) = Desktop::open();
        desktop.respond(OTHER, &request, 0, &["file:///forged"]);
        desktop.respond(OTHER, &request, 1, &[]);
        desktop.change_owner(OTHER, DESKTOP, PORTAL, "");
        // The portal's own name is no pass for what the bus says, nor the bus's for what the portal does.
        desktop.change_owner(PORTAL, DESKTOP, PORTAL, "");
        desktop.respond(BUS, &request, 0, &["file:///forged"]);
        // By the portal, and no answer of a request's.
        let results = HashMap::from([("uris", Value::from(vec!["file:///forged"]))]);
        let elsewhere = (&*request, "org.example.Other", "Response");
        desktop.send(PORTAL, elsewhere, &(0_u32, results));
        desktop.respond(PORTAL, &request, 0, &["file:///picked"]);
        let list = desktop.told().unwrap().unwrap();
        assert_eq!(list.paths(), [std::path::PathBuf::from("/picked")]);
    }

    /// Two asks have names of which neither tells the other.
    #[test]
    fn each_ask_has_a_name_that_can_t_be_guessed() {
        let names = [(); 2].map(|()| Desktop::open().1);
        let random = names
            .each_ref()
            .map(|it| it.rsplit_once("/pick_").unwrap().1);
        assert_ne!(random[0], random[1]);
        for name in random {
            assert!(
                name.len() == 32 && name.bytes().all(|it| it.is_ascii_hexdigit()),
                "{name}"
            );
        }
    }

    /// Its answer would be missed, and the person would pick for nothing.
    #[test]
    fn a_portal_that_names_the_request_by_itself_is_told_as_failed() {
        let bus = Bus {
            has_portal: true,
            runs: true,
        };
        let desktop = Desktop::new(bus, true, Some("t1"));
        let told = desktop.told();
        assert!(matches!(told, Ok(Err(NoFiles::Failed(_)))), "{told:?}");
    }

    #[test]
    fn a_dialog_that_is_closed_picks_nothing() {
        for code in [1, 2] {
            let (desktop, request) = Desktop::open();
            desktop.respond(PORTAL, &request, code, &[]);
            assert_eq!(desktop.told(), Ok(Err(NoFiles::Cancelled)), "{code}");
        }
    }

    #[test]
    fn an_ask_ends_with_the_portal_or_the_bus() {
        let is_failed = |told: &Result<_, _>| matches!(told, Ok(Err(NoFiles::Failed(_))));
        // Gone, or gone and started anew, which knows nothing of the ask.
        for new in ["", ":1.9"] {
            let (desktop, _) = Desktop::open();
            desktop.change_owner(BUS, DESKTOP, PORTAL, new);
            let told = desktop.told();
            assert!(is_failed(&told), "{new:?}: {told:?}");
        }
        let (desktop, _) = Desktop::open();
        desktop.bus.close().unwrap();
        let told = desktop.told.recv_timeout(BOUND);
        assert!(is_failed(&told), "{told:?}");
    }

    /// Whether no portal can be started, or one has no dialog.
    #[test]
    fn a_desktop_with_no_dialog_says_so() {
        for has_portal in [false, true] {
            let bus = Bus {
                has_portal,
                runs: false,
            };
            let told = Desktop::new(bus, false, None).told();
            // What to install, and nothing of the bus's own words.
            assert_eq!(told, Ok(Err(NoFiles::NoPicker(INSTALL.to_owned()))));
        }
    }

    #[test]
    fn a_dialog_that_is_dropped_leaves_the_bus_and_answers_nothing() {
        let (mut desktop, _) = Desktop::open();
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
