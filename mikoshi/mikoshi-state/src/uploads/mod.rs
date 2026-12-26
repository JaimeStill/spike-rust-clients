//! Files on their way into contexts: several at once, each on its own, whatever else is open or sent. A closed module
//! of the state.
//!
//! One is no [`Change`](crate::command::Change), since it can take hours. It is listened to like an answer, and how far
//! it is comes through a [`Slot`](crate::kit::streams::Slot), so a window that is hidden holds nothing back. Letting go
//! of it pauses it, and what it reached is noted on disk each time that changes.
//!
//! # What it owns, derives, and keeps (C14)
//!
//! It owns the uploads since the client opened and those found unfinished, how each stands, and what is noted of them
//! on disk. Nothing outside it writes them. It is handed the turn that each piece of work is asked in, which the state
//! that holds it counts for all that it asks, and whether the client only reads.
//!
//! # Its interface (C15)
//!
//! - **Queries:** `Model::all` and `Model::get`.
//! - **Commands:** `add`, `pause`, `go_on`, `cancel`, and `clear`, where the last four have a check each, which is
//!   asked first. `Model::settle` comes after any of them and after what is heard: it begins what there is room for.
//! - **Requests:** what `Model::listens` and `Model::writes` give, whose answers go to `Model::hear` and
//!   `Model::note_written`.
//! - **Events:** each operation returns what the state that holds it has to do.

mod notes;
mod upload;

pub use upload::{Stage, Upload, UploadId};

use std::collections::HashSet;
use std::ffi::OsStr;
use std::path::{Path, PathBuf};

use mikoshi_domain::error::Error;
use mikoshi_domain::id::{ContextId, ItemId};
use mikoshi_domain::uploads::{Cancelled, Order, Placed, Reached, Sent};
use native_core::error::Error as ServiceError;

use crate::command::Refusal;
use crate::disk::Noted;
use crate::handed::folders_apart;
use crate::kit::turns::Turns;
use crate::request::{Heard, Listen, Wait};
use notes::Notes;

/// How many are sent at once. More would only share the same line.
const AT_ONCE: usize = 3;

/// What became of an upload, for the state that holds them.
#[must_use]
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Event {
    /// A person is to be told this.
    Told(String),
    /// It goes on, is given up, or is taken off the list, so what was said of its failure holds no more.
    Resumed(UploadId),
    /// It stopped.
    Failed {
        /// This one.
        id: UploadId,
        /// Why, as a person is told.
        text: String,
    },
    /// It is in its context.
    Placed {
        /// This one.
        context: ContextId,
        /// What a person is told.
        text: String,
    },
}

/// The uploads, and their way to the disk.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Model {
    /// In the order of their ids, which is the order they were asked for.
    uploads: Vec<Upload>,
    /// The number of the next one.
    next: u64,
    notes: Notes,
}

/// What shows.
impl Model {
    /// The uploads since the client opened, and those it found unfinished, in the order they were asked for.
    pub(crate) fn all(&self) -> &[Upload] {
        &self.uploads
    }

    /// One of them.
    pub(crate) fn get(&self, id: UploadId) -> Option<&Upload> {
        self.uploads.get(place(&self.uploads, id)?)
    }

    /// One of them, to change it, after which its note may be behind.
    fn get_mut(&mut self, id: UploadId) -> Option<&mut Upload> {
        let place = place(&self.uploads, id)?;
        self.notes.mark(id);
        self.uploads.get_mut(place)
    }
}

/// What a person does.
impl Model {
    /// The uploads that the client before `left`, by the number each is noted under, and what there is to tell of them.
    /// A client that only reads leaves them waiting as they were noted, for one that may write.
    #[must_use = "the state has to do what it says"]
    pub(crate) fn take_up(left: Vec<(u64, Noted)>, is_read_only: bool) -> (Self, Option<Event>) {
        let mut model = Self::default();
        for (number, noted) in left {
            let id = UploadId(number);
            model.next = model.next.max(number + 1);
            let stage = if noted.is_paused {
                Stage::Paused
            } else {
                Stage::Waiting
            };
            model.put(Upload::new(id, noted.order.clone(), stage));
            model.notes.found(id, noted);
        }
        model.tell_apart();
        let going = model.uploads.iter();
        let going = going.filter(|it| *it.stage() == Stage::Waiting);
        let going: Vec<&str> = going.map(Upload::name).collect();
        let told = match (&going[..], is_read_only) {
            ([], _) => None,
            ([one], false) => Some(format!("Going on with {one}.")),
            (several, false) => Some(format!("Going on with {} uploads.", several.len())),
            ([one], true) => Some(format!(
                "{one} waits to be uploaded by a client that may change this service."
            )),
            (several, true) => Some(format!(
                "{} uploads wait for a client that may change this service.",
                several.len()
            )),
        };
        (model, told.map(Event::Told))
    }

