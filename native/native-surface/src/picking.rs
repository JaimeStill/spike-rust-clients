//! A program's ask for files to be picked, from the ask to its answer: that one dialog is open at a time, and that each
//! has one answer. It is data alone. A backend holds one for each window, and opens and closes the system's dialogs as it
//! says, whichever way its system does that.

use crate::{Event, FileList, Files, NoFiles};

/// The asks of one window.
#[derive(Debug, Default)]
pub struct Picking {
    /// How many there have been.
    asks: u64,
    /// The one that has no answer yet.
    open: Option<AskId>,
    /// Whether the backend has a dialog open, or thinks so, which outlives its ask until it is told to close it.
    is_shown: bool,
    due: Option<Ask>,
    answers: Vec<Result<FileList, NoFiles>>,
}

/// Which ask an answer is to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AskId(u64);

/// What a backend is to do with the system's dialog.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Ask {
    /// Open one, by this title, and close the one that is still open, if any. Its answer names the ask.
    Open(String, AskId),
    /// Close it, where the system can. Its answer is no longer heard.
    Close,
}

impl Picking {
    /// Asks for files by this title, or with none takes the ask back: [`Backend::pick`](crate::Backend::pick)'s rule.
    pub fn ask(&mut self, title: Option<&str>) {
        match (title, self.open) {
            (Some(title), None) => {
                self.asks += 1;
                let id = AskId(self.asks);
                self.open = Some(id);
                self.due = Some(Ask::Open(title.to_owned(), id));
            }
            (None, Some(id)) => {
                // A dialog that hasn't been opened yet isn't.
                self.due = self.is_shown.then_some(Ask::Close);
                self.answer(id, Err(NoFiles::TakenBack));
            }
            // It was answered, and nobody has heard that yet: files that came so are nobody's now.
            (None, None) => self.answers.fill(Err(NoFiles::TakenBack)),
            (Some(_), Some(_)) => {}
        }
    }

    /// What the backend is to do now, which it is told once.
    pub fn due(&mut self) -> Option<Ask> {
        let due = self.due.take()?;
        self.is_shown = matches!(due, Ask::Open(..));
        Some(due)
    }

    /// Takes an answer. One to an ask that has its answer is dropped, such as from a dialog that the system couldn't close.
    pub fn answer(&mut self, id: AskId, files: Result<FileList, NoFiles>) {
        if self.open.take_if(|open| *open == id).is_some() {
            self.answers.push(files);
        }
    }

    /// The answers that a frame is to hear, each once.
    pub fn answers(&mut self) -> impl Iterator<Item = Event> + '_ {
        let answers = self.answers.drain(..);
        answers.map(|files| Event::Files(Files::Picked(files)))
    }

    /// Whether the program waits: from its ask until the frame that hears the answer.
    pub fn is_open(&self) -> bool {
        self.open.is_some() || !self.answers.is_empty()
    }
}
