//! The uploads as the state holds them: their queries, the dialog that chooses where files go, and what the uploads'
//! events mean for the shell.

use std::path::PathBuf;

use mikoshi_domain::contexts::{Contents, Path};
use mikoshi_domain::error::Error;
use mikoshi_domain::id::ContextId;

use super::State;
use super::fresh::Topic;
use super::overlay::Overlay;
use crate::adding::{Adding, FileRows};
use crate::command::{NoticeKey, Pick, Refusal};
use crate::dialog::{Dialog, Subject};
use crate::focus::{Focus, InDialog, path_label};
use crate::handed::{Came, Handed, Listed, ListedId};
use crate::kit::notices::Notice;
use crate::location::Location;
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
        let way = self.adding().and_then(|adding| adding.way(context));
        // The selected one's is the client's own.
        let is_unread = self.path.shown().is_none() && self.path.error().is_some();
        let is_unreadable = context == self.selected && is_unread;
        if is_unreadable || matches!(way, Some(Err(_))) {
            return Err(Refusal::Unreadable);
        }
        let known = self.tree(crate::tree::TreeId::Target);
        let known = known.and_then(|tree| tree.contents(context));
        match known.or_else(|| self.contents(context)) {
            Some(Contents::Query(_)) => Err(Refusal::HoldsNoFiles),
            Some(Contents::Explicit | Contents::Unknown(_)) => Ok(()),
            None if context == self.selected => Err(Refusal::NotRead),
            // Someone who knows it by its id, such as a script. The service says whether it takes files.
            None => Ok(()),
        }
    }
}

/// How many ways down are read at once for the dialog.
const WAYS: usize = 4;

/// The contexts that the dialog names: the one chosen, and those that its uploads go into.
impl State {
    /// Those whose way down is still to be read. That of the chosen one says whether it can be read at all, though the tree
    /// has it. The others are called what the tree has, where it has them. The selected one's is read already.
    pub(super) fn ways_wanted(&self) -> Vec<ContextId> {
        let (Some(adding), Some(to)) = (self.adding(), self.dialog().and_then(Dialog::picker))
        else {
            return Vec::new();
        };
        let chosen = to.chosen().map(|it| it.id);
        let rows = self.rows_of_files().uploads.into_iter();
        let named = rows
            .map(Upload::context)
            .filter(|id| to.tree().names(*id).is_none());
        let mut wanted = Vec::new();
        for id in chosen.into_iter().chain(named) {
            let is_known = id == self.selected || adding.way(id).is_some();
            if !is_known && !wanted.contains(&id) {
                wanted.push(id);
            }
        }
        wanted.truncate(WAYS);
        wanted
    }

    pub(super) fn take_way(&mut self, id: ContextId, way: &Result<Path, Error>) {
        if self.ways_wanted().contains(&id)
            && let Some(adding) = self.adding_mut()
        {
            adding.take_way(id, way.clone());
        }
    }

    /// Has a way read again for whoever names its context.
    pub(super) fn read_way_again(&mut self, id: ContextId) {
        if let Some(adding) = self.adding_mut() {
            adding.forget_way(id);
        }
        self.always.read_way_again(id);
    }

    /// Where an upload goes, where that is another context than the one chosen now: by the way down to it, or why that
    /// isn't known.
    pub fn goes_into(&self, upload: &Upload) -> Option<String> {
        let to = self.dialog().and_then(Dialog::picker)?;
        let context = upload.context();
        if upload.is_homeless() || to.chosen().is_some_and(|it| it.id == context) {
            return None;
        }
        let names = to
            .tree()
            .names(context)
            .or_else(|| self.names_on_path(context));
        if let Some(names) = names {
            let id = context;
            return Some(format!("into {}", Subject { id, names }));
        }
        Some(match self.adding().and_then(|it| it.way(context)) {
            Some(Ok(way)) => format!("into {}", path_label(way)),
            Some(Err(error)) if error.is_gone() => "into a context that is gone".to_owned(),
            Some(Err(_)) => "into a context whose name can't be read".to_owned(),
            None => "into a context whose name isn't read yet".to_owned(),
        })
    }

