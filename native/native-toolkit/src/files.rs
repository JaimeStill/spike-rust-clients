//! Files that a person hands the program from outside it: dropped on its window, or picked in the system's dialog.
//!
//! What came is a [`FileList`], which reads a list, bounds it and refuses by itself, whatever brought it. It names files
//! and opens none: a backend asks the disk what each path is, by [`FileList::refuse`], off the window's thread.

use crate::Point;
use std::fmt;
use std::path::{Path, PathBuf};
use std::time::Duration;
use url::Url;

/// What becomes of files from outside. [`Over`](Self::Over) stands until one of the others comes, which may take as long
/// after a drop as the list's source and the disk may, [`FileList::LONGEST`] each.
#[derive(Clone, Debug, PartialEq)]
pub enum Files {
    /// Files are over the window, or have moved there: at a place, where the system tells one.
    Over(Option<Point>),
    /// They went, and nothing was dropped.
    Left,
    /// They were dropped, or picked, which has no place.
    Came {
        /// Which, and what was refused of them.
        list: FileList,
        /// Where they were dropped, where the system tells it.
        at: Option<Point>,
    },
    /// None came of a drop or a pick, and why.
    None(NoFiles),
}

impl Files {
    /// Where they are, or were dropped, where the system tells it.
    pub fn at(&self) -> Option<Point> {
        match self {
            Self::Over(at) | Self::Came { at, .. } => *at,
            Self::Left | Self::None(_) => None,
        }
    }
}

/// Why no files came. It says so in plain words, for a person.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NoFiles {
    /// The person closed the dialog, or the program took its ask back.
    Cancelled,
    /// There is no dialog to pick in, with the system's own words. Asking again helps only once one is installed, and
    /// files can still be dropped.
    NoPicker(String),
    /// The dialog, or what was dropped, failed, with the system's own words.
    Failed(String),
    /// There were more than [`FileList::MOST_FILES`].
    TooMany,
    /// Their list was over [`FileList::MOST_BYTES`].
    TooLong,
    /// Their list ended within a line, so that the last name may be another file's.
    CutShort,
    /// Their list wasn't whole, or the disk hadn't said what they are, within [`FileList::LONGEST`].
    TooSlow,
    /// Their list named nothing.
    Empty,
}

impl fmt::Display for NoFiles {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Cancelled => f.write_str("Nothing was picked"),
            Self::NoPicker(why) => write!(f, "This system has no file dialog: {why}"),
            Self::Failed(why) => write!(f, "The files didn't come: {why}"),
            Self::TooMany => write!(f, "More than {} files at once", FileList::MOST_FILES),
            Self::TooLong => f.write_str("The list of files is too long"),
            Self::CutShort => f.write_str("The list of files was cut short"),
            Self::TooSlow => f.write_str("The files took too long to come"),
            Self::Empty => f.write_str("No files came"),
        }
    }
}

/// The files that came, and what was refused of what came with them. Each entry is one or the other, in the order they
/// came, and an entry that is refused costs the others nothing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileList {
    paths: Vec<PathBuf>,
    refused: Vec<Refused>,
}

/// An entry that isn't taken.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Refused {
    /// The entry, as it was named, with a mark for each byte that is no letter. It can be long, and hold anything.
    pub name: String,
    /// Why.
    pub why: Unfit,
}

/// Why an entry is refused. It says so in plain words, for a person.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unfit {
    /// It is elsewhere: on the web, or another machine's.
    NotLocal,
    /// It is no address of a file, or could be read as another file's than was meant.
    NoAddress,
    /// It is a folder.
    Folder,
    /// It is neither a file nor a folder, such as a pipe or a device, which reading may never end.
    NoFile,
    /// It isn't there.
    Gone,
    /// The system won't say what it is.
    Hidden,
}

impl fmt::Display for Unfit {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::NotLocal => "It isn't on this machine",
            Self::NoAddress => "Its name can't be read",
            Self::Folder => "It is a folder",
            Self::NoFile => "It isn't a file",
            Self::Gone => "It isn't there",
            Self::Hidden => "The system won't open it",
        })
    }
}

impl FileList {
    /// The most that a list may weigh.
    pub const MOST_BYTES: usize = 1 << 20;
    /// The most entries it may have, those that are refused too.
    pub const MOST_FILES: usize = 1000;
    /// The longest that its source may take to write it, and then the disk to say what its files are.
    pub const LONGEST: Duration = Duration::from_secs(5);

