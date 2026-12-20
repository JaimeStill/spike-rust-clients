//! Where each system wants a program's own files.

use std::ffi::{OsStr, OsString};
use std::path::PathBuf;

/// A program's folders for one person. None is made before something is written there.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Folders {
    /// What the person chose, which a backup keeps.
    pub settings: PathBuf,
    /// What the program was doing, which belongs to this machine.
    pub state: PathBuf,
    /// What can be fetched again. The system may empty it.
    pub cache: PathBuf,
}

/// A system, by where it keeps such files.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum System {
    /// macOS.
    Mac,
    /// Windows.
    Windows,
    /// Linux and the others that follow the XDG Base Directory Specification.
    Xdg,
}

impl System {
    /// Whether `path` leads to the same place from everywhere there. `Path::is_absolute` answers for the system
    /// that this runs on.
    fn is_absolute(self, path: &OsStr) -> bool {
        match (self, path.as_encoded_bytes()) {
            (Self::Windows, [drive, b':', b'\\' | b'/', ..]) => drive.is_ascii_alphabetic(),
            (Self::Windows, path) => path.starts_with(br"\\"),
            (_, path) => path.starts_with(b"/"),
        }
    }

    /// The one this program was built for, or `None` for one that hands each app its folders, as Android and
    /// iOS do. The shell makes [`Folders`] from what it is handed there.
    pub fn here() -> Option<Self> {
        if cfg!(any(target_os = "android", target_os = "ios")) {
            None
        } else if cfg!(target_os = "macos") {
            Some(Self::Mac)
        } else if cfg!(windows) {
            Some(Self::Windows)
        } else {
            Some(Self::Xdg)
        }
    }
}

impl Folders {
    /// Those of the program called `name`, for the person this process runs as. `None` when the system doesn't
    /// say where that person's files are.
    pub fn of(name: &str) -> Option<Self> {
        Self::on(System::here()?, name, |variable| std::env::var_os(variable))
    }

    /// Those on `system`, whose environment `variable` reads.
    pub fn on(
        system: System,
        name: &str,
        variable: impl Fn(&str) -> Option<OsString>,
    ) -> Option<Self> {
        // The specification has a relative path passed over, and one is no safer elsewhere.
        let path = |it: &str| {
            variable(it)
                .filter(|it| system.is_absolute(it))
                .map(PathBuf::from)
        };
        Some(match system {
            System::Mac => {
                let library = path("HOME")?.join("Library");
                let support = library.join("Application Support").join(name);
                Self {
                    state: support.join("State"),
                    settings: support,
                    cache: library.join("Caches").join(name),
                }
            }
            System::Windows => {
                let local = path("LOCALAPPDATA")?.join(name);
                Self {
                    settings: path("APPDATA")?.join(name),
                    state: local.join("State"),
                    cache: local.join("Cache"),
                }
            }
            System::Xdg => {
                let under =
                    |it: &str, usual: &str| path(it).or_else(|| Some(path("HOME")?.join(usual)));
                Self {
                    settings: under("XDG_CONFIG_HOME", ".config")?.join(name),
                    state: under("XDG_STATE_HOME", ".local/state")?.join(name),
                    cache: under("XDG_CACHE_HOME", ".cache")?.join(name),
                }
            }
        })
    }
}
