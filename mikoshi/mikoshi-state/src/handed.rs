//! Files that the system handed the client from outside, dropped on its window or picked in the system's dialog, and those
//! of them that a person is still to look at before any is sent.
//!
//! A drop can be an accident, and a list of it that was cut short can name another real file (0013). So what is dropped is
//! [`Listed`] by its names in the upload dialog, and goes nowhere until the person says so.

use std::collections::{HashMap, HashSet};
use std::ffi::OsStr;
use std::path::{Path, PathBuf};

/// How many rows show of a list of files, and how many more each time a person asks for more: a frame costs by what shows.
pub const ROWS: usize = 100;
/// How many letters show at most of the name of something that isn't taken. No file system names a file in more, and what
/// a program writes as a name in a list can be as long as the list.
const LONGEST: usize = 255;
/// How many of those are kept until the person clears them. Of more there is a count.
const KEPT: usize = 100;

/// Files that the system handed over.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Handed {
    files: Vec<PathBuf>,
    refused: Vec<NotTaken>,
    was_picked: bool,
    /// Why nothing came, where that is for a person to know.
    no_files: Option<String>,
}

impl Handed {
    /// Files that were dropped, by where each is, and what came with them and isn't taken. One whose path isn't whole isn't
    /// taken either: it would be another file wherever the client runs next.
    pub fn dropped(files: Vec<PathBuf>, refused: Vec<NotTaken>) -> Self {
        let (files, partial): (Vec<_>, Vec<_>) = files.into_iter().partition(|it| it.has_root());
        let partial = partial.iter();
        let partial =
            partial.map(|it| NotTaken::new(&it.to_string_lossy(), "Its path isn't whole"));
        Self {
            files,
            refused: refused.into_iter().chain(partial).collect(),
            was_picked: false,
            no_files: None,
        }
    }

    /// Files that the person picked where the upload dialog asked for some, as [`dropped`](Self::dropped) has them. With
    /// none of either it says that they picked nothing, which ends that ask.
    pub fn picked(files: Vec<PathBuf>, refused: Vec<NotTaken>) -> Self {
        Self {
            was_picked: true,
            ..Self::dropped(files, refused)
        }
    }

    /// Nothing, for a reason that a person is to be told: picked in the system's dialog, which was the answer to the upload
    /// dialog's ask, or dropped.
    pub fn nothing(why: String, was_picked: bool) -> Self {
        Self {
            was_picked,
            no_files: Some(why),
            ..Self::dropped(Vec::new(), Vec::new())
        }
    }

    /// Why nothing came, where a person is to be told.
    pub(crate) fn no_files(&self) -> Option<&str> {
        self.no_files.as_deref()
    }

    /// Whether nothing came.
    pub(crate) fn is_empty(&self) -> bool {
        self.files.is_empty() && self.refused.is_empty()
    }

    /// Whether the person picked them where the upload dialog asked for some, or picked none.
    pub(crate) fn was_picked(&self) -> bool {
        self.was_picked
    }

    /// The files, what isn't taken, and whether they were picked.
    pub(crate) fn into_parts(self) -> (Vec<PathBuf>, Vec<NotTaken>, bool) {
        (self.files, self.refused, self.was_picked)
    }
}

/// Something that isn't taken.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NotTaken {
    name: String,
    why: String,
}

impl NotTaken {
    /// The entry `name`, as it was named, which isn't taken for this reason. Of a path only the last name is kept, as of a
    /// file's, and of a name longer than any file's its start and its end.
    pub fn new(name: &str, why: impl Into<String>) -> Self {
        let path = Path::new(name);
        let name = if path.has_root() {
            name_of(path)
        } else {
            shown(name)
        };
        Self {
            name: cut(name),
            why: why.into(),
        }
    }

    /// What it was called, [safe to show](shown).
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Why.
    pub fn why(&self) -> &str {
        &self.why
    }
}

/// Tells one listed file from the others, however many are taken away.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ListedId(u64);

/// One file that a person is to look at.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ListedFile {
    id: ListedId,
    path: PathBuf,
    name: String,
    /// The folder it is in, where another listed file is called the same.
    folder: Option<String>,
}

impl ListedFile {
    /// Its id.
    pub fn id(&self) -> ListedId {
        self.id
    }

    /// Its name, [safe to show](shown).
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The folder it is in, safe to show too, where another listed file is called the same.
    pub fn folder(&self) -> Option<&str> {
        self.folder.as_deref()
    }

    /// What tells it from every other listed file: its name, and its folder where that is needed.
    pub fn said(&self) -> String {
        named_in(&self.name, self.folder())
    }
}

/// The files that a person is to look at before they are sent, and what wasn't taken of all that came.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Listed {
    files: Vec<ListedFile>,
    /// What came last first.
    refused: Vec<NotTaken>,
    /// How many more there were than are kept.
    refused_more: usize,
    /// The number of the next one.
    next: u64,
}

impl Listed {
    /// The files, in the order they came.
    pub fn files(&self) -> &[ListedFile] {
        &self.files
    }

    /// Whether a file has been listed since the dialog opened, though it may be gone since.
    pub fn has_been_used(&self) -> bool {
        self.next > 0
    }

    /// Takes every file away.
    pub(crate) fn leave_all_out(&mut self) {
        self.files.clear();
    }

    /// What wasn't taken, what came last first, and how many more there were, until the person has cleared it.
    pub fn refused(&self) -> (&[NotTaken], usize) {
        (&self.refused, self.refused_more)
    }

    /// Where each file is.
    pub(crate) fn paths(&self) -> Vec<PathBuf> {
        self.files.iter().map(|it| it.path.clone()).collect()
    }

