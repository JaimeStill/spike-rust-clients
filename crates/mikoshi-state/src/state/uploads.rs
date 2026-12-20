//! Uploads: several at once, each on its own, whatever else is open or sent.
//!
//! One is no [`Change`](crate::command::Change), since it can take hours. It is listened to like an answer, and
//! how far it is comes through a [`Slot`](crate::kit::streams::Slot), so a window that is hidden holds nothing
//! back. Letting go of it pauses it, and what it reached is noted on disk each time that changes.

use std::path::PathBuf;

use mikoshi_domain::contexts::Contents;
use mikoshi_domain::error::Error;
use mikoshi_domain::id::{ContextId, ItemId};
use mikoshi_domain::uploads::{Cancelled, Order, Placed, Reached};
use native_sdk::error::Error as ServiceError;

use super::State;
use super::fresh::Topic;
use crate::command::{NoticeKey, Refusal};
use crate::dialog::Dialog;
use crate::disk::Noted;
use crate::kit::notices::Notice;
use crate::request::{Heard, Listen, Pace, Request, Source, Wait};
use crate::tree::RowKey;
use crate::uploads::{Stage, Upload, UploadId};
use crate::view::View;

/// How many are sent at once. More would only share the same line.
const AT_ONCE: usize = 3;

/// What is on disk of an upload. One write is under way at a time, since two could end in either order.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Note {
    id: UploadId,
    /// What is there.
    kept: Option<Noted>,
    /// What is being written, with its turn.
    writing: Option<(u64, Option<Noted>)>,
}

/// What shows.
impl State {
    /// The uploads since the client opened, and those it found unfinished, in the order they were asked for.
    pub fn uploads(&self) -> &[Upload] {
        &self.uploads
    }

    /// One of them.
    pub fn upload(&self, id: UploadId) -> Option<&Upload> {
        self.uploads.iter().find(|upload| upload.id == id)
    }

    /// Why no file can be uploaded into a context, if none can.
    pub(crate) fn check_target(&self, context: ContextId) -> Result<(), Refusal> {
        let known = self.tree(crate::tree::TreeId::Target);
        let known = known.and_then(|tree| tree.contents(context));
        match known.or_else(|| self.contents(context)) {
            Some(Contents::Query(_)) => Err(Refusal::HoldsNoFiles),
            Some(Contents::Explicit | Contents::Unknown(_)) => Ok(()),
            None if context == self.selected && self.path.error().is_some() => {
                Err(Refusal::Unreadable)
            }
            None if context == self.selected => Err(Refusal::NotRead),
            // Someone who knows it by its id, such as a script. The service says whether it takes files.
            None => Ok(()),
        }
    }
}

/// What a person does.
impl State {
    /// Opens on the selected context, or on the root where that takes no files.
    pub(super) fn begin_upload(&mut self) {
        let is_usable = self.check_target(self.selected).is_ok();
        let target = if is_usable {
            self.selected
        } else {
            ContextId::ROOT
        };
        // What the side pane has read needn't be read again before a person can choose.
        let mut tree = self.tree.clone();
        if let Some(path) = self.path.shown()
            && is_usable
        {
            tree.reveal(path);
        }
        tree.go_to(RowKey::Context(target));
        self.ask(Dialog::Upload { tree, target });
    }

    pub(super) fn choose_target(&mut self, chosen: ContextId) {
        if let Some(Dialog::Upload { tree, target }) = self.dialog_mut() {
            *target = chosen;
            tree.go_to(RowKey::Context(chosen));
        }
    }

    pub(super) fn check_upload(
        &self,
        context: ContextId,
        files: &[PathBuf],
    ) -> Result<(), Refusal> {
        if files.is_empty() {
            return Err(Refusal::NotThere);
        }
        self.check_target(context)
    }

    /// Takes the files that aren't on their way there already.
    pub(super) fn upload_files(&mut self, context: ContextId, files: Vec<PathBuf>) {
        for path in files {
            let is_it = |it: &Upload| it.order.path == path && it.order.context == context;
            if self.uploads.iter().any(|it| is_it(it) && !it.is_over()) {
                continue;
            }
            let order = Order {
                path,
                context,
                reached: Reached::Nothing,
            };
            let id = UploadId(self.next_upload);
            self.next_upload += 1;
            self.add_upload(id, order, Stage::Waiting);
        }
    }

