//! The desktop's own dialog to pick files, or a place to save one, by its portal (`org.freedesktop.portal.FileChooser`), which `native-open` asks.
//! `rfd` does the same and can't close the dialog, doesn't say that there is no portal, and waits for ever for one that is
//! gone (decision 0013).

use super::uri_list;
use crate::activation;
use crate::window::Handles;
use native_open::portal::{self, Answer, Asking, Method, Trouble};
use native_surface::{Dialog, FileList, NoFiles};
use zbus::blocking::connection::Builder;
use zbus::zvariant::Value;

/// What opens the dialog.
const PICK: Method = Method {
    interface: "org.freedesktop.portal.FileChooser",
    name: "OpenFile",
    what: "pick",
};

/// The same for a place to save a file.
const PLACE: Method = Method {
    name: "SaveFile",
    what: "place",
    ..PICK
};

/// What a system without a dialog lacks.
const INSTALL: &str = "To have one, install xdg-desktop-portal and the part of it for your desktop, such as \
                       xdg-desktop-portal-gtk";

/// Opens dialogs for one window. Dropped, it closes the one that is open.
#[derive(Default)]
pub struct Picker {
    open: Option<Asking>,
    /// The window's name for other programs, asked for once.
    name: Option<String>,
}

impl Picker {
    /// Opens this one, in the place of one that is open. The window of `handles` is the one it stands over, where
    /// it has some.
    pub fn open(
        &mut self,
        dialog: &Dialog,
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
        match open_on(None, dialog, name, tell.clone()) {
            Ok(open) => self.open = Some(open),
            Err(why) => tell(Err(why)),
        }
    }

    /// Closes the one that is open.
    pub fn close(&mut self) {
        self.open = None;
    }
}

/// Opens this one over the window of this name, `parent`, where it isn't empty, on `builder`'s connection or the
/// session bus's. `tell` is called once, on another thread, unless the [`Asking`] is dropped before, which closes the
/// dialog.
fn open_on(
    builder: Option<Builder<'static>>,
    dialog: &Dialog,
    parent: String,
    tell: impl FnOnce(Result<FileList, NoFiles>) + Send + 'static,
) -> Result<Asking, NoFiles> {
    let Dialog { title, place } = dialog.clone();
    let method = if place.is_some() { PLACE } else { PICK };
    let arguments = move |mut settings: portal::Settings| {
        match place {
            Some(name) => settings.insert("current_name", Value::from(name)),
            None => settings.insert("multiple", Value::from(true)),
        };
        (parent, title, settings)
    };
    let tell = move |answer: Result<Answer, Trouble>| {
        tell(answer.map_err(why).and_then(picked));
    };
    portal::ask(builder, method, arguments, tell).map_err(|why| NoFiles::Failed(why.to_string()))
}

/// What came of a dialog that ended.
fn picked(Answer { code, mut results }: Answer) -> Result<FileList, NoFiles> {
    // 1 is Cancel, and 2 "ended in some other way", which GTK's dialog says where its window was closed.
    if code != 0 {
        return Err(NoFiles::Cancelled);
    }
    let picked = results.remove("uris");
    let picked = picked.and_then(|it| Vec::<String>::try_from(it).ok());
    let picked = picked.unwrap_or_default();
    FileList::new(picked.iter().map(|it| uri_list::path_of(it.as_bytes())))
}

