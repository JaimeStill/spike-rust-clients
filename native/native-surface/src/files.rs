//! Files that a person hands the program from outside it: dropped on its window, or picked in the system's dialog.
//!
//! What came is a [`FileList`], which bounds it and holds to whole paths, whatever brought it. How each system writes its
//! list is its provider's to know, in the backend. It names files and opens none: a backend asks the disk what each path is, by [`FileList::refuse`], off the window's thread.

use crate::Point;
use std::fmt;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// What becomes of files from outside. [`Over`](Self::Over) stands until one of the others comes, which may take as long
/// after a drop as the list's source and the disk may, [`FileList::LONGEST`] each.
#[derive(Clone, Debug, PartialEq)]
pub enum Files {
    /// Files are over the window, or have moved there: at a place, where the system tells one.
    Over(Option<Point>),
    /// They went, and nothing was dropped.
    Left,
    /// They were dropped.
    Dropped {
        /// Which, and what was refused of them, or why none came.
        files: Result<FileList, NoFiles>,
        /// Where, where the system tells it.
        at: Option<Point>,
    },
    /// The answer to an ask for them ([`Backend::pick`](crate::Backend::pick)), which each has once.
    Picked(Result<FileList, NoFiles>),
    /// The answer to an ask for a place to save a file, which each has once: the file's whole path, by the name that the person
    /// gave it. A file may be there already, which most systems ask the person about.
    Placed(Result<PathBuf, NoFiles>),
}

impl Files {
    /// Where they are, or were dropped, where the system tells it.
    pub fn at(&self) -> Option<Point> {
        match self {
            Self::Over(at) | Self::Dropped { at, .. } => *at,
            Self::Left | Self::Picked(_) | Self::Placed(_) => None,
        }
    }
}

/// Why no files came. It says so in plain words, for a person.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NoFiles {
    /// The person closed the dialog.
    Cancelled,
    /// The program took its ask back, so this is no answer to an ask it has made since.
    TakenBack,
    /// There is no dialog to pick in, with what would bring one, for a person. Asking again helps only once one is
    /// installed, and files can still be dropped. The system's own words are for whoever looks into it, so a provider
    /// writes them to the program's log.
    NoPicker(String),
    /// The dialog, or what was dropped, failed: how, for a person.
    Failed(String),
    /// There were more than [`FileList::MOST_FILES`].
    TooMany,
    /// Their list was over [`FileList::MOST_BYTES`].
    TooLong,
    /// Their list wasn't whole, or the disk hadn't said what they are, within [`FileList::LONGEST`].
    TooSlow,
    /// Their list named nothing.
    Empty,
}

impl fmt::Display for NoFiles {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Cancelled => f.write_str("Nothing was picked"),
            Self::TakenBack => f.write_str("They are asked for no more"),
            Self::NoPicker(remedy) => write!(f, "This system has no dialog for files. {remedy}"),
            Self::Failed(why) => write!(f, "The files didn't come: {why}"),
            Self::TooMany => write!(f, "More than {} files at once", FileList::MOST_FILES),
            Self::TooLong => f.write_str("The list of files is too long"),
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
    /// The most that a list may weigh, as a system writes it and as it is gathered.
    pub const MOST_BYTES: usize = 1 << 20;
    /// The most entries it may have, those that are refused too.
    pub const MOST_FILES: usize = 1000;
    /// The longest that its source may take to write it, and then the disk to say what its files are.
    pub const LONGEST: Duration = Duration::from_secs(5);

    /// Gathers what a system gives, each entry a path or refused already by the backend that reads it. A path is whole:
    /// one that starts nowhere, or has a NUL in it, which would end its name early, is refused here, whoever gives it.
    /// It takes no more entries than it may hold and one, so what makes them need not know the limits.
    ///
    /// # Errors
    ///
    /// Where all are refused: they are over a limit, or there are none.
    pub fn new(
        entries: impl IntoIterator<Item = Result<PathBuf, Refused>>,
    ) -> Result<Self, NoFiles> {
        let (mut paths, mut refused) = (Vec::new(), Vec::new());
        let mut bytes = 0;
        for (index, entry) in entries.into_iter().enumerate() {
            if index == Self::MOST_FILES {
                return Err(NoFiles::TooMany);
            }
            bytes += match &entry {
                Ok(path) => path.as_os_str().len(),
                Err(entry) => entry.name.len(),
            };
            if bytes > Self::MOST_BYTES {
                return Err(NoFiles::TooLong);
            }
            match entry {
                Ok(path) if path.is_absolute() && !has_nul(&path) => paths.push(path),
                Ok(path) => refused.push(Refused {
                    name: path.to_string_lossy().into_owned(),
                    why: Unfit::NoAddress,
                }),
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