    /// Lists files that aren't listed yet, and returns how many those are.
    fn add(&mut self, files: Vec<PathBuf>) -> usize {
        let before = self.files.len();
        let mut known: HashSet<PathBuf> = self.paths().into_iter().collect();
        for path in files {
            if known.insert(path.clone()) {
                let id = ListedId(self.next);
                self.next += 1;
                let name = name_of(&path);
                let folder = None;
                self.files.push(ListedFile {
                    id,
                    path,
                    name,
                    folder,
                });
            }
        }
        self.tell_apart();
        self.files.len() - before
    }

    /// Lists what has come, and returns how many files are new to the list, and what a person is to be shown of it. What wasn't taken stands with what wasn't
    /// before, since a person may not have seen that yet.
    pub(crate) fn take(
        &mut self,
        files: Vec<PathBuf>,
        mut refused: Vec<NotTaken>,
    ) -> (usize, Came) {
        let is_refused = !refused.is_empty();
        self.refused.retain(|it| !refused.contains(it));
        refused.append(&mut self.refused);
        self.refused_more += refused.len().saturating_sub(KEPT);
        refused.truncate(KEPT);
        self.refused = refused;
        let count = self.add(files);
        let first = self.files.len() - count;
        let came = Came {
            is_nothing: false,
            is_refused,
            first: self.files.get(first).map(ListedFile::id),
        };
        (count, came)
    }

    /// Puts what wasn't taken away, which the person has seen.
    pub(crate) fn clear_refused(&mut self) {
        (self.refused, self.refused_more) = (Vec::new(), 0);
    }

    /// Has files that are called the same say which folder each is in.
    fn tell_apart(&mut self) {
        let folders = folders_apart(self.files.iter().map(|it| (it.name(), &*it.path)));
        for (file, folder) in self.files.iter_mut().zip(folders) {
            file.folder = folder;
        }
    }

    /// Whether a file is listed.
    pub(crate) fn has(&self, id: ListedId) -> bool {
        self.files.iter().any(|it| it.id == id)
    }

    /// Takes one away. It returns the one after it, or the last where that was the last.
    pub(crate) fn leave_out(&mut self, id: ListedId) -> Option<ListedId> {
        let at = self.files.iter().position(|it| it.id == id)?;
        self.files.remove(at);
        self.tell_apart();
        let next = self.files.get(at).or(self.files.last());
        next.map(ListedFile::id)
    }

    /// Takes away those that are sent now.
    pub(crate) fn sent(&mut self, files: &[PathBuf]) {
        let files: HashSet<&OsStr> = files.iter().map(|it| it.as_os_str()).collect();
        self.files.retain(|it| !files.contains(it.path.as_os_str()));
        self.tell_apart();
    }
}

/// What has just come to a list, for the UI to bring into view.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Came {
    /// Whether nothing came, and the dialog says why.
    pub is_nothing: bool,
    /// Whether something of it isn't taken.
    pub is_refused: bool,
    /// The first file that is new to the list, if one is.
    pub first: Option<ListedId>,
}

/// A name that is longer than any file's, by its start and its end, which has what kind of file it says it is.
fn cut(name: String) -> String {
    let count = name.chars().count();
    if count <= LONGEST {
        return name;
    }
    let side = LONGEST / 2;
    let start = name.chars().take(side);
    start
        .chain(['\u{2026}'])
        .chain(name.chars().skip(count - side))
        .collect()
}

/// The folder of each of these files, which come with their names, where one in another folder is called the same.
pub(crate) fn folders_apart<'a>(
    files: impl Iterator<Item = (&'a str, &'a Path)> + Clone,
) -> Vec<Option<String>> {
    let mut found: HashMap<&str, (Option<&Path>, bool)> = HashMap::new();
    for (name, path) in files.clone() {
        let folder = path.parent();
        let (first, has_several) = found.entry(name).or_insert((folder, false));
        *has_several |= *first != folder;
    }
    let folder = |(name, path): (&str, &'a Path)| {
        let folder = path.parent().filter(|_| found[name].1);
        folder.map(|it| shown(&it.to_string_lossy()))
    };
    files.map(folder).collect()
}

/// A file's name, with its folder where that is needed.
pub(crate) fn named_in(name: &str, folder: Option<&str>) -> String {
    match folder {
        Some(folder) => format!("{name} in {folder}"),
        None => name.to_owned(),
    }
}

/// What a file is called, [safe to show](shown).
pub fn name_of(path: &Path) -> String {
    let name = path.file_name().unwrap_or(path.as_os_str());
    shown(&name.to_string_lossy())
}

/// A name from outside as it can be shown: whole, with a mark in the place of each character that shows nothing itself and
/// changes how the rest shows, such as one that turns the direction of what follows, by which `cod.exe` can show as
/// `exe.doc`, or one that ends the line.
pub fn shown(name: &str) -> String {
    let is_hidden = |it: char| {
        it.is_control()
            || matches!(it, '\u{AD}' | '\u{61C}' | '\u{115F}' | '\u{1160}' | '\u{17B4}' | '\u{17B5}' | '\u{180E}'
                | '\u{200B}' | '\u{200E}' | '\u{200F}' | '\u{2028}'..='\u{202E}'
                | '\u{2060}'..='\u{206F}' | '\u{3164}' | '\u{FEFF}' | '\u{FFA0}' | '\u{FFF9}'..='\u{FFFB}'
                | '\u{E0000}'..='\u{E007F}')
    };
    let mark = |it| {
        if is_hidden(it) {
            char::REPLACEMENT_CHARACTER
        } else {
            it
        }
    };
    name.chars().map(mark).collect()
}
