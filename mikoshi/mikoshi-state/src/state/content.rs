//! What is in the item that shows, how its ingest goes, and saving it to the disk.

use std::path::{Path, PathBuf};

use mikoshi_domain::content::Preview;
use mikoshi_domain::error::Error;
use mikoshi_domain::events::Heard as Told;
use mikoshi_domain::id::ItemId;
use mikoshi_domain::items::{Item, ItemType};
use mikoshi_domain::stages::{Progress, Stages};
use native_core::error::Error as ServiceError;
use native_http::file::safe_name;

use super::{Live, State};
use crate::command::{Command, NoticeKey, Pick, Refusal};
use crate::kit::load::Load;
use crate::kit::notices::Notice;
use crate::location::Location;
use crate::request::{Heard, Listen, Source};
use crate::view::{AT_FIRST, ContentView, StagesView, View};

/// An item's content on its way to the disk.
#[derive(Debug, Clone, PartialEq)]
pub struct Save {
    pub(super) turn: u64,
    pub(super) context: mikoshi_domain::id::ContextId,
    pub(super) item: Box<Item>,
    pub(super) to: PathBuf,
    pub(super) written: u64,
}

impl Save {
    /// The item.
    pub fn item(&self) -> &Item {
        &self.item
    }

    /// Where it goes.
    pub fn to(&self) -> &Path {
        &self.to
    }

    /// How many of its [bytes](Item::size) have come.
    pub fn written(&self) -> u64 {
        self.written
    }
}

/// How the last download of an item stands, for the place where it was asked for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Saving {
    /// It goes on, and this much of the item's length is written.
    On(u64),
    /// It ended, and this says how.
    Done(String),
    /// It failed, and this says why.
    Failed(String),
}

/// How many downloads that ended are remembered. The oldest goes first.
const ENDED_LIMIT: usize = 50;

/// What is in it.
impl State {
    /// Reads the content of an item that was just read, unless it shows already. What an item holds never
    /// changes, so reading the item again doesn't read that again.
    pub(super) fn show_content(&mut self) {
        let turn = self.next_turn();
        let View::Item(view) = &mut self.view else {
            return;
        };
        let Some(detail) = view.detail.shown() else {
            view.content = None;
            view.stages = None;
            return;
        };
        let item = &detail.item;
        let is_same = |of: &Item| (of.id, of.sha256) == (item.id, item.sha256);
        if !view.content.as_ref().is_some_and(|it| is_same(&it.of)) {
            view.content = Some(ContentView {
                of: Box::new(item.clone()),
                turn,
                most: AT_FIRST,
                read: 0,
                shown: Load::Reading(None),
            });
        }
        if item.item_type == ItemType::File && view.stages.is_none() {
            view.stages = Some(StagesView {
                turn,
                stages: Stages::default(),
                live: Live::Waiting,
            });
        }
    }

    pub(super) fn check_fetch(&self) -> Result<(), Refusal> {
        let View::Item(view) = &self.view else {
            return Err(Refusal::NotThere);
        };
        let shown = view.content.as_ref().map(|content| &content.shown);
        let is_missing = matches!(
            shown,
            Some(Load::Failed(_) | Load::Ready(Preview::Large(_)))
        );
        is_missing.then_some(()).ok_or(Refusal::NotThere)
    }

    /// Reads the content again, whatever its length now that the person asked for it.
    pub(super) fn fetch(&mut self) {
        let turn = self.next_turn();
        if let View::Item(view) = &mut self.view
            && let Some(content) = &mut view.content
        {
            if matches!(content.shown, Load::Ready(Preview::Large(_))) {
                content.most = u64::MAX;
            }
            content.turn = turn;
            content.read = 0;
            content.shown = Load::Reading(None);
        }
    }

    pub(super) fn check_stages(&self) -> Result<(), Refusal> {
        let View::Item(view) = &self.view else {
            return Err(Refusal::NotThere);
        };
        let stages = view.stages.as_ref();
        stages.map(|_| ()).ok_or(Refusal::NotThere)
    }

    pub(super) fn toggle_stages(&mut self) {
        if let View::Item(view) = &mut self.view {
            let is_open = view.shows_stages();
            view.opens_stages = Some(!is_open);
        }
    }

    /// Listens again after the work that listened broke down.
    pub(super) fn reload_item(&mut self) {
        let turn = self.next_turn();
        if let View::Item(view) = &mut self.view
            && let Some(stages) = &mut view.stages
            && stages.live == Live::Ended
        {
            stages.live = Live::Waiting;
            stages.turn = turn;
        }
        if matches!(&self.view, View::Item(view) if view.content.as_ref().is_some_and(|it| it.shown.error().is_some()))
        {
            self.fetch();
        }
    }
}

/// Saving it.
impl State {
    /// What is on its way to the disk.
    pub fn saves(&self) -> &[Save] {
        &self.saves
    }

    /// How the last download of an item stands, since the client opened.
    pub fn saving_of(&self, item: ItemId) -> Option<Saving> {
        let mut going = self.saves.iter();
        let going = going.find(|save| save.item.id == item);
        let ended = || self.saved.iter().find(|(own, _)| *own == item);
        going
            .map(|save| Saving::On(save.written))
            .or_else(|| ended().map(|(_, how)| how.clone()))
    }

