//! Opening copies of what items hold in the person's own programs: which are on their way, and what came of the last of
//! each item.

use mikoshi_domain::content::copy::{Handed, Step};
use mikoshi_domain::error::Error;
use mikoshi_domain::id::ItemId;
use mikoshi_domain::items::Item;
use native_core::error::Error as ServiceError;
use native_open::opener::Answer;

use super::State;
use crate::command::Refusal;
use crate::request::{Heard, Listen, Source};
use crate::view::View;

/// How many items are remembered of which a copy was opened.
const LIMIT: usize = 50;

/// How opening a copy of an item stands, for the place where it was asked for.
#[derive(Debug, Clone, PartialEq)]
pub enum Copying {
    /// It is fetched, and this much of the item's length has come.
    Fetching(u64),
    /// The system has it, and may be asking the person which program is to open it.
    Handed,
    /// The person stopped it.
    Stopped,
    /// This came of it. That it was opened says that the system took it, and not that a program shows it.
    Ended(Result<Handed, Error>),
}

/// What the one button for a copy of an item does now, by which it is named wherever it stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Opens {
    /// It has a copy opened.
    First,
    /// It stops the one that is on its way.
    Stops,
    /// The system took one, and it has it opened again.
    Again,
}

/// One item's.
#[derive(Debug, Clone, PartialEq)]
struct Entry {
    turn: u64,
    item: Box<Item>,
    now: Copying,
}

impl Entry {
    fn is_going(&self) -> bool {
        matches!(self.now, Copying::Fetching(_) | Copying::Handed)
    }
}

/// The last of each item, the one begun first before the others.
#[derive(Debug, Clone, Default, PartialEq)]
pub(super) struct Copies {
    held: Vec<Entry>,
}

impl State {
    /// How opening a copy of an item stands, since the client opened.
    pub fn copying_of(&self, item: ItemId) -> Option<&Copying> {
        let mut held = self.copies.held.iter();
        held.find(|it| it.item.id == item).map(|it| &it.now)
    }

    /// What the button for a copy of this item does now.
    pub fn opens(&self, item: ItemId) -> Opens {
        match self.copying_of(item) {
            Some(Copying::Fetching(_) | Copying::Handed) => Opens::Stops,
            Some(Copying::Ended(Ok(it))) if it.answer == Answer::Opened => Opens::Again,
            _ => Opens::First,
        }
    }

    /// The item, where it is the one that shows, as the service last gave it to this person. One that was refused since, or is
    /// gone, doesn't show, so no copy of it is handed out again though one may lie on the disk.
    pub(super) fn readable(&self, item: ItemId) -> Option<&Item> {
        let View::Item(view) = &self.view else {
            return None;
        };
        let shown = view.detail.shown().map(|it| &it.item);
        shown.filter(|it| it.id == item)
    }

    pub(super) fn check_open_copy(&self, item: ItemId) -> Result<(), Refusal> {
        let is_going = |it: &Entry| it.item.id == item && it.is_going();
        if self.copies.held.iter().any(is_going) {
            return Err(Refusal::Opening);
        }
        let item = self.readable(item).ok_or(Refusal::NotThere)?;
        let may = self.may_be_opened(item);
        may.then_some(()).ok_or(Refusal::NotOpened)
    }

    /// Whether this system opens copies in another program at all.
    pub(crate) fn opens_any(&self) -> bool {
        self.opens_copies
    }

    /// Whether a copy of its file may be opened in another program, by what it is and by what this system does.
    pub fn may_be_opened(&self, item: &Item) -> bool {
        self.opens_copies && item.may_be_opened()
    }

    pub(super) fn open_copy(&mut self, item: ItemId) {
        let Some(item) = self.readable(item).cloned().map(Box::new) else {
            return;
        };
        let turn = self.next_turn();
        let held = &mut self.copies.held;
        held.retain(|it| it.item.id != item.id);
        if held.len() >= LIMIT
            && let Some(oldest) = held.iter().position(|it| !it.is_going())
        {
            held.remove(oldest);
        }
        held.push(Entry {
            turn,
            item,
            now: Copying::Fetching(0),
        });
    }

    pub(super) fn check_stop_opening(&self, item: ItemId) -> Result<(), Refusal> {
        let mut held = self.copies.held.iter();
        let is_going = held.any(|it| it.item.id == item && it.is_going());
        is_going.then_some(()).ok_or(Refusal::NotThere)
    }

    /// Nothing listens to it any more then, which ends the fetching, or closes the system's question.
    pub(super) fn stop_opening(&mut self, item: ItemId) {
        let mut held = self.copies.held.iter_mut();
        if let Some(entry) = held.find(|it| it.item.id == item) {
            entry.now = Copying::Stopped;
            let text = format!("Stopped opening {}.", entry.item.name);
            self.tell(text);
        }
    }

    pub(super) fn copies_listen(&self) -> impl Iterator<Item = Listen> {
        let going = self.copies.held.iter().filter(|it| it.is_going());
        going.map(|it| Listen {
            turn: it.turn,
            source: Source::Copy(it.item.clone()),
        })
    }

    /// Takes what is heard of one that is under way: of another, [`State::hear`] takes nothing.
    pub(super) fn hear_copy(&mut self, listen: &Listen, heard: Heard) {
        let mut held = self.copies.held.iter_mut();
        let Some(entry) = held.find(|it| it.turn == listen.turn) else {
            return;
        };
        let ended = match heard {
            Heard::Copy(step) => {
                entry.now = match step {
                    Step::Fetched(bytes) => Copying::Fetching(bytes),
                    Step::Handed => Copying::Handed,
                };
                return;
            }
            Heard::Handed(handed) => Ok(handed),
            Heard::Failed(error) => Err(error),
            Heard::Lost => Err(ServiceError::Ended.into()),
            _ => return,
        };
        let text = said(&entry.item.name, &ended);
        entry.now = Copying::Ended(ended);
        self.tell(text);
    }
}

/// What a person is told of it as it ends.
fn said(name: &str, ended: &Result<Handed, Error>) -> String {
    let handed = match ended {
        Ok(handed) => handed,
        Err(error) => return format!("{name} wasn't opened. {error}"),
    };
    let said = match &handed.answer {
        Answer::Opened => format!("Your system has a copy of {name} to open."),
        Answer::Dismissed => format!("No program was opened for {name}."),
        Answer::NoProgram => format!("Your system has no program for {name}."),
        Answer::Refused => {
            format!("{name} holds something else than its name says, so it isn't opened.")
        }
        Answer::Macro => format!("{name} holds a macro, so it isn't opened."),
        Answer::Unable(why) | Answer::Failed(why) => format!("{name} wasn't opened. {why}"),
    };
    match handed.kept() {
        Some(kept) => format!("{said} {kept}"),
        None => said,
    }
}