    fn add_upload(&mut self, id: UploadId, order: Order, stage: Stage) {
        let name = order.path.file_name().unwrap_or(order.path.as_os_str());
        self.uploads.push(Upload {
            id,
            name: name.to_string_lossy().into_owned(),
            from: order.clone(),
            order,
            turn: 0,
            now: None,
            stage,
        });
    }

    /// Goes on with what the client before left.
    pub(super) fn take_up(&mut self, left: Vec<(u64, Noted)>) {
        for (number, noted) in left {
            let id = UploadId(number);
            self.next_upload = self.next_upload.max(number + 1);
            let stage = if noted.is_paused {
                Stage::Paused
            } else {
                Stage::Waiting
            };
            self.add_upload(id, noted.order.clone(), stage);
            self.notes.push(Note {
                id,
                kept: Some(noted),
                writing: None,
            });
        }
        let name = |it: &Upload| it.name.clone();
        let going = self.uploads.iter().filter(|it| it.stage == Stage::Waiting);
        match &going.map(name).collect::<Vec<_>>()[..] {
            [] => {}
            [one] => self.news.push(format!("Going on with {one}.")),
            several => {
                let told = format!("Going on with {} uploads.", several.len());
                self.news.push(told);
            }
        }
    }

    fn check_stage(&self, id: UploadId, is_so: impl Fn(&Upload) -> bool) -> Result<(), Refusal> {
        let is_so = self.upload(id).is_some_and(is_so);
        is_so.then_some(()).ok_or(Refusal::NotThere)
    }

    pub(super) fn check_pause(&self, id: UploadId) -> Result<(), Refusal> {
        self.check_stage(id, |it| matches!(it.stage, Stage::Waiting | Stage::Going))
    }

    pub(super) fn pause_upload(&mut self, id: UploadId) {
        self.set_stage(id, Stage::Paused);
    }

    pub(super) fn check_go_on(&self, id: UploadId) -> Result<(), Refusal> {
        self.check_stage(id, Upload::is_stopped)
    }

    /// Sends it on from where it is. A file that changed can't go on, so it is sent from its start, as it is.
    pub(super) fn go_on(&mut self, id: UploadId) {
        if let Some(upload) = self.uploads.iter_mut().find(|it| it.id == id) {
            if matches!(
                upload.stage,
                Stage::Failed(Error::Service(ServiceError::FileChanged))
            ) {
                upload.order.reached = Reached::Nothing;
            }
            upload.now = None;
        }
        self.set_stage(id, Stage::Waiting);
        self.notices.clear(&NoticeKey::Upload(id));
    }

    pub(super) fn check_cancel(&self, id: UploadId) -> Result<(), Refusal> {
        self.check_stage(id, |it| !it.is_over() && it.stage != Stage::Cancelling)
    }

    pub(super) fn cancel_upload(&mut self, id: UploadId) {
        self.set_stage(id, Stage::Cancelling);
        self.notices.clear(&NoticeKey::Upload(id));
    }

    pub(super) fn check_clear(&self, id: UploadId) -> Result<(), Refusal> {
        self.check_stage(id, Upload::is_over)
    }

    pub(super) fn clear_upload(&mut self, id: UploadId) {
        self.uploads.retain(|upload| upload.id != id);
    }

    /// Puts it in `stage`, with the work for that beginning from what is known now.
    fn set_stage(&mut self, id: UploadId, stage: Stage) {
        let turn = self.next_turn();
        if let Some(upload) = self.uploads.iter_mut().find(|it| it.id == id) {
            upload.from = upload.order.clone();
            upload.turn = turn;
            upload.stage = stage;
        }
    }

    /// Has those that wait their turn begin, when there is room.
    pub(super) fn start_uploads(&mut self) {
        loop {
            let going = self.uploads.iter().filter(|it| it.stage == Stage::Going);
            let mut waiting = self.uploads.iter().filter(|it| it.stage == Stage::Waiting);
            match waiting.next() {
                Some(next) if going.count() < AT_ONCE => {
                    let id = next.id;
                    self.set_stage(id, Stage::Going);
                }
                _ => return,
            }
        }
    }
}

/// What is heard.
impl State {
    pub(super) fn upload_listens(&self) -> impl Iterator<Item = Listen> {
        self.uploads.iter().filter_map(|upload| {
            let (id, order) = (upload.id, upload.from.clone());
            let source = match upload.stage {
                Stage::Going => Source::Upload(id, order),
                Stage::Cancelling => Source::Cancel(id, order),
                _ => return None,
            };
            Some(Listen {
                turn: upload.turn,
                source,
            })
        })
    }

