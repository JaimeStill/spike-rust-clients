//! The uploads as the state holds them: their queries, the dialog that chooses where files go, and what the uploads'
//! events mean for the shell.

use std::path::PathBuf;

use mikoshi_domain::contexts::Contents;
use mikoshi_domain::id::ContextId;

use super::State;
use super::fresh::Topic;
use super::overlay::Overlay;
use crate::command::{NoticeKey, Refusal};
use crate::dialog::Dialog;
use crate::handed::{Handed, Listed, ListedFile, ListedId, ROWS};
use crate::kit::notices::Notice;
use crate::picker::Picker;
use crate::uploads::{Event, Upload, UploadId};
use crate::view::View;

/// What shows.
impl State {
    /// The uploads since the client opened, and those it found unfinished, in the order they were asked for.
    pub fn uploads(&self) -> &[Upload] {
        self.uploads.all()
    }

    /// One of them.
    pub fn upload(&self, id: UploadId) -> Option<&Upload> {
        self.uploads.get(id)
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
        let path = self.path.shown().filter(|_| is_usable);
        let to = Picker::on(self.subject(target), self.tree.clone(), path);
        self.ask(Dialog::Upload {
            to,
            listed: Listed::default(),
            rows: ROWS,
        });
    }

    pub(super) fn choose_target(&mut self, chosen: ContextId) {
        if let Some(Overlay::Dialog(dialog, trouble)) = &mut self.overlay
            && let Dialog::Upload { to, .. } = &mut **dialog
        {
            to.choose(chosen);
            // It said that what was chosen before is gone.
            *trouble = None;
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

    /// Uploads files, which are listed no more then.
    pub(super) fn upload_into(&mut self, context: ContextId, files: Vec<PathBuf>) {
        if let Some(listed) = self.listed_mut() {
            listed.sent(&files);
        }
        self.uploads.add(context, files);
    }

    /// The files that wait for the person's word, while the dialog that lists them is open.
    pub fn files_listed(&self) -> Option<&Listed> {
        match self.dialog() {
            Some(Dialog::Upload { listed, .. }) => Some(listed),
            _ => None,
        }
    }

    fn listed_mut(&mut self) -> Option<&mut Listed> {
        match self.dialog_mut() {
            Some(Dialog::Upload { listed, .. }) => Some(listed),
            _ => None,
        }
    }

    pub(super) fn check_take(&self, handed: &Handed) -> Result<(), Refusal> {
        let is_empty = handed.files.is_empty() && handed.refused.is_empty();
        (!is_empty).then_some(()).ok_or(Refusal::NotThere)
    }

    /// Whether the open dialog has this context chosen still, and it takes files.
    fn is_target(&self, context: ContextId) -> bool {
        let Some(Dialog::Upload { to, .. }) = self.dialog() else {
            return false;
        };
        to.chosen().is_some_and(|it| it.id == context) && self.check_target(context).is_ok()
    }

    pub(super) fn take_files(&mut self, handed: Handed) {
        let Handed {
            files,
            refused,
            picked_for,
        } = handed;
        // One that opens for them is no dialog that they were picked in, whatever context it opens on.
        let into = picked_for.filter(|context| self.is_target(*context));
        if self.files_listed().is_none() {
            self.begin_upload();
        }
        let not_taken = refused.len();
        if let Some(listed) = self.listed_mut() {
            listed.refuse(refused);
        }
        let count = files.len();
        match into {
            Some(context) if count > 0 => self.upload_into(context, files),
            _ => {
                if let Some(listed) = self.listed_mut() {
                    listed.add(files);
                }
            }
        }
        let files = |count: usize| match count {
            1 => "1 file".to_owned(),
            count => format!("{count} files"),
        };
        let listed = (into.is_none() && count > 0)
            .then(|| format!("{} listed, and not uploaded yet.", files(count)));
        let not_taken = (not_taken > 0).then(|| format!("{} not taken.", files(not_taken)));
        let said: Vec<String> = listed.into_iter().chain(not_taken).collect();
        if !said.is_empty() {
            self.tell(said.join(" "));
        }
    }

    pub(super) fn check_leave_out(&self, id: ListedId) -> Result<(), Refusal> {
        let is_there = self.files_listed().is_some_and(|listed| listed.has(id));
        is_there.then_some(()).ok_or(Refusal::NotThere)
    }

    pub(super) fn leave_out(&mut self, id: ListedId) {
        if let Some(listed) = self.listed_mut() {
            listed.leave_out(id);
        }
    }

    /// The files and the uploads that show in the open dialog, and how many of the longer list are left out.
    pub fn rows_of_files(&self) -> (&[ListedFile], &[Upload], usize) {
        let Some(Dialog::Upload { listed, rows, .. }) = self.dialog() else {
            return (&[], &[], 0);
        };
        let (files, uploads) = (listed.files(), self.uploads());
        let shown = |count: usize| count.min(*rows);
        let longest = files.len().max(uploads.len());
        (
            &files[..shown(files.len())],
            &uploads[..shown(uploads.len())],
            longest - shown(longest),
        )
    }

    pub(super) fn check_more_files(&self) -> Result<(), Refusal> {
        let has_more = self.rows_of_files().2 > 0;
        has_more.then_some(()).ok_or(Refusal::NotThere)
    }

    pub(super) fn show_more_files(&mut self) {
        if let Some(Dialog::Upload { rows, .. }) = self.dialog_mut() {
            *rows += ROWS;
        }
    }
}

/// What becomes of them.
impl State {
    /// What the uploads' events mean here: what a person is told, a notice, and what is read again.
    pub(super) fn take_upload_events(&mut self, events: impl IntoIterator<Item = Event>) {
        for event in events {
            match event {
                Event::Told(text) => self.tell(text),
                Event::Resumed(id) => self.notices.clear(&NoticeKey::Upload(id)),
                Event::Failed { id, text, to } => {
                    self.tell(text.clone());
                    if !matches!(self.dialog(), Some(Dialog::Upload { .. })) {
                        self.notices.set(NoticeKey::Upload(id), Notice { text, to });
                    }
                }
                Event::Placed { context, text } => {
                    self.tell(text);
                    if matches!(self.view, View::Context(_)) && self.selected == context {
                        self.touch(&[Topic::View]);
                    }
                }
            }
        }
    }
}
