//! Where each system wants a program's own files.

use std::ffi::{OsStr, OsString};
use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};

use crate::file::read_all;

/// The longest `user-dirs.dirs` that is read: a desktop writes eight lines there. It is read before there is a window.
const DIRS: usize = 64 << 10;

/// A program's folders for one person. None is made before something is written there.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Folders {
    /// What the person chose, which a backup keeps.
    pub settings: PathBuf,
    /// What the program was doing, which belongs to this machine.
    pub state: PathBuf,
    /// What can be fetched again. The system may empty it.
    pub cache: PathBuf,
    /// What the person adds to the program, such as their own palettes, which a backup keeps.
    pub data: PathBuf,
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
                    data: support.clone(),
                    settings: support,
                    cache: library.join("Caches").join(name),
                }
            }
            System::Windows => {
                let local = path("LOCALAPPDATA")?.join(name);
                Self {
                    settings: path("APPDATA")?.join(name),
                    data: path("APPDATA")?.join(name),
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
                    data: under("XDG_DATA_HOME", ".local/share")?.join(name),
                }
            }
        })
    }
}

/// Where a browser puts what a person downloads: the folder `Downloads` of theirs, or on Linux and its kin the one that
/// their `user-dirs.dirs` names, as the desktop's settings write it. It may not be there.
pub fn downloads() -> Option<PathBuf> {
    downloads_on(
        System::here()?,
        |variable| std::env::var_os(variable),
        |path| File::open(path).ok(),
    )
}

/// That folder on `system`, whose environment `variable` reads, and whose files `open` opens. One that names it in a file
/// longer than a desktop writes is as one that names none.
pub fn downloads_on<R: Read>(
    system: System,
    variable: impl Fn(&str) -> Option<OsString>,
    open: impl Fn(&Path) -> Option<R>,
) -> Option<PathBuf> {
    let path = |it: &str| {
        variable(it)
            .filter(|it| system.is_absolute(it))
            .map(PathBuf::from)
    };
    let home = path(if system == System::Windows {
        "USERPROFILE"
    } else {
        "HOME"
    })?;
    let named = || {
        let settings = path("XDG_CONFIG_HOME").unwrap_or_else(|| home.join(".config"));
        let dirs = open(&settings.join("user-dirs.dirs"))?;
        let dirs = String::from_utf8(read_all(dirs, DIRS).ok()??).ok()?;
        // A line is XDG_DOWNLOAD_DIR="$HOME/yyy" or ="/yyy", and nothing else is allowed.
        let line = dirs
            .lines()
            .find_map(|it| it.trim().strip_prefix("XDG_DOWNLOAD_DIR="))?;
        let named = line.trim().strip_prefix('"')?.strip_suffix('"')?;
        match named.strip_prefix("$HOME") {
            Some("" | "/") => None,
            Some(below) => Some(home.join(below.strip_prefix('/')?)),
            None => Some(PathBuf::from(named)).filter(|it| system.is_absolute(it.as_os_str())),
        }
    };
    let named = (system == System::Xdg).then(named).flatten();
    Some(named.unwrap_or_else(|| home.join("Downloads")))
}

/// The folders the system keeps every person's data in, for the program called `name`, lowest
/// precedence first: on Linux and its kin, each of `$XDG_DATA_DIRS` (by default
/// `/usr/local/share` and `/usr/share`), read from the last to the first, since the first
/// comes first. Other systems have none that a program shares.
pub fn system_data(name: &str) -> Vec<PathBuf> {
    if System::here() != Some(System::Xdg) {
        return Vec::new();
    }
    let dirs = std::env::var_os("XDG_DATA_DIRS")
        .filter(|it| !it.is_empty())
        .unwrap_or_else(|| OsString::from("/usr/local/share:/usr/share"));
    let mut dirs: Vec<PathBuf> = std::env::split_paths(&dirs)
        .filter(|it| System::Xdg.is_absolute(it.as_os_str()))
        .map(|it| it.join(name))
        .collect();
    dirs.reverse();
    dirs
}
