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
        self.ask(Dialog::Upload { to });
    }

    pub(super) fn choose_target(&mut self, chosen: ContextId) {
        if let Some(Overlay::Dialog(dialog, trouble)) = &mut self.overlay
            && let Dialog::Upload { to } = &mut **dialog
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