    pub(super) fn hear_upload(&mut self, id: UploadId, heard: Heard) {
        let Some(upload) = self.uploads.iter_mut().find(|it| it.id == id) else {
            return;
        };
        match heard {
            Heard::Upload(now) => {
                upload.order.reached = now.reached.clone();
                upload.now = Some(now);
            }
            Heard::Placed(Placed { item, was_there }) => {
                upload.stage = Stage::Done { item, was_there };
                let (name, context) = (upload.name.clone(), upload.order.context);
                self.news.push(if was_there {
                    format!("{name} is already in this context.")
                } else {
                    format!("Uploaded {name}.")
                });
                if matches!(self.view, View::Context(_)) && self.selected == context {
                    self.touch(&[Topic::View]);
                }
            }
            Heard::Cancelled(Cancelled::Stopped) => {
                let told = format!("Cancelled {}.", upload.name);
                self.news.push(told);
                self.uploads.retain(|it| it.id != id);
            }
            Heard::Cancelled(Cancelled::Arrived(item)) => self.left(id, item),
            Heard::Failed(error) => self.upload_failed(id, error),
            Heard::Lost => {
                let detail = "the work for it ended early".to_owned();
                self.upload_failed(id, ServiceError::Network(detail).into());
            }
            _ => {}
        }
    }

    fn left(&mut self, id: UploadId, item: ItemId) {
        if let Some(upload) = self.uploads.iter_mut().find(|it| it.id == id) {
            upload.stage = Stage::Left(item);
            let told = format!("{}: {upload}.", upload.name);
            self.news.push(told);
        }
    }

    fn upload_failed(&mut self, id: UploadId, error: Error) {
        let Some(upload) = self.uploads.iter_mut().find(|it| it.id == id) else {
            return;
        };
        upload.stage = Stage::Failed(error.clone());
        let text = format!("{} wasn't uploaded: {error}.", upload.name);
        let to = upload.place();
        self.news.push(text.clone());
        if !matches!(self.dialog(), Some(Dialog::Upload { .. })) {
            self.notices.set(NoticeKey::Upload(id), Notice { text, to });
        }
    }

    /// Goes on with those that only the lost connection had stopped.
    pub(super) fn connection_is_back(&mut self) {
        let passed =
            |it: &&Upload| matches!(&it.stage, Stage::Failed(error) if error.is_transient());
        let passed = self.uploads.iter().filter(passed).map(|it| it.id);
        let passed: Vec<UploadId> = passed.collect();
        for id in passed {
            self.go_on(id);
        }
    }
}

/// What is noted on disk.
impl State {
    /// Has what is on disk follow what is known.
    pub(super) fn keep_notes(&mut self) {
        let mut begun = Vec::new();
        for upload in &self.uploads {
            if !self.notes.iter().any(|note| note.id == upload.id) {
                begun.push(Note {
                    id: upload.id,
                    kept: None,
                    writing: None,
                });
            }
        }
        self.notes.extend(begun);
        let mut notes = std::mem::take(&mut self.notes);
        for note in &mut notes {
            let upload = self.upload(note.id).filter(|it| !it.is_over());
            let wanted = upload.map(|upload| Noted {
                order: upload.order.clone(),
                is_paused: upload.stage == Stage::Paused,
            });
            if note.writing.is_none() && note.kept != wanted {
                note.writing = Some((self.next_turn(), wanted));
            }
        }
        notes.retain(|note| {
            let is_needed = self.upload(note.id).is_some_and(|it| !it.is_over());
            is_needed || note.kept.is_some() || note.writing.is_some()
        });
        self.notes = notes;
    }

    pub(super) fn note_writes(&self) -> impl Iterator<Item = Wait> {
        self.notes.iter().filter_map(|note| {
            let (turn, noted) = note.writing.clone()?;
            Some(Wait {
                turn,
                request: Request::Note(note.id, noted.map(Box::new)),
                pace: Pace::Now,
            })
        })
    }

    /// One that couldn't be written isn't written again by itself. What comes next of the same upload is.
    pub(super) fn note_written(&mut self, id: UploadId, written: Result<(), Error>) {
        if let Some(note) = self.notes.iter_mut().find(|note| note.id == id)
            && let Some((_, noted)) = note.writing.take()
        {
            note.kept = noted;
        }
        if let Err(error) = written
            && !std::mem::replace(&mut self.told_of_notes, true)
        {
            let told = format!("Uploads won't go on after a restart: {error}.");
            self.news.push(told);
        }
    }
}
