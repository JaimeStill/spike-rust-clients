//! What a person chose: it holds at once, and is written behind that.

use mikoshi_domain::error::Error;

use super::State;
use crate::preferences::{Preference, Preferences};
use crate::request::{Pace, Request, Wait};

/// The choices that aren't on disk.
#[derive(Debug, Clone, Default, PartialEq)]
pub(super) struct Unsaved {
    /// Those made since the last write began.
    choices: Vec<Preference>,
    /// Whether they wait for the person to choose again, since the last write failed.
    rests: bool,
    /// Those being written. One write is under way at a time, since two could end in either order.
    writing: Option<(u64, Vec<Preference>)>,
    /// Why the last write failed.
    trouble: Option<Error>,
}

impl Unsaved {
    /// Adds a choice in the place of an earlier one of the same thing.
    fn add(&mut self, choice: Preference) {
        self.choices.retain(|it| !it.is_same_as(&choice));
        self.choices.push(choice);
    }
}

impl State {
    /// What the person chose.
    pub fn preferences(&self) -> &Preferences {
        &self.preferences
    }

    /// Why the last choices couldn't be kept for the next time, if they couldn't. They hold until then.
    pub fn preferences_trouble(&self) -> Option<&Error> {
        self.unsaved.trouble.as_ref()
    }

    pub(super) fn prefer(&mut self, choice: Preference) {
        self.preferences = self.preferences.with(choice);
        self.unsaved.add(choice);
        self.unsaved.rests = false;
    }

    pub(super) fn save_preferences(&mut self) {
        let is_due = !self.unsaved.choices.is_empty() && !self.unsaved.rests;
        if is_due && self.unsaved.writing.is_none() {
            let choices = std::mem::take(&mut self.unsaved.choices);
            self.unsaved.writing = Some((self.next_turn(), choices));
        }
    }

    pub(super) fn preferences_write(&self) -> Option<Wait> {
        let (turn, choices) = self.unsaved.writing.clone()?;
        Some(Wait {
            turn,
            request: Request::Prefer(choices),
            pace: Pace::Now,
        })
    }

    /// Takes over what another window chose since, but for whether its side pane shows. Whatever was chosen here
    /// since the write began holds.
    pub(super) fn preferences_written(&mut self, written: Result<Option<Preferences>, Error>) {
        let Some((_, choices)) = self.unsaved.writing.take() else {
            return;
        };
        match written {
            Ok(read) => {
                self.unsaved.trouble = None;
                if let Some(read) = read {
                    let pane = Preference::Contexts(self.preferences.shows_contexts);
                    let since = self.unsaved.choices.iter().chain([&pane]);
                    self.preferences = since.fold(read, |all, choice| all.with(*choice));
                }
            }
            Err(error) => {
                let has_newer = !self.unsaved.choices.is_empty();
                let newer = std::mem::replace(&mut self.unsaved.choices, choices);
                newer
                    .into_iter()
                    .for_each(|choice| self.unsaved.add(choice));
                self.unsaved.rests = !has_newer;
                self.news.push(format!(
                    "What you chose holds, and couldn't be kept: {error}."
                ));
                self.unsaved.trouble = Some(error);
            }
        }
    }
}
