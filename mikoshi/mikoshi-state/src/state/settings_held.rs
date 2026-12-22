//! The settings module as the state holds it: its queries, and what its events mean for the shell.

use mikoshi_domain::error::Error;

use super::{Event, State};
use crate::command::NoticeKey;
use crate::kit::notices::Notice;
use crate::settings::{self, Offered, Settings};

impl State {
    /// What the person chose.
    pub fn settings(&self) -> &Settings {
        self.settings.settings()
    }

    /// Why the last choices couldn't be kept for the next time, if they couldn't. They hold until then.
    pub fn settings_trouble(&self) -> Option<&Error> {
        self.settings.trouble()
    }

    /// Whether a choice, or where the client is, is still on its way to the disk: being written, or due. What
    /// failed to be written waits for the next choice, or the next place, and isn't.
    pub fn is_keeping(&self) -> bool {
        self.is_keeping_choices() || self.kept.is_keeping()
    }

    /// Whether what the person chose is, which they'd miss, where the last place costs them a step.
    pub fn is_keeping_choices(&self) -> bool {
        self.settings.is_keeping()
    }

    /// The sets a person can choose from, as the client last read them.
    pub fn offered(&self) -> &Offered {
        self.settings.offered()
    }

    /// Runs a command of the settings', and takes in what became of them.
    pub(super) fn apply_settings(&mut self, command: settings::Command) {
        self.settings.apply(command);
        self.take_settings_events();
    }

    /// What the settings' events mean here: the look's notice, and what a person is told.
    pub(super) fn take_settings_events(&mut self) {
        for event in self.settings.events() {
            match event {
                settings::Event::LookWrong(text) => {
                    let to = self.location();
                    let notice = Notice {
                        text: text.clone(),
                        to,
                    };
                    let _ = self.notices.set(NoticeKey::Look, notice);
                    self.outbox.push(Event::Told(text));
                }
                settings::Event::LookRight => self.notices.clear(&NoticeKey::Look),
                settings::Event::NotKept(error) => self.outbox.push(Event::Told(format!(
                    "What you chose holds, and couldn't be kept: {error}."
                ))),
            }
        }
    }
}
