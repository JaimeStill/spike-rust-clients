//! The uploads as the state holds them: their queries, the dialog that chooses where files go, and what the uploads'
//! events mean for the shell.

use std::path::PathBuf;

use mikoshi_domain::contexts::Contents;
use mikoshi_domain::id::ContextId;

use super::State;
use super::fresh::Topic;
use super::overlay::Overlay;
use crate::command::{NoticeKey, Pick, Refusal};
use crate::dialog::Dialog;
use crate::focus::{Focus, InDialog};
use crate::handed::{Handed, Listed, ListedFile, ListedId, ROWS};
use crate::kit::notices::Notice;
use crate::picker::Picker;
use crate::uploads::{Event, Stage, Upload, UploadId};
use crate::view::View;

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
            is_asking: false,
            listed: Listed::default(),
            files_shown: ROWS,
            uploads_shown: ROWS,
        });
    }

    pub(super) fn choose_target(&mut self, chosen: ContextId) {
        if let Some(Overlay::Dialog(dialog, trouble)) = &mut self.overlay
            && let Dialog::Upload { to, is_asking, .. } = &mut **dialog
        {
            to.choose(chosen);
            // What was asked for was asked for the context before.
            *is_asking = false;
            // It said that what was chosen before is gone.
            *trouble = None;
        }
    }

    pub(super) fn check_upload(
        &self,
        context: ContextId,
        files: &[PathBuf],
    ) -> Result<(), Refusal> {
        // Only a person who has seen the files in the dialog sends them.
        if files.is_empty() || self.files_listed().is_none() {
            return Err(Refusal::NotThere);
        }
        self.check_target(context)
    }

    pub(super) fn check_pick(&self, context: ContextId) -> Result<(), Refusal> {
        self.files_listed().ok_or(Refusal::NotThere)?;
        self.check_target(context)
    }

    /// Asks the person for what only the system's own dialog can say.
    pub(super) fn pick(&mut self, pick: Pick) {
        if let (Some(Dialog::Upload { is_asking, .. }), Pick::Files(_)) = (self.dialog_mut(), &pick)
        {
            *is_asking = true;
        }
        self.outbox.push(super::Event::PickWanted(pick));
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
        (!handed.is_empty()).then_some(()).ok_or(Refusal::NotThere)
    }

    /// Ends the open dialog's ask for files, which has its answer. It returns the context that they were asked for, where
    /// that is chosen still: one that takes none is never asked for any.
    fn end_ask(&mut self) -> Option<ContextId> {
        let Some(Dialog::Upload { to, is_asking, .. }) = self.dialog_mut() else {
            return None;
        };
        let was_asking = std::mem::take(is_asking);
        to.chosen().filter(|_| was_asking).map(|it| it.id)
    }

    pub(super) fn take_files(&mut self, handed: Handed) {
        let (mut files, refused, was_picked) = handed.into_parts();
        // A dialog that opens for them asked for none.
        let into = was_picked.then(|| self.end_ask()).flatten();
        if self.files_listed().is_none() {
            self.begin_upload();
        }
        if let Some(context) = into {
            let files = std::mem::take(&mut files);
            if !files.is_empty() {
                self.upload_into(context, files);
            }
        }
        let (came, not_taken) = (files.len(), refused.len());
        let Some(Dialog::Upload { to, listed, .. }) = self.dialog_mut() else {
            return;
        };
        let new = listed.take(files, refused);
        let place = to.chosen().map_or(String::new(), |to| format!(" for {to}"));
        let files = |count: usize| match count {
            1 => "1 file".to_owned(),
            count => format!("{count} files"),
        };
        let said = [
            (
                new,
                format!("{} listed{place}, and not uploaded yet.", files(new)),
            ),
            (came - new, format!("{} listed already.", files(came - new))),
            (not_taken, format!("{} not taken.", files(not_taken))),
        ];
        let said: Vec<String> = said
            .into_iter()
            .filter(|it| it.0 > 0)
            .map(|it| it.1)
            .collect();
        if !said.is_empty() {
            self.tell(said.join(" "));
        }
    }

    pub(super) fn check_clear_refused(&self) -> Result<(), Refusal> {
        let refused = self.files_listed().map_or(&[][..], |it| it.refused().0);
        (!refused.is_empty()).then_some(()).ok_or(Refusal::NotThere)
    }

    pub(super) fn clear_refused(&mut self) {
        if let Some(listed) = self.listed_mut() {
            listed.clear_refused();
        }
    }

    pub(super) fn check_leave_out(&self, id: ListedId) -> Result<(), Refusal> {
        let is_there = self.files_listed().is_some_and(|listed| listed.has(id));
        is_there.then_some(()).ok_or(Refusal::NotThere)
    }

    pub(super) fn leave_out(&mut self, id: ListedId) {
        let next = self.listed_mut().and_then(|listed| listed.leave_out(id));
        if let Some(next) = next {
            // The person goes on down the list. With none left the focus goes where a gone row's does.
            self.request_focus(Focus::Dialog(InDialog::LeaveOut(next)));
        }
    }

    /// The files and the uploads that show in the open dialog.
    pub fn rows_of_files(&self) -> FileRows<'_> {
        let Some(Dialog::Upload {
            listed,
            files_shown,
            uploads_shown,
            ..
        }) = self.dialog()
        else {
            return FileRows::default();
        };
        let all = listed.files();
        // Where only the last is left, it shows as itself.
        let count = match all.len() {
            count if count <= files_shown + 1 => count,
            _ => *files_shown,
        };
        let (files, rest) = all.split_at(count);
        let last = rest.last();
        let has_failed = |it: &&Upload| matches!(it.stage(), Stage::Failed(_));
        let (failed, others): (Vec<_>, Vec<_>) = self.uploads().iter().partition(has_failed);
        let uploads = failed.into_iter().chain(others).take(*uploads_shown);
        let uploads: Vec<&Upload> = uploads.collect();
        FileRows {
            files,
            files_left: rest.len() - usize::from(last.is_some()),
            last,
            uploads_left: self.uploads().len() - uploads.len(),
            uploads,
        }
    }

    pub(super) fn check_more_files(&self) -> Result<(), Refusal> {
        let has_more = self.rows_of_files().files_left > 0;
        has_more.then_some(()).ok_or(Refusal::NotThere)
    }

    pub(super) fn show_more_files(&mut self) {
        if let Some(Dialog::Upload { files_shown, .. }) = self.dialog_mut() {
            *files_shown += ROWS;
        }
    }

    pub(super) fn check_more_uploads(&self) -> Result<(), Refusal> {
        let has_more = self.rows_of_files().uploads_left > 0;
        has_more.then_some(()).ok_or(Refusal::NotThere)
    }

    pub(super) fn show_more_uploads(&mut self) {
        if let Some(Dialog::Upload { uploads_shown, .. }) = self.dialog_mut() {
            *uploads_shown += ROWS;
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
                    let rows = self.rows_of_files();
                    if !rows.uploads.iter().any(|it| it.id() == id) {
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
