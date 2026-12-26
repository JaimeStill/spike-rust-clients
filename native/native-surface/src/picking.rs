//! A program's ask for the system's dialog, for files or for a place to save one, from the ask to its answer: that one dialog
//! is open at a time, of either kind, and that each has one answer. It is data alone. A backend holds one for each window, and opens and closes the system's dialogs as it
//! says, whichever way its system does that.

use std::path::PathBuf;

use crate::{Event, FileList, Files, NoFiles};

/// What a dialog of the system's is to ask a person.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Dialog {
    /// What names it.
    pub title: String,
    /// Where it asks for a place to save one file, the name that it suggests, which is a name alone: `native-http`'s
    /// `safe_name` makes one. Where it asks for files to take, none.
    pub place: Option<String>,
}

impl Dialog {
    /// One that asks which files to take, several at once.
    pub fn files(title: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            place: None,
        }
    }

    /// One that asks where to save a file, by this name unless the person gives another.
    pub fn place(title: impl Into<String>, name: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            place: Some(name.into()),
        }
    }
}

/// The asks of one window.
#[derive(Debug, Default)]
pub struct Picking {
    /// How many there have been.
    asks: u64,
    /// The one that has no answer yet, and whether it is for a place.
    open: Option<(AskId, bool)>,
    /// Whether the backend has a dialog open, or thinks so, which outlives its ask until it is told to close it.
    is_shown: bool,
    due: Option<Ask>,
    /// Each with whether it is a place.
    answers: Vec<(bool, Result<FileList, NoFiles>)>,
}

/// Which ask an answer is to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AskId(u64);

/// What a backend is to do with the system's dialog.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Ask {
    /// Open this one, and close the one that is still open, if any. Its answer names the ask.
    Open(Dialog, AskId),
    /// Close it, where the system can. Its answer is no longer heard.
    Close,
}

impl Picking {
    /// Asks by this dialog, or with none takes the ask back: [`Backend::pick`](crate::Backend::pick)'s rule.
    pub fn ask(&mut self, dialog: Option<Dialog>) {
        match (dialog, self.open) {
            (Some(dialog), None) => {
                self.asks += 1;
                let id = AskId(self.asks);
                self.open = Some((id, dialog.place.is_some()));
                self.due = Some(Ask::Open(dialog, id));
            }
            (None, Some((id, _))) => {
                // A dialog that hasn't been opened yet isn't.
                self.due = self.is_shown.then_some(Ask::Close);
                self.answer(id, Err(NoFiles::TakenBack));
            }
            // It was answered, and nobody has heard that yet: files that came so are nobody's now.
            (None, None) => {
                for (_, answer) in &mut self.answers {
                    *answer = Err(NoFiles::TakenBack);
                }
            }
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
        if let Some((_, is_place)) = self.open.take_if(|open| open.0 == id) {
            self.answers.push((is_place, files));
        }
    }

    /// The answers that a frame is to hear, each once.
    pub fn answers(&mut self) -> impl Iterator<Item = Event> + '_ {
        let answers = self.answers.drain(..);
        answers.map(|(is_place, files)| {
            Event::Files(if is_place {
                Files::Placed(files.and_then(place_of))
            } else {
                Files::Picked(files)
            })
        })
    }

    /// Whether the program waits: from its ask until the frame that hears the answer.
    pub fn is_open(&self) -> bool {
        self.open.is_some() || !self.answers.is_empty()
    }

    /// Whether what the program waits for is a place to save a file, and not files to take.
    pub fn is_for_place(&self) -> bool {
        let last = self.answers.last().map(|(is_place, _)| *is_place);
        self.open.map(|(_, is_place)| is_place).or(last) == Some(true)
    }
}

/// The one place that a dialog for one gave.
fn place_of(list: FileList) -> Result<PathBuf, NoFiles> {
    let [place] = list.paths() else {
        let why = "the system named no place for it";
        return Err(NoFiles::Failed(why.to_owned()));
    };
    Ok(place.clone())
}
