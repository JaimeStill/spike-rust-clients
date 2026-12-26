//! What the upload dialog holds beside its tree: the files that wait for the person's word, whether they were asked for
//! some, how much shows of its lists, and the ways down to the contexts it names.

use std::collections::BTreeMap;

use mikoshi_domain::contexts::Path;
use mikoshi_domain::error::Error;
use mikoshi_domain::id::ContextId;

use crate::handed::{Listed, ListedFile, ListedId, ROWS};
use crate::uploads::{Upload, UploadId};

/// What the upload dialog holds beside its tree.
#[derive(Debug, Clone, PartialEq)]
pub struct Adding {
    listed: Listed,
    /// Whether the person was asked for files for the chosen context, and hasn't answered yet: what they pick goes there at
    /// once.
    is_asking: bool,
    /// Why the last ask, or the last drop, brought no files.
    no_files: Option<String>,
    /// The ways down to the contexts it names, as each was read since it opened.
    ways: BTreeMap<ContextId, Result<Path, Error>>,
    /// How many of the listed files show at the most.
    files_shown: usize,
    /// How many of the uploads do.
    uploads_shown: usize,
}

impl Default for Adding {
    fn default() -> Self {
        Self {
            listed: Listed::default(),
            is_asking: false,
            no_files: None,
            ways: BTreeMap::new(),
            files_shown: ROWS,
            uploads_shown: ROWS,
        }
    }
}

/// What shows of the two lists of the upload dialog. A frame costs by it.
#[derive(Debug, Default)]
pub struct FileRows<'a> {
    /// The files that wait for the person's word, from the first.
    pub files: &'a [ListedFile],
    /// How many of them don't show, after those.
    pub files_left: usize,
    /// The last of them, where it isn't among those. It always shows: a list that was cut short can name another file than
    /// was meant, and it is the last that does (0013).
    pub last: Option<&'a ListedFile>,
    /// The uploads: those that failed, which wait for the person, then those that aren't over, and then the others. Of each
    /// kind the one that was asked for last stands first, where a person sees what they have just begun.
    pub uploads: Vec<&'a Upload>,
    /// How many of them don't show.
    pub uploads_left: usize,
}

impl Adding {
    /// The files that wait for the person's word.
    pub fn listed(&self) -> &Listed {
        &self.listed
    }

    pub(crate) fn listed_mut(&mut self) -> &mut Listed {
        &mut self.listed
    }

    /// Whether the person was asked for files, and what they pick goes to the chosen context at once.
    pub(crate) fn is_asking(&self) -> bool {
        self.is_asking
    }

    /// Notes that the person is asked for files for the chosen context.
    pub(crate) fn ask(&mut self) {
        self.is_asking = true;
        self.no_files = None;
    }

    /// Ends the ask, by its answer, whatever that is, or since another context is chosen. It returns whether there was one.
    pub(crate) fn end_ask(&mut self) -> bool {
        std::mem::take(&mut self.is_asking)
    }

    /// Why the last ask for files, or the last drop, brought none, until another does or is made.
    pub fn no_files(&self) -> Option<&str> {
        self.no_files.as_deref()
    }

    /// Notes what came: nothing, for this reason, or something.
    pub(crate) fn came(&mut self, no_files: Option<String>) {
        self.no_files = no_files;
    }

    /// The way down to a context, once it was read for this dialog, or why it couldn't be.
    pub(crate) fn way(&self, id: ContextId) -> Option<&Result<Path, Error>> {
        self.ways.get(&id)
    }

    pub(crate) fn take_way(&mut self, id: ContextId, way: Result<Path, Error>) {
        self.ways.insert(id, way);
    }

    /// Has a way read again, where it is wanted still.
    pub(crate) fn forget_way(&mut self, id: ContextId) {
        self.ways.remove(&id);
    }

    /// The contexts whose ways were read that `changed` may be on, which are all of them where that isn't known.
    pub(crate) fn ways_on(&self, changed: Option<ContextId>) -> impl Iterator<Item = ContextId> {
        let on = self
            .ways
            .iter()
            .filter(move |(_, way)| match (way, changed) {
                (Ok(way), Some(changed)) => way.passes(changed),
                _ => true,
            });
        on.map(|(id, _)| *id)
    }

    /// What shows of the listed files, and of these uploads.
    pub(crate) fn rows<'a>(&'a self, uploads: &'a [Upload]) -> FileRows<'a> {
        let all = self.listed.files();
        // Where only the last is left, it shows as itself.
        let count = match all.len() {
            count if count <= self.files_shown + 1 => count,
            _ => self.files_shown,
        };
        let (files, rest) = all.split_at(count);
        let last = rest.last();
        let of = |is_it: fn(&Upload) -> bool| uploads.iter().rev().filter(move |it| is_it(it));
        let shown = of(Upload::has_failed)
            .chain(of(|it| !it.has_failed() && !it.is_over()))
            .chain(of(|it| !it.has_failed() && it.is_over()));
        let shown: Vec<&Upload> = shown.take(self.uploads_shown).collect();
        FileRows {
            files,
            files_left: rest.len() - usize::from(last.is_some()),
            last,
            uploads_left: uploads.len() - shown.len(),
            uploads: shown,
        }
    }

    /// Shows more of the listed files, and returns the first of them.
    pub(crate) fn show_more_files(&mut self) -> Option<ListedId> {
        let first = self.listed.files().get(self.files_shown);
        self.files_shown += ROWS;
        first.map(ListedFile::id)
    }

    /// Shows more of these uploads, and returns the first of them.
    pub(crate) fn show_more_uploads(&mut self, uploads: &[Upload]) -> Option<UploadId> {
        let before = self.uploads_shown;
        self.uploads_shown += ROWS;
        self.rows(uploads).uploads.get(before).map(|it| it.id())
    }
}