    fn save_ended(&mut self, item: ItemId, how: Saving) {
        self.saved.retain(|(own, _)| *own != item);
        self.saved.push((item, how));
        if self.saved.len() > ENDED_LIMIT {
            self.saved.remove(0);
        }
    }

    /// What saves an item's content: into the person's downloads, by its own name made safe, as a browser does. Where the
    /// system names no such folder, its own dialog asks for a place.
    pub(crate) fn saving(&self, item: &Item) -> Command {
        let item = Box::new(item.clone());
        match &self.downloads {
            Some(folder) => {
                let name = safe_name(&item.name, "item");
                Command::Save(item, folder.join(name))
            }
            None => Command::Pick(Pick::Place(item)),
        }
    }

    pub(super) fn check_save(&self, item: &Item) -> Result<(), Refusal> {
        let is_free = self.saves.iter().all(|save| save.item.id != item.id);
        is_free.then_some(()).ok_or(Refusal::Saving)
    }

    pub(super) fn save(&mut self, item: Box<Item>, to: PathBuf) {
        self.notices.clear(&NoticeKey::Save(item.id));
        self.saved.retain(|(own, _)| *own != item.id);
        let turn = self.next_turn();
        self.saves.push(Save {
            turn,
            context: self.selected,
            item,
            to,
            written: 0,
        });
    }

    pub(super) fn check_stop_save(&self, item: ItemId) -> Result<(), Refusal> {
        let is_saving = self.saves.iter().any(|save| save.item.id == item);
        is_saving.then_some(()).ok_or(Refusal::NotThere)
    }

    /// Letting go of it leaves nothing on the disk, or what was there before.
    pub(super) fn stop_save(&mut self, item: ItemId) {
        self.saves.retain(|save| save.item.id != item);
    }
}

/// What is heard.
impl State {
    pub(super) fn content_listens(&self) -> Vec<Listen> {
        let saves = self.saves.iter().map(|save| Listen {
            turn: save.turn,
            source: Source::Save(save.item.clone(), save.to.clone()),
        });
        let mut listens: Vec<Listen> = saves.collect();
        let View::Item(view) = &self.view else {
            return listens;
        };
        if let Some(content) = &view.content
            && content.shown.is_reading()
        {
            listens.push(Listen {
                turn: content.turn,
                source: Source::Content(content.of.clone(), content.most),
            });
        }
        if let Some(stages) = &view.stages
            && self.is_live
            && stages.live != Live::Ended
        {
            listens.push(Listen {
                turn: stages.turn,
                source: Source::Stages(view.id),
            });
        }
        listens
    }

    pub(super) fn hear_content(&mut self, heard: Heard) {
        let View::Item(view) = &mut self.view else {
            return;
        };
        let Some(content) = &mut view.content else {
            return;
        };
        match heard {
            Heard::Read(read) => content.read = read,
            Heard::Preview(preview) => content.shown.settle(Ok(preview)),
            Heard::Failed(error) => content.shown.settle(Err(error)),
            Heard::Lost => {
                let detail = "the work for it ended early".to_owned();
                content
                    .shown
                    .settle(Err(ServiceError::Network(detail).into()));
            }
            _ => {}
        }
    }

    pub(super) fn hear_stage(&mut self, heard: Heard) {
        let View::Item(view) = &mut self.view else {
            return;
        };
        let Some(shown) = &mut view.stages else {
            return;
        };
        match heard {
            Heard::Stage(Told::Connected { missed }) => {
                shown.live = Live::Connected;
                if missed {
                    shown.stages = Stages::default();
                }
            }
            Heard::Stage(Told::Event(Ok(progress))) => {
                let progress: Progress = progress;
                shown.stages.take(progress);
            }
            // The stages go on without it, and the item itself is read again for each such event.
            Heard::Stage(Told::Event(Err(_))) => {}
            Heard::Stage(Told::Lost(error)) => shown.live = Live::Lost(error),
            Heard::Lost => shown.live = Live::Ended,
            _ => {}
        }
    }

    pub(super) fn hear_save(&mut self, listen: &Listen, heard: Heard) {
        let Some(index) = self.saves.iter().position(|it| it.turn == listen.turn) else {
            return;
        };
        match heard {
            Heard::Read(written) => self.saves[index].written = written,
            Heard::Saved(to) => {
                let save = self.saves.remove(index);
                let name = to.file_name().unwrap_or_default().to_string_lossy();
                let folder = to.parent().and_then(Path::file_name);
                let place = folder.map(|it| format!(" in {}", it.display()));
                let told = format!("Saved {name}{}.", place.unwrap_or_default());
                self.save_ended(save.item.id, Saving::Done(told.clone()));
                self.tell(told);
            }
            Heard::Failed(error) => self.save_failed(index, &error),
            Heard::Lost => {
                let detail = "the work for it ended early".to_owned();
                self.save_failed(index, &ServiceError::Network(detail).into());
            }
            _ => {}
        }
    }

    fn save_failed(&mut self, index: usize, error: &Error) {
        let save = self.saves.remove(index);
        let text = format!("{} wasn't saved: {error}", save.item.name);
        let text = format!("{}.", text.trim_end_matches('.'));
        let to = Location::Item {
            context: save.context,
            item: save.item.id,
        };
        self.save_ended(save.item.id, Saving::Failed(text.clone()));
        self.tell(text.clone());
        self.notices
            .set(NoticeKey::Save(save.item.id), Notice { text, to });
    }
}
