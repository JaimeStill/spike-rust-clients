//! [`Opener`]: hands a file to the program that a person's own system has for it.

use crate::kind::{Found, look};
use crate::mark::mark;
use std::fs::File;
use std::io::Seek as _;
use std::path::Path;

#[cfg(all(
    unix,
    not(any(target_os = "macos", target_os = "ios", target_os = "android"))
))]
#[path = "desktop.rs"]
mod system;
#[cfg(any(windows, target_os = "macos"))]
#[path = "native.rs"]
mod system;
#[cfg(any(target_os = "ios", target_os = "android"))]
#[path = "phone.rs"]
mod system;

/// What came of it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Answer {
    /// The system took the file for a program. Whether that showed it, no system says.
    Opened,
    /// Nothing was opened: the person closed the system's question of which program, or, on Linux, there is none for it.
    /// The portal gives both the same answer.
    Dismissed,
    /// The system has no program for it. macOS and Windows say so.
    NoProgram,
    /// It isn't of a [kind](crate::kind) that is opened, or isn't what its name says. The system wasn't asked.
    Refused,
    /// It is a document that says that it holds a macro, which its name doesn't. The system wasn't asked.
    Macro,
    /// This system hands no file to a program as it is, for this reason, which a person can read. Asking again changes nothing
    /// until they do something about it.
    Unable(String),
    /// It went wrong, for this reason, which a person can read. Another try may go well.
    Failed(String),
}

/// What waits for the answer. Dropped before that, it closes the system's question, where the system lets it, and tells
/// nothing.
#[derive(Debug)]
#[must_use = "dropped, it tells nothing"]
pub struct Opening {
    _held: Option<system::Asking>,
}

/// What opens a file on this system.
#[derive(Clone, Debug, Default)]
pub struct Opener {
    system: system::System,
}

impl Opener {
    /// The one that this system has. `None` where nothing hands a file to another program, as on a phone yet, so that nobody
    /// offers it there.
    pub fn here() -> Option<Self> {
        system::IS_THERE.then(Self::default)
    }

    /// One that asks the portal on the bus at this D-Bus address in the place of the session's, as a test does.
    #[cfg(all(
        unix,
        not(any(target_os = "macos", target_os = "ios", target_os = "android"))
    ))]
    pub fn over(address: &str) -> Self {
        Self {
            system: system::System::over(address),
        }
    }

    /// Hands over the file at `path`, whose content somebody else made and calls `media_type`. The file is looked into
    /// first, on this thread, so it isn't for a window's. `tell` is called once, on this thread or another, unless the
    /// [`Opening`] is dropped before.
    pub fn open(
        &self,
        path: &Path,
        media_type: &str,
        tell: impl FnOnce(Answer) + Send + 'static,
    ) -> Opening {
        let held = match checked(path, media_type) {
            Err(answer) => {
                tell(answer);
                None
            }
            Ok(file) => self.system.open(path, file, tell),
        };
        Opening { _held: held }
    }
}

/// The file, once it is known to be allowed and is marked.
fn checked(path: &Path, media_type: &str) -> Result<File, Answer> {
    let failed = |why: std::io::Error| Answer::Failed(format!("The file can't be read: {why}"));
    let mut file = File::open(path).map_err(failed)?;
    if !file.metadata().map_err(failed)?.is_file() {
        return Err(Answer::Refused);
    }
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    match look(&name, media_type, &file).map_err(failed)? {
        Found::Allowed => {}
        Found::Macro => return Err(Answer::Macro),
        Found::Other => return Err(Answer::Refused),
    }
    // The one who gets it reads from where this left it.
    file.rewind().map_err(failed)?;
    mark(path, &file).map_err(|why| {
        let what = "The file can't be marked as one from elsewhere, so it isn't opened";
        Answer::Failed(format!("{what}: {why}"))
    })?;
    Ok(file)
}