    /// Reads a list as `text/uri-list` has it (RFC 2483): an address a line, each line ended, and `#` before a comment.
    ///
    /// # Errors
    ///
    /// Where the whole list is refused: it is over a limit, names nothing, or its last line isn't ended. Nothing else tells
    /// a list whose source died while it wrote, and the last name may then be the start of another.
    pub fn read(list: &[u8]) -> Result<Self, NoFiles> {
        if list.len() > Self::MOST_BYTES {
            return Err(NoFiles::TooLong);
        }
        if list.last().is_some_and(|last| *last != b'\n') {
            return Err(NoFiles::CutShort);
        }
        let lines = list.split(|byte| *byte == b'\n');
        let lines = lines.map(|line| line.strip_suffix(b"\r").unwrap_or(line));
        Self::gather(
            lines
                .filter(|line| !line.is_empty() && line[0] != b'#')
                .map(address),
        )
    }

    /// Takes addresses that came one by one, as from a desktop's portal, each as a line of [`read`](Self::read).
    ///
    /// # Errors
    ///
    /// Where all are refused: they are over a limit, or there are none.
    pub fn from_addresses(addresses: &[String]) -> Result<Self, NoFiles> {
        if addresses.iter().map(String::len).sum::<usize>() > Self::MOST_BYTES {
            return Err(NoFiles::TooLong);
        }
        Self::gather(addresses.iter().map(|it| address(it.as_bytes())))
    }

    /// Takes the paths that a system gives as such.
    ///
    /// # Errors
    ///
    /// As [`from_addresses`](Self::from_addresses).
    pub fn from_paths(paths: impl IntoIterator<Item = PathBuf>) -> Result<Self, NoFiles> {
        let mut bytes = 0;
        let list = Self::gather(paths.into_iter().map(|path| {
            bytes += path.as_os_str().len();
            let is_whole = path.is_absolute() && !has_nul(&path);
            let name = || path.to_string_lossy().into_owned();
            is_whole.then_some(()).ok_or_else(|| Refused {
                name: name(),
                why: Unfit::NoAddress,
            })?;
            Ok(path)
        }))?;
        if bytes > Self::MOST_BYTES {
            return Err(NoFiles::TooLong);
        }
        Ok(list)
    }

    /// The one place that counts them.
    fn gather(entries: impl Iterator<Item = Result<PathBuf, Refused>>) -> Result<Self, NoFiles> {
        let (mut paths, mut refused) = (Vec::new(), Vec::new());
        for (index, entry) in entries.enumerate() {
            if index == Self::MOST_FILES {
                return Err(NoFiles::TooMany);
            }
            match entry {
                Ok(path) => paths.push(path),
                Err(entry) => refused.push(entry),
            }
        }
        if paths.is_empty() && refused.is_empty() {
            return Err(NoFiles::Empty);
        }
        Ok(Self { paths, refused })
    }

    /// Refuses each path for which `look` says why, as the disk has it.
    #[must_use]
    pub fn refuse(mut self, mut look: impl FnMut(&Path) -> Option<Unfit>) -> Self {
        self.paths.retain(|path| {
            let Some(why) = look(path) else { return true };
            let name = path.to_string_lossy().into_owned();
            self.refused.push(Refused { name, why });
            false
        });
        self
    }

    /// The files.
    pub fn paths(&self) -> &[PathBuf] {
        &self.paths
    }

    /// What isn't taken.
    pub fn refused(&self) -> &[Refused] {
        &self.refused
    }
}

fn has_nul(path: &Path) -> bool {
    path.as_os_str().as_encoded_bytes().contains(&0)
}

/// Reads the address of a file on this machine (RFC 8089), by the WHATWG's URL standard. What that standard mends in
/// silence is refused, since a name that is mended is another file's: letters that its writer had to escape, such as `?`
/// and `\`, spaces around it, and a path that starts nowhere.
fn address(line: &[u8]) -> Result<PathBuf, Refused> {
    let refuse = |why| {
        let name = String::from_utf8_lossy(line).into_owned();
        Err(Refused { name, why })
    };
    let Ok(text) = std::str::from_utf8(line) else {
        return refuse(Unfit::NoAddress);
    };
    let is_mended = |letter: char| letter.is_control() || letter == '\\';
    if text.contains(is_mended) || text.trim_matches(' ') != text {
        return refuse(Unfit::NoAddress);
    }
    let Ok(url) = Url::parse(text) else {
        return refuse(Unfit::NoAddress);
    };
    if url.scheme() != "file" || url.host().is_some() {
        return refuse(Unfit::NotLocal);
    }
    let is_rooted = text.as_bytes().get("file:".len()) == Some(&b'/');
    if !is_rooted || url.query().is_some() || url.fragment().is_some() {
        return refuse(Unfit::NoAddress);
    }
    match url.to_file_path() {
        Ok(path) if !has_nul(&path) => Ok(path),
        _ => refuse(Unfit::NoAddress),
    }
}