    /// How many files wait for the person's word, and where they would go.
    pub fn listing_said(&self) -> Option<String> {
        let count = self.files_listed()?.files().len();
        let files = match count {
            0 => return None,
            1 => "1 file".to_owned(),
            count => format!("{count} files"),
        };
        let chosen = self
            .dialog()
            .and_then(Dialog::picker)
            .and_then(Picker::chosen);
        let place = chosen.map_or(String::new(), |to| format!(" for {to}"));
        Some(format!("{files} listed{place}, and not uploaded yet."))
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
            adding: Adding::default(),
        });
    }

    pub(super) fn choose_target(&mut self, chosen: ContextId) {
        if let Some(Dialog::Upload { to, adding }) = self.dialog_mut() {
            to.choose(chosen);
            // What was asked for was asked for the context before.
            adding.end_ask();
            // It may be there to be read by now.
            adding.forget_way(chosen);
            // It said that what was chosen before is gone.
            self.set_trouble(None);
            if chosen == self.selected && self.path.error().is_some() {
                self.path.again();
            }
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
        if let (Some(adding), Pick::Files(_)) = (self.adding_mut(), &pick) {
            adding.ask();
        }
        self.outbox.push(super::Event::PickWanted(pick));
    }

    /// Uploads files, which are listed no more then.
    pub(super) fn upload_into(&mut self, context: ContextId, files: Vec<PathBuf>) {
        let begun = self.begin_uploads(context, files);
        if begun.is_some() {
            self.outbox.push(super::Event::FilesCame(Came {
                begun,
                ..Came::default()
            }));
        }
    }

    fn begin_uploads(&mut self, context: ContextId, files: Vec<PathBuf>) -> Option<UploadId> {
        if let Some(adding) = self.adding_mut() {
            adding.listed_mut().sent(&files);
        }
        self.uploads.add(context, files)
    }

    /// The files that wait for the person's word, while the dialog that lists them is open.
    pub fn files_listed(&self) -> Option<&Listed> {
        self.adding().map(Adding::listed)
    }

    pub(super) fn adding(&self) -> Option<&Adding> {
        match self.dialog() {
            Some(Dialog::Upload { adding, .. }) => Some(adding),
            _ => None,
        }
    }

    fn adding_mut(&mut self) -> Option<&mut Adding> {
        match self.dialog_mut() {
            Some(Dialog::Upload { adding, .. }) => Some(adding),
            _ => None,
        }
    }

    pub(super) fn check_take(&self, handed: &Handed) -> Result<(), Refusal> {
        // Why nothing came is said in the dialog, where one is open.
        if handed.no_files().is_some() {
            return self.adding().map(|_| ()).ok_or(Refusal::NotThere);
        }
        // That nothing was picked is an answer too, where it was asked for.
        let is_answer = handed.was_picked() && self.adding().is_some_and(Adding::is_asking);
        let has_any = is_answer || !handed.is_empty();
        has_any.then_some(()).ok_or(Refusal::NotThere)
    }

    /// Ends the open dialog's ask for files, which has its answer. It returns the context that they were asked for, where
    /// that is chosen still and takes files still: the way down to it is read after it is chosen, and may have failed since.
    fn end_ask(&mut self) -> Option<ContextId> {
        let Some(Dialog::Upload { to, adding }) = self.dialog_mut() else {
            return None;
        };
        let was_asking = adding.end_ask();
        let asked = to.chosen().filter(|_| was_asking).map(|it| it.id);
        asked.filter(|it| self.check_target(*it).is_ok())
    }

    pub(super) fn take_files(&mut self, handed: Handed) {
        let no_files = handed.no_files().map(str::to_owned);
        let (mut files, refused, was_picked) = handed.into_parts();
        // A dialog that opens for them asked for none.
        let into = was_picked.then(|| self.end_ask()).flatten();
        if let Some(adding) = self.adding_mut() {
            let is_nothing = no_files.is_some();
            adding.came(no_files);
            if is_nothing {
                self.outbox.push(super::Event::FilesCame(Came {
                    is_nothing,
                    ..Came::default()
                }));
            }
        }
        if files.is_empty() && refused.is_empty() {
            return;
        }
        if self.files_listed().is_none() {
            self.begin_upload();
        }
        let mut begun = None;
        if let Some(context) = into {
            let files = std::mem::take(&mut files);
            if !files.is_empty() {
                begun = self.begin_uploads(context, files);
            }
        }
        let (came, not_taken) = (files.len(), refused.len());
        let Some(adding) = self.adding_mut() else {
            return;
        };
        let (new, shows) = adding.listed_mut().take(files, refused);
        let files = |count: usize| match count {
            1 => "1 file".to_owned(),
            count => format!("{count} files"),
        };
        // How many are listed now stands over them, as long as it is so.
        let said = [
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
        if came + not_taken > 0 || begun.is_some() {
            self.outbox
                .push(super::Event::FilesCame(Came { begun, ..shows }));
        }
    }

    /// Has a notice say that what is listed goes nowhere, as another place shows in the stead of the dialog that lists it.
    /// Closing that is a person's own no, and says nothing.
    pub(super) fn note_listed(&mut self) {
        let count = self.files_listed().map_or(0, |it| it.files().len());
        let text = match count {
            0 => return,
            1 => "1 listed file wasn't uploaded, since its dialog closed.".to_owned(),
            count => format!("{count} listed files weren't uploaded, since their dialog closed."),
        };
        let chosen = self.dialog().and_then(Dialog::picker);
        let chosen = chosen.and_then(Picker::chosen).map(|it| it.id);
        let to = Location::Context(chosen.unwrap_or(self.selected));
        self.tell(text.clone());
        self.notices.set(NoticeKey::Listed, Notice { text, to });
    }

    pub(super) fn check_clear_refused(&self) -> Result<(), Refusal> {
        let refused = self.files_listed().map_or(&[][..], |it| it.refused().0);
        (!refused.is_empty()).then_some(()).ok_or(Refusal::NotThere)
    }

    pub(super) fn clear_refused(&mut self) {
        if let Some(adding) = self.adding_mut() {
            adding.listed_mut().clear_refused();
        }
    }

    pub(super) fn check_leave_out(&self, id: ListedId) -> Result<(), Refusal> {
        let is_there = self.files_listed().is_some_and(|listed| listed.has(id));
        is_there.then_some(()).ok_or(Refusal::NotThere)
    }

    pub(super) fn leave_out(&mut self, id: ListedId) {
        let next = self.adding_mut();
        let next = next.and_then(|adding| adding.listed_mut().leave_out(id));
        if let Some(next) = next {
            // The person goes on down the list. With none left the focus goes where a gone row's does.
            self.request_focus(Focus::Dialog(InDialog::LeaveOut(next)));
        }
    }

    pub(super) fn check_leave_all_out(&self) -> Result<(), Refusal> {
        let count = self.files_listed().map_or(0, |it| it.files().len());
        (count > 0).then_some(()).ok_or(Refusal::NotThere)
    }

    pub(super) fn leave_all_out(&mut self) {
        if let Some(adding) = self.adding_mut() {
            adding.listed_mut().leave_all_out();
        }
        self.request_focus(Focus::Dialog(InDialog::Choose));
    }

    /// The files and the uploads that show in the open dialog.
    pub fn rows_of_files(&self) -> FileRows<'_> {
        let rows = self.adding().map(|adding| adding.rows(self.uploads()));
        rows.unwrap_or_default()
    }

    pub(super) fn check_more_files(&self) -> Result<(), Refusal> {
        let has_more = self.rows_of_files().files_left > 0;
        has_more.then_some(()).ok_or(Refusal::NotThere)
    }

    pub(super) fn show_more_files(&mut self) {
        let first = self.adding_mut().and_then(Adding::show_more_files);
        if let Some(first) = first {
            self.request_focus(Focus::Dialog(InDialog::LeaveOut(first)));
        }
    }

    pub(super) fn check_more_uploads(&self) -> Result<(), Refusal> {
        let has_more = self.rows_of_files().uploads_left > 0;
        has_more.then_some(()).ok_or(Refusal::NotThere)
    }

    pub(super) fn show_more_uploads(&mut self) {
        let uploads = self.uploads.all();
        // The uploads are lent beside it, which `dialog_mut` can't tell.
        let first = match &mut self.overlay {
            Some(Overlay::Dialog(open)) => match open.dialog_mut() {
                Dialog::Upload { adding, .. } => adding.show_more_uploads(uploads),
                _ => None,
            },
            _ => None,
        };
        let Some(first) = first else {
            return;
        };
        let row = [
            InDialog::Uploaded(first),
            InDialog::Pause(first),
            InDialog::Cancel(first),
        ];
        let mut row = row.into_iter().map(Focus::Dialog);
        if let Some(control) = row.find(|it| self.control(it).is_some()) {
            self.request_focus(control);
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
                Event::Resumed(id) => self.is_stopped_no_more(id),
                Event::Failed { id, text } => {
                    self.tell(text);
                    let rows = self.rows_of_files();
                    if !rows.uploads.iter().any(|it| it.id() == id) {
                        self.note_stopped(id);
                    }
                }
                Event::Placed { context, text } => {
                    self.tell(text);
                    if matches!(self.listing(), View::Context(_)) && self.selected == context {
                        self.touch(&[Topic::List]);
                    }
                }
            }
        }
    }
}
