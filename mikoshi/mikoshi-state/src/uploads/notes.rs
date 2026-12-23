//! What is on disk of the uploads, so that the next client can go on with those that aren't over.

use std::collections::{BTreeMap, BTreeSet};

use mikoshi_domain::error::Error;

use super::UploadId;
use crate::disk::Noted;
use crate::kit::turns::Turns;
use crate::request::{Pace, Request, Wait};

/// How many notes are written at once.
const WRITES: usize = 8;

/// What is on disk, and on its way there. With thousands of uploads, only those that something changed on are looked
/// at.
#[derive(Debug, Clone, Default, PartialEq)]
pub(super) struct Notes {
    /// What is there.
    kept: BTreeMap<UploadId, Noted>,
    /// What is being written, with its turn: one write for each upload, since two could end in either order.
    writing: Vec<(UploadId, u64, Option<Noted>)>,
    /// Those whose note may be behind. The first come first, as they do in being sent, which waits for it.
    behind: BTreeSet<UploadId>,
    /// Whether it was told that one couldn't be written, which is told once.
    has_told: bool,
}

impl Notes {
    /// Takes what is there of one, as it was found.
    pub(super) fn found(&mut self, id: UploadId, noted: Noted) {
        self.kept.insert(id, noted);
    }

    /// Takes in that something changed on one, or that it is gone.
    pub(super) fn mark(&mut self, id: UploadId) {
        self.behind.insert(id);
    }

    /// Has what is on disk follow what is `wanted` there, as far as there is room for another write.
    pub(super) fn follow(&mut self, wanted: impl Fn(UploadId) -> Option<Noted>, turns: &mut Turns) {
        while self.writing.len() < WRITES
            && let Some(id) = self.behind.pop_first()
        {
            // It is looked at again once that is written.
            if self.writing.iter().any(|(busy, ..)| *busy == id) {
                continue;
            }
            let wanted = wanted(id);
            if self.kept.get(&id) != wanted.as_ref() {
                self.writing.push((id, turns.take(), wanted));
            }
        }
    }

    /// The writes under way.
    pub(super) fn writes(&self) -> impl Iterator<Item = Wait> {
        let writing = self.writing.iter().cloned();
        writing.map(|(id, turn, noted)| Wait {
            turn,
            request: Request::Note(id, noted.map(Box::new)),
            pace: Pace::Now,
        })
    }

    /// Takes the end of a write. One that failed isn't tried again by itself, and what comes next of the same upload is
    /// written. It returns what to tell a person.
    pub(super) fn written(&mut self, id: UploadId, written: Result<(), Error>) -> Option<String> {
        let mut writing = self.writing.iter();
        if let Some(place) = writing.position(|(busy, ..)| *busy == id) {
            let (id, _, noted) = self.writing.remove(place);
            match noted {
                Some(noted) => _ = self.kept.insert(id, noted),
                None => _ = self.kept.remove(&id),
            }
            self.behind.insert(id);
        }
        let error = written.err()?;
        let is_news = !std::mem::replace(&mut self.has_told, true);
        is_news.then(|| format!("Uploads won't go on after a restart: {error}."))
    }
}
