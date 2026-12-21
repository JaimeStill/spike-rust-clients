//! What a person chose: it holds at once, and is written behind that.

use mikoshi_domain::error::Error;

use super::State;
use crate::command::NoticeKey;
use crate::kit::notices::Notice;
use crate::request::{Pace, Request, Wait};
use crate::settings::{Offered, Setting, Settings};

/// The choices that aren't on disk.
#[derive(Debug, Clone, Default, PartialEq)]
pub(super) struct Unsaved {
    /// Those made since the last write began.
    choices: Vec<Setting>,
    /// Whether they wait for the person to choose again, since the last write failed.
    rests: bool,
    /// Those being written. One write is under way at a time, since two could end in either order.
    writing: Option<(u64, Vec<Setting>)>,
    /// Why the last write failed.
    trouble: Option<Error>,
}

impl Unsaved {
    /// Adds a choice in the place of an earlier one of the same thing.
    fn add(&mut self, choice: Setting) {
        self.choices.retain(|it| !it.is_same_as(&choice));
        self.choices.push(choice);
    }
}

impl State {
    /// What the person chose.
    pub fn settings(&self) -> &Settings {
        &self.settings
    }

    /// Why the last choices couldn't be kept for the next time, if they couldn't. They hold until then.
    pub fn settings_trouble(&self) -> Option<&Error> {
        self.unsaved.trouble.as_ref()
    }

    /// Whether a choice is still on its way to the disk: being written, or made and due. One whose write failed
    /// waits for the person to choose again, and isn't.
    pub fn is_keeping_settings(&self) -> bool {
        let is_due = !self.unsaved.choices.is_empty() && !self.unsaved.rests;
        self.unsaved.writing.is_some() || is_due
    }

    /// The sets a person can choose from, as the client last read them.
    pub fn offered(&self) -> &Offered {
        &self.offered
    }

    /// Takes the sets a person can choose from, as the client reads them from its catalog: when it
    /// starts, and again when the settings open, so that a file added since shows.
    pub fn offer_sets(&mut self, offered: Offered) {
        self.offered = offered;
    }

    /// Says what is wrong with the sets the screen is drawn from, such as a chosen palette whose
    /// file is missing or damaged and the default that stands in for it; or, with `None`, that
    /// nothing is. Telling the same again changes nothing, though it was dismissed since.
    pub fn tell_of_look(&mut self, told: Option<String>) {
        let key = NoticeKey::Look;
        // What was told last, shown or dismissed: the same text again is not news.
        let is_new = told != self.look_told;
        self.look_told.clone_from(&told);
        match told {
            Some(text) if is_new => {
                let to = self.location();
                let notice = Notice {
                    text: text.clone(),
                    to,
                };
                // A text that replaces another is news too: a reader is told what holds now.
                let _ = self.notices.set(key, notice);
                self.news.push(text);
            }
            Some(_) => {}
            None => self.notices.clear(&key),
        }
    }

    pub(super) fn set(&mut self, choice: Setting) {
        self.settings = self.settings.clone().with(choice.clone());
        self.unsaved.add(choice);
        self.unsaved.rests = false;
    }

    pub(super) fn save_settings(&mut self) {
        let is_due = !self.unsaved.choices.is_empty() && !self.unsaved.rests;
        if is_due && self.unsaved.writing.is_none() {
            let choices = std::mem::take(&mut self.unsaved.choices);
            self.unsaved.writing = Some((self.next_turn(), choices));
        }
    }

    pub(super) fn settings_write(&self) -> Option<Wait> {
        let (turn, choices) = self.unsaved.writing.clone()?;
        Some(Wait {
            turn,
            request: Request::Settings(self.settings.kept(choices)),
            pace: Pace::Now,
        })
    }

    /// Takes over what another window chose since, but for whether its side pane shows. Whatever was chosen here
    /// since the write began holds.
    pub(super) fn settings_written(&mut self, written: Result<Option<Settings>, Error>) {
        let Some((_, choices)) = self.unsaved.writing.take() else {
            return;
        };
        match written {
            Ok(read) => {
                self.unsaved.trouble = None;
                if let Some(read) = read {
                    let pane = Setting::Contexts(self.settings.shows_contexts);
                    let since = self.unsaved.choices.iter().chain([&pane]);
                    self.settings = since.fold(read, |all, choice| all.with(choice.clone()));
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