    /// Takes the files that aren't on their way into `context` already, and returns the last of their uploads, which shows over
    /// the others.
    pub(crate) fn add(&mut self, context: ContextId, files: Vec<PathBuf>) -> Option<UploadId> {
        let next = self.next;
        let there = self.uploads.iter();
        let there = there.filter(|it| it.context() == context && !it.is_over());
        let mut there: HashSet<&OsStr> = there.map(Upload::path).map(Path::as_os_str).collect();
        let is_new = files.iter().map(|path| there.insert(path.as_os_str()));
        let is_new: Vec<bool> = is_new.collect();
        self.uploads.reserve(files.len());
        for (path, _) in files.into_iter().zip(is_new).filter(|(_, is_new)| *is_new) {
            let order = Order {
                path,
                context,
                reached: Reached::Nothing,
            };
            let id = UploadId(self.next);
            self.next += 1;
            self.put(Upload::new(id, order, Stage::Waiting));
        }
        self.tell_apart();
        (self.next > next).then(|| UploadId(self.next - 1))
    }

    /// Has files that are called the same say which folder each is in.
    fn tell_apart(&mut self) {
        let uploads = self.uploads.iter();
        let folders = folders_apart(uploads.map(|it| (it.name(), it.path())));
        for (upload, folder) in self.uploads.iter_mut().zip(folders) {
            upload.is_in(folder);
        }
    }

    fn put(&mut self, upload: Upload) {
        self.notes.mark(upload.id());
        self.uploads.push(upload);
    }

    fn check(&self, id: UploadId, is_so: impl Fn(&Upload) -> bool) -> Result<(), Refusal> {
        let is_so = self.get(id).is_some_and(is_so);
        is_so.then_some(()).ok_or(Refusal::NotThere)
    }

    /// Whether one can be paused.
    pub(crate) fn check_pause(&self, id: UploadId) -> Result<(), Refusal> {
        self.check(id, |it| matches!(it.stage(), Stage::Waiting | Stage::Going))
    }

    /// Stops one for now.
    pub(crate) fn pause(&mut self, id: UploadId, turns: &mut Turns) {
        self.begin(id, Stage::Paused, turns);
    }

    /// Whether one can go on.
    pub(crate) fn check_go_on(&self, id: UploadId) -> Result<(), Refusal> {
        self.check(id, Upload::is_stopped)
    }

    /// Sends one on from where it is. A file that changed can't go on, so it is sent from its start, as it is.
    pub(crate) fn go_on(&mut self, id: UploadId, turns: &mut Turns) -> Event {
        if let Some(upload) = self.get_mut(id) {
            upload.rewind();
        }
        self.begin(id, Stage::Waiting, turns);
        Event::Resumed(id)
    }

    /// Whether one can be given up.
    pub(crate) fn check_cancel(&self, id: UploadId) -> Result<(), Refusal> {
        self.check(id, |it| !it.is_over() && *it.stage() != Stage::Cancelling)
    }

    /// Gives one up, and has the service told.
    pub(crate) fn cancel(&mut self, id: UploadId, turns: &mut Turns) -> Event {
        self.begin(id, Stage::Cancelling, turns);
        Event::Resumed(id)
    }

    /// Whether one can be taken away.
    pub(crate) fn check_clear(&self, id: UploadId) -> Result<(), Refusal> {
        self.check(id, Upload::is_over)
    }

    /// Takes one that is over away.
    pub(crate) fn clear(&mut self, id: UploadId) -> Event {
        self.remove(id);
        Event::Resumed(id)
    }

    fn remove(&mut self, id: UploadId) {
        self.notes.mark(id);
        self.uploads.retain(|upload| upload.id() != id);
        self.tell_apart();
    }

    fn begin(&mut self, id: UploadId, stage: Stage, turns: &mut Turns) {
        if let Some(upload) = self.get_mut(id) {
            upload.begin(stage, turns.take());
        }
    }

