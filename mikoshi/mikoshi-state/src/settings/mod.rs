//! What a person chose about how the client looks and answers, which outlives it: a closed module of the state.
//!
//! # What it owns, derives, and keeps (C14)
//!
//! It owns the choices that hold now, the sets offered to choose from, what was last told of the look, and the
//! choices not yet on disk. Nothing outside it writes them: a [`Command`] changes them, and the answer to its
//! [`Request`] does. It derives nothing from another module.
//!
//! # Its interface (C15)
//!
//! - **Queries:** [`Model::settings`], [`Model::offered`], [`Model::trouble`], and [`Model::is_keeping`].
//! - **Commands:** [`Command`], checked by [`Model::check`] and run by [`Model::apply`]. Each is idempotent: the
//!   same choice made twice holds once, and is written once more at the most.
//! - **Requests:** what [`Model::effects`] waits for, whose answer goes to [`Model::answer`].
//! - **Events:** what [`Model::events`] hands on, once each, to the state that holds it.
//!
//! A choice holds at once, and is written behind that. One write is under way at a time, since two could end in
//! either order.

mod choices;

pub(crate) use choices::kept_in;
pub use choices::{CodeLines, Offered, Scheme, SetName, Setting, Settings, TextSize};

use mikoshi_domain::error::Error;

use crate::command::Refusal;
use crate::request::{Pace, Wait};

/// What a person, or the catalog, can tell the settings.
#[derive(Debug, Clone, PartialEq)]
pub enum Command {
    /// Have it so, now and the next time.
    Set(Setting),
    /// Take the sets a person can choose from, as the client reads them from its catalog: when it starts, and again
    /// when the settings open, so that a file added since shows.
    Offer(Offered),
    /// What is wrong with the sets the screen is drawn from, such as a chosen palette whose file is missing or
    /// damaged and the default that stands in for it; or, with `None`, that nothing is. Telling the same again
    /// changes nothing, though it was dismissed since.
    TellOfLook(Option<String>),
}

/// What the settings wait for.
#[derive(Debug, Clone, PartialEq)]
pub enum Request {
    /// Write these choices to disk, over what is there, and read back all there is by now.
    Write(Vec<Setting>),
}

/// What became of the settings, for the state that holds them.
#[derive(Debug, Clone, PartialEq)]
pub enum Event {
    /// Something is newly wrong with the look: this.
    LookWrong(String),
    /// Nothing is wrong with the look.
    LookRight,
    /// What was chosen holds, and couldn't be kept, for this reason.
    NotKept(Error),
}

/// The settings, and their way to the disk.
#[derive(Debug, Clone, PartialEq)]
pub struct Model {
    settings: Settings,
    offered: Offered,
    /// What the look was last told, so that a dismissed notice stays so.
    look_told: Option<String>,
    unsaved: Unsaved,
    /// The writes begun, which names each.
    writes: u64,
    outbox: Vec<Event>,
}

/// The choices that aren't on disk.
#[derive(Debug, Clone, Default, PartialEq)]
struct Unsaved {
    /// Those made since the last write began.
    choices: Vec<Setting>,
    /// Whether they wait for the person to choose again, since the last write failed.
    rests: bool,
    /// Those being written, by the write's number.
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

    fn is_due(&self) -> bool {
        !self.choices.is_empty() && !self.rests
    }
}

impl Model {
    /// The settings a client starts with, as they were kept.
    pub fn new(settings: Settings) -> Self {
        Self {
            settings,
            offered: Offered::default(),
            look_told: None,
            unsaved: Unsaved::default(),
            writes: 0,
            outbox: Vec::new(),
        }
    }

    /// What the person chose.
    pub fn settings(&self) -> &Settings {
        &self.settings
    }

    /// The sets a person can choose from, as the client last read them.
    pub fn offered(&self) -> &Offered {
        &self.offered
    }

    /// Why the last choices couldn't be kept for the next time, if they couldn't. They hold until then.
    pub fn trouble(&self) -> Option<&Error> {
        self.unsaved.trouble.as_ref()
    }

    /// Whether a choice is still on its way to the disk: being written, or made and due. One whose write failed
    /// waits for the person to choose again, and isn't.
    pub fn is_keeping(&self) -> bool {
        self.unsaved.writing.is_some() || self.unsaved.is_due()
    }

    /// Whether `command` can be run now. Every one can: a choice is no write at the service.
    pub fn check(&self, _command: &Command) -> Result<(), Refusal> {
        Ok(())
    }

    /// Runs `command`.
    pub fn apply(&mut self, command: Command) {
        match command {
            Command::Set(choice) => {
                self.settings = self.settings.clone().with(choice.clone());
                self.unsaved.add(choice);
                self.unsaved.rests = false;
                self.write_due();
            }
            Command::Offer(offered) => self.offered = offered,
            Command::TellOfLook(told) => {
                // What was told last, shown or dismissed: the same text again is not news.
                let is_new = told != self.look_told;
                self.look_told.clone_from(&told);
                match told {
                    // A text that replaces another is news too: a reader is told what holds now.
                    Some(text) if is_new => self.outbox.push(Event::LookWrong(text)),
                    Some(_) => {}
                    None => self.outbox.push(Event::LookRight),
                }
            }
        }
    }

    /// The write under way, if one is.
    pub fn effects(&self) -> Option<Wait<Request>> {
        let (turn, choices) = self.unsaved.writing.clone()?;
        Some(Wait {
            turn,
            request: Request::Write(choices),
            pace: Pace::Now,
        })
    }

    /// Takes the answer to the write `wait` names: all there is by now, or `None` when nothing is kept. It takes
    /// over what another window chose since, but for whether its side pane shows and where it is; whatever was chosen here since the
    /// write began holds. An answer to any other write, such as one that came late, changes nothing.
    pub fn answer(&mut self, wait: &Wait<Request>, written: Result<Option<Settings>, Error>) {
        let Request::Write(_) = &wait.request;
        let is_under_way = matches!(&self.unsaved.writing, Some((turn, _)) if *turn == wait.turn);
        if !is_under_way {
            return;
        }
        let Some((_, choices)) = self.unsaved.writing.take() else {
            return;
        };
        match written {
            Ok(read) => {
                self.unsaved.trouble = None;
                if let Some(read) = read {
                    let own = Setting::own(&self.settings);
                    let since = self.unsaved.choices.iter().chain(&own);
                    self.settings = since.fold(read, |all, choice| all.with(choice.clone()));
                }
            }
            Err(error) => {
                let is_chosen = choices.iter().any(|it| !matches!(it, Setting::Place(_)));
                let has_newer = !self.unsaved.choices.is_empty();
                let newer = std::mem::replace(&mut self.unsaved.choices, choices);
                newer
                    .into_iter()
                    .for_each(|choice| self.unsaved.add(choice));
                self.unsaved.rests = !has_newer;
                // Where the client is, nobody chose: that it isn't kept interrupts nobody, and the settings say it.
                if is_chosen {
                    self.outbox.push(Event::NotKept(error.clone()));
                }
                self.unsaved.trouble = Some(error);
            }
        }
        self.write_due();
    }

    /// What became of the settings since this was last asked, oldest first.
    pub fn events(&mut self) -> Vec<Event> {
        std::mem::take(&mut self.outbox)
    }

    /// Begins a write of what is due, unless one is under way.
    fn write_due(&mut self) {
        if self.unsaved.is_due() && self.unsaved.writing.is_none() {
            self.writes += 1;
            let choices = std::mem::take(&mut self.unsaved.choices);
            self.unsaved.writing = Some((self.writes, choices));
        }
    }
}