fn why(trouble: Trouble) -> NoFiles {
    match trouble {
        Trouble::Missing(why) => {
            eprintln!("there is no file dialog: {why}");
            NoFiles::NoPicker(INSTALL.to_owned())
        }
        Trouble::Broke(why) => {
            eprintln!("the file dialog failed: {why}");
            NoFiles::Failed("the desktop's portal failed".to_owned())
        }
        Trouble::Failed(why) => NoFiles::Failed(why),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use native_open::portal::{BUS, DESKTOP, PATH, REQUEST};
    use std::collections::HashMap;
    use std::os::unix::net::UnixStream;
    use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
    use std::thread;
    use std::time::Duration;
    use zbus::Message;
    use zbus::blocking::{Connection, MessageIterator};
    use zbus::zvariant::{OwnedObjectPath, OwnedValue};

    /// Far longer than the stand-in takes.
    const BOUND: Duration = Duration::from_secs(10);
    /// The portal's own name, and that of another program on the same bus.
    const PORTAL: &str = ":1.5";
    const OTHER: &str = ":1.66";

    /// What the portal was asked for: the window's name, the title, whether for several, and the request's name.
    type Asked = (String, String, bool, String);
    /// And for a place: the window's name, the title, the name that is suggested, and the request's name.
    type Placed = (String, String, Option<String>, String);

    /// A desktop's portal, which says what it is asked for.
    struct Chooser {
        asked: Sender<Asked>,
        placed: Sender<Placed>,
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

        fn save_file(
            &self,
            parent: String,
            title: String,
            options: HashMap<String, OwnedValue>,
        ) -> OwnedObjectPath {
            let name = options.get("current_name");
            let name = name.and_then(|it| it.downcast_ref::<String>().ok());
            let token = options["handle_token"].downcast_ref::<String>().unwrap();
            let request = format!("{PATH}/request/none/{token}");
            _ = self.placed.send((parent, title, name, request.clone()));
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
        dialog: Option<Asking>,
        asked: Receiver<Asked>,
        placed: Receiver<Placed>,
        told: Receiver<Result<FileList, NoFiles>>,
    }

    impl Desktop {
        fn new(bus: Bus, has_chooser: bool, named: Option<&'static str>) -> Self {
            Self::with(bus, has_chooser, named, &Dialog::files("Add files"))
        }

        fn with(bus: Bus, has_chooser: bool, named: Option<&'static str>, dialog: &Dialog) -> Self {
            let (here, there) = UnixStream::pair().unwrap();
            let (ask, asked) = mpsc::channel();
            let (place, placed) = mpsc::channel();
            let served = thread::spawn(move || {
                let builder = Builder::async_io_unix_stream(there).server(zbus::Guid::generate());
                let builder = builder.unwrap().p2p();
                let mut builder = builder.serve_at("/org/freedesktop/DBus", bus).unwrap();
                if has_chooser {
                    let chooser = Chooser {
                        asked: ask,
                        placed: place,
                        named,
                    };
                    builder = builder.serve_at(PATH, chooser).unwrap();
                }
                builder.build().unwrap()
            });
            let (tell, told) = mpsc::channel();
            let builder = Builder::async_io_unix_stream(here).p2p();
            let tell = move |it| _ = tell.send(it);
            let dialog = open_on(Some(builder), dialog, "wayland:own".to_owned(), tell);
            Self {
                bus: served.join().unwrap(),
                dialog: Some(dialog.unwrap()),
                asked,
                placed,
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

    /// The name is suggested, and what comes is where the person would have it, though nothing is there yet.
    #[test]
    fn a_place_to_save_is_asked_for_with_the_name_that_is_suggested() {
        for (code, uris) in [(0, &["file:///home/ada/a%20plan.pdf"][..]), (1, &[])] {
            let bus = Bus {
                has_portal: true,
                runs: true,
            };
            let dialog = Dialog::place("Save it", "plan.pdf");
            let desktop = Desktop::with(bus, true, None, &dialog);
            let (parent, title, name, request) = desktop.placed.recv_timeout(BOUND).unwrap();
            assert_eq!(
                (&*parent, &*title, name.as_deref()),
                ("wayland:own", "Save it", Some("plan.pdf"))
            );
            desktop.respond(PORTAL, &request, code, uris);
            let told = desktop.told().unwrap().map(|it| it.paths().to_vec());
            let is = if code == 0 {
                Ok(vec!["/home/ada/a plan.pdf".into()])
            } else {
                Err(NoFiles::Cancelled)
            };
            assert_eq!(told, is);
        }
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