    /// Has those that wait their turn begin, when there is room, and what is on disk follow. A client that only reads
    /// sends nothing.
    pub(crate) fn settle(&mut self, is_read_only: bool, turns: &mut Turns) {
        while !is_read_only && let Some(next) = self.next_to_go() {
            self.begin(next, Stage::Going, turns);
        }
        let (uploads, notes) = (&self.uploads, &mut self.notes);
        notes.follow(|id| uploads[place(uploads, id)?].to_note(), turns);
    }

    /// The first that waits its turn, if there is room for it.
    fn next_to_go(&self) -> Option<UploadId> {
        let is_in = |stage: Stage| move |it: &&Upload| *it.stage() == stage;
        let going = self.uploads.iter().filter(is_in(Stage::Going)).count();
        let next = self.uploads.iter().find(is_in(Stage::Waiting))?;
        (going < AT_ONCE).then(|| next.id())
    }
}

/// What is waited for, and heard.
impl Model {
    /// The work under way on them.
    pub(crate) fn listens(&self) -> impl Iterator<Item = Listen> {
        self.uploads.iter().filter_map(Upload::listen)
    }

    /// The notes being written.
    pub(crate) fn writes(&self) -> impl Iterator<Item = Wait> {
        self.notes.writes()
    }

    /// Takes the end of a note's write.
    #[must_use = "the state has to do what it says"]
    pub(crate) fn note_written(
        &mut self,
        id: UploadId,
        written: Result<(), Error>,
    ) -> Option<Event> {
        self.notes.written(id, written).map(Event::Told)
    }

    /// Takes what the work on one gives. Work that was let go of gives nothing any more, which whoever holds this sees
    /// to, by [`listens`](Self::listens).
    #[must_use = "the state has to do what it says"]
    pub(crate) fn hear(&mut self, id: UploadId, heard: Heard) -> Option<Event> {
        let upload = self.get_mut(id)?;
        match heard {
            Heard::Began(at) => {
                upload.begins(at);
                None
            }
            Heard::Upload(now) => {
                upload.reach(now);
                None
            }
            Heard::Sent(Sent::Homeless(item)) => {
                upload.end(Stage::Homeless(item));
                Some(told_failed(upload))
            }
            Heard::Sent(Sent::Placed(Placed { item, was_there })) => {
                upload.end(Stage::Done { item, was_there });
                let name = upload.name();
                let text = if was_there {
                    format!("{name} is already in this context.")
                } else {
                    format!("Uploaded {name}.")
                };
                let context = upload.context();
                Some(Event::Placed { context, text })
            }
            Heard::Cancelled(Cancelled::Stopped) => {
                let told = format!("Cancelled {}.", upload.name());
                self.remove(id);
                Some(Event::Told(told))
            }
            Heard::Cancelled(Cancelled::Arrived(item)) => Some(left(upload, item)),
            Heard::Failed(error) => Some(failed(upload, error)),
            Heard::Lost => Some(failed(upload, ServiceError::Ended.into())),
            _ => None,
        }
    }

    /// Goes on with those that only the lost connection had stopped, now that it is back.
    #[must_use = "the state has to do what it says"]
    pub(crate) fn connection_is_back(
        &mut self,
        is_read_only: bool,
        turns: &mut Turns,
    ) -> Vec<Event> {
        if is_read_only {
            return Vec::new();
        }
        let passed =
            |it: &&Upload| matches!(it.stage(), Stage::Failed(error) if error.is_transient());
        let passed = self.uploads.iter().filter(passed).map(Upload::id);
        let passed: Vec<UploadId> = passed.collect();
        let goes_on = passed.into_iter().map(|id| self.go_on(id, turns));
        goes_on.collect()
    }
}

/// Where an upload is among them, which are in the order of their ids.
fn place(uploads: &[Upload], id: UploadId) -> Option<usize> {
    uploads.binary_search_by_key(&id, Upload::id).ok()
}

fn left(upload: &mut Upload, item: ItemId) -> Event {
    upload.end(Stage::Left(item));
    Event::Told(format!("{}: {upload}.", upload.name()))
}

fn failed(upload: &mut Upload, error: Error) -> Event {
    upload.end(Stage::Failed(error));
    told_failed(upload)
}

fn told_failed(upload: &Upload) -> Event {
    Event::Failed {
        id: upload.id(),
        text: upload.failure().unwrap_or_default(),
    }
}
