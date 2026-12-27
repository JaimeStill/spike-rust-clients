//! Opening by the desktop's portal (`org.freedesktop.portal.OpenURI`). It takes an open file and not a path, asks the person
//! where it doesn't know which program, and does so from within a sandbox too.

use super::Answer;
use crate::portal::{self, Method, Settings, Trouble, ask};
use std::fs::File;
use std::os::fd::OwnedFd;
use std::path::Path;
use zbus::blocking::connection::Builder;
use zbus::zvariant::Fd;

pub use crate::portal::Asking;

/// Whether this system opens a file at all. A desktop without a portal is told how to have one as it is asked.
pub const IS_THERE: bool = true;

const OPEN: Method = Method {
    interface: "org.freedesktop.portal.OpenURI",
    name: "OpenFile",
    what: "open",
};

/// What a system without a portal lacks.
const INSTALL: &str = "This system can't hand a file to another program. To have that, install xdg-desktop-portal and \
                       the part of it for your desktop, such as xdg-desktop-portal-gtk.";

/// The session's bus, or the one at this address.
#[derive(Clone, Debug, Default)]
pub struct System(Option<String>);

impl System {
    pub fn over(address: &str) -> Self {
        Self(Some(address.to_owned()))
    }

    pub fn open(
        &self,
        _path: &Path,
        file: File,
        tell: impl FnOnce(Answer) + Send + 'static,
    ) -> Option<Asking> {
        let builder = self.0.as_deref().map(Builder::address);
        let builder = match builder.transpose() {
            Ok(builder) => builder,
            Err(why) => {
                tell(answered(Err(Trouble::Missing(why))));
                return None;
            }
        };
        // Over no window, by an empty name. It is opened for reading, which is all that the program is given by it.
        let arguments = |settings: Settings| ("", Fd::from(OwnedFd::from(file)), settings);
        let started = ask(builder, OPEN, arguments, |answer| tell(answered(answer)));
        started
            .inspect_err(|why| eprintln!("no thread to open a file: {why}"))
            .ok()
    }
}

fn answered(answer: Result<portal::Answer, Trouble>) -> Answer {
    match answer.map(|it| it.code) {
        Ok(0) => Answer::Opened,
        Ok(1) => Answer::Dismissed,
        Ok(_) => Answer::Failed("The desktop's portal couldn't open it.".to_owned()),
        Err(Trouble::Missing(why)) => {
            eprintln!("there is no portal to open a file: {why}");
            Answer::Unable(INSTALL.to_owned())
        }
        Err(Trouble::Broke(why)) => {
            eprintln!("the portal failed to open a file: {why}");
            Answer::Failed("The desktop's portal failed.".to_owned())
        }
        Err(Trouble::Failed(why)) => {
            // The reason alone, as each of the others is: who shows it says that nothing was opened.
            let mut letters = why.chars();
            let first = letters.next().into_iter().flat_map(char::to_uppercase);
            Answer::Failed(format!(
                "{}{}.",
                first.collect::<String>(),
                letters.as_str()
            ))
        }
    }
}
