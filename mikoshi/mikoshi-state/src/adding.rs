//! What the upload dialog holds beside its tree: the files that wait for the person's word, whether they were asked for
//! some, and how much shows of its lists.

use crate::handed::{Listed, ListedFile, ROWS};
use crate::uploads::{Stage, Upload};

/// What the upload dialog holds beside its tree.
#[derive(Debug, Clone, PartialEq)]
pub struct Adding {
    listed: Listed,
    /// Whether the person was asked for files for the chosen context, and hasn't answered yet: what they pick goes there at
    /// once.
    is_asking: bool,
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
    /// The uploads, those that failed first, which wait for the person, and else in the order they were asked for.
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
    }

    /// Ends the ask, by its answer, whatever that is, or since another context is chosen. It returns whether there was one.
    pub(crate) fn end_ask(&mut self) -> bool {
        std::mem::take(&mut self.is_asking)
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
        let has_failed = |it: &&Upload| matches!(it.stage(), Stage::Failed(_));
        let (failed, others): (Vec<_>, Vec<_>) = uploads.iter().partition(has_failed);
        let shown = failed.into_iter().chain(others).take(self.uploads_shown);
        let shown: Vec<&Upload> = shown.collect();
        FileRows {
            files,
            files_left: rest.len() - usize::from(last.is_some()),
            last,
            uploads_left: uploads.len() - shown.len(),
            uploads: shown,
        }
    }

    pub(crate) fn show_more_files(&mut self) {
        self.files_shown += ROWS;
    }

    pub(crate) fn show_more_uploads(&mut self) {
        self.uploads_shown += ROWS;
    }
}
