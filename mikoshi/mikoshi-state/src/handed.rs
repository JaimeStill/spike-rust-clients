//! Files that the system handed the client from outside, dropped on its window or picked in the system's dialog, and those
//! of them that a person is still to look at before any is sent.
//!
//! A drop can be an accident, and a list of it that was cut short can name another real file (0013). So what is dropped is
//! [`Listed`] by its names in the upload dialog, and goes nowhere until the person says so.

use std::collections::HashSet;
use std::ffi::OsStr;
use std::path::{Path, PathBuf};

use mikoshi_domain::id::ContextId;

/// How many rows show of a list of files, and how many more each time a person asks for more: a frame costs by what shows.
pub const ROWS: usize = 100;

/// Files that the system handed over.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Handed {
    /// Where each is.
    pub files: Vec<PathBuf>,
    /// What came with them and isn't taken.
    pub refused: Vec<NotTaken>,
    /// The context that the person asked for them to be uploaded into, or none where they were dropped.
    pub picked_for: Option<ContextId>,
}

/// Something that isn't taken.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NotTaken {
    name: String,
    why: String,
}

impl NotTaken {
    /// The entry `name`, as it was named, which isn't taken for this reason. Of a path only the last name is kept, as of a
    /// file's.
    pub fn new(name: &str, why: impl Into<String>) -> Self {
        let path = Path::new(name);
        let name = if path.is_absolute() {
            name_of(path)
        } else {
            shown(name)
        };
        Self {
            name,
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
}

/// The files that a person is to look at before they are sent, and what wasn't taken of those that came last.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Listed {
    files: Vec<ListedFile>,
    refused: Vec<NotTaken>,
    /// The number of the next one.
    next: u64,
}

impl Listed {
    /// The files, in the order they came.
    pub fn files(&self) -> &[ListedFile] {
        &self.files
    }

    /// What wasn't taken of what came last.
    pub fn refused(&self) -> &[NotTaken] {
        &self.refused
    }

    /// Where each file is.
    pub(crate) fn paths(&self) -> Vec<PathBuf> {
        self.files.iter().map(|it| it.path.clone()).collect()
    }

    /// Lists files that aren't listed yet.
    pub(crate) fn add(&mut self, files: Vec<PathBuf>) {
        let mut known: HashSet<PathBuf> = self.paths().into_iter().collect();
        for path in files {
            if known.insert(path.clone()) {
                let id = ListedId(self.next);
                self.next += 1;
                let name = name_of(&path);
                self.files.push(ListedFile { id, path, name });
            }
        }
    }

    /// Says what wasn't taken of what has just come, in place of what was said before.
    pub(crate) fn refuse(&mut self, refused: Vec<NotTaken>) {
        self.refused = refused;
    }

    /// Whether a file is listed.
    pub(crate) fn has(&self, id: ListedId) -> bool {
        self.files.iter().any(|it| it.id == id)
    }

    /// Takes one away.
    pub(crate) fn leave_out(&mut self, id: ListedId) {
        self.files.retain(|it| it.id != id);
    }

    /// Takes away those that are sent now.
    pub(crate) fn sent(&mut self, files: &[PathBuf]) {
        let files: HashSet<&OsStr> = files.iter().map(|it| it.as_os_str()).collect();
        self.files.retain(|it| !files.contains(it.path.as_os_str()));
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
