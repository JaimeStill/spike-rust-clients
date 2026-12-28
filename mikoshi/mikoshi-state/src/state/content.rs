//! What is in the item that shows, how its ingest goes, and saving it to the disk.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use mikoshi_domain::content::kind::Kind;
use mikoshi_domain::content::pdf::{PageError, Pdf, Sight};
use mikoshi_domain::content::recording::{Event, Helps, Recording, State as Stands};
use mikoshi_domain::content::{Asked, Part, Preview};
use mikoshi_domain::error::{Error, sentence};
use mikoshi_domain::events::Heard as Told;
use mikoshi_domain::id::ItemId;
use mikoshi_domain::items::{Item, ItemType};
use mikoshi_domain::stages::{Progress, Stages, Step};
use native_core::error::Error as ServiceError;

use super::ended::How;
use super::fresh::Topic;
use super::{Live, State};
use crate::command::{Command, Pick, Playing, Refusal};
use crate::kit::load::Load;
use crate::kit::notices::Notice;
use crate::location::Location;
use crate::request::{Heard, Listen, Pace, Request, Source, Wait};
use crate::view::{ContentView, History, Remainder, StagesView, View};

/// How long nothing more may come for what happened to an item to count as told: longer than between two events that the
/// service has already, and shorter than a person notices.
const QUIET: Duration = Duration::from_millis(500);
/// The longest that this may take, for an ingest that never pauses so long.
const WHOLE: Duration = Duration::from_secs(5);
/// A recording that stopped so near its end has nothing left to play.
const AT_END: Duration = Duration::from_millis(500);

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

/// How loud recordings are, which a person chooses once for all of them while the client is open.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Loudness {
    /// From 0 to 1, though it is muted.
    pub volume: f32,
    /// Whether nothing is heard until it is given back.
    pub is_muted: bool,
}

impl Default for Loudness {
    fn default() -> Self {
        Self {
            volume: 1.0,
            is_muted: false,
        }
    }
}

impl Loudness {
    fn heard(self) -> f32 {
        if self.is_muted { 0.0 } else { self.volume }
    }
}

/// How the last download of an item stands, for the place where it was asked for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Saving {
    /// It goes on, and this much of the item's length is written.
    On(u64),
    /// It is saved, or the person stopped it, and this says which.
    Done(String),
    /// It failed, and this says why.
    Failed(String),
}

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
        let of = (item.id, item.sha256);
        if view.content.as_ref().is_none_or(|it| it.of() != of) {
            view.content = Some(ContentView {
                of: Box::new(item.clone()),
                turn,
                asked: Asked::ByNobody,
                read: 0,
                doubt: None,
                resumes: None,
                shown: Load::Reading(None),
                rest: if view.lost_whole {
                    Remainder::LetGo
                } else {
                    Remainder::Unasked
                },
            });
        }
        self.begin_stages();
    }

    /// Listens to the stages of the file that shows, unless it does already: also as a person comes back to one that was
    /// read before, so that their button is there with the rest of it.
    pub(super) fn begin_stages(&mut self) {
        let turn = self.next_turn();
        if let View::Item(view) = &mut self.view
            && view.stages.is_none()
            && let Some(detail) = view.detail.shown()
            && detail.item.item_type == ItemType::File
        {
            view.stages = Some(StagesView {
                turn,
                stages: Stages::default(),
                live: Live::Waiting,
                is_told: false,
                news: None,
                history: History::Awaited,
            });
        }
    }

    pub(super) fn check_fetch(&self) -> Result<(), Refusal> {
        let View::Item(view) = &self.view else {
            return Err(Refusal::NotThere);
        };
        let content = view.content.as_ref().ok_or(Refusal::NotThere)?;
        let is_missing = match content.rest() {
            Some(rest) => *rest != Remainder::Reading,
            None => matches!(
                content.shown,
                Load::Failed(..) | Load::Ready(Preview::Large(_))
            ),
        };
        is_missing.then_some(()).ok_or(Refusal::NotThere)
    }

    /// Reads the content again, or what wasn't read of it unasked. The beginning of a text stays while all of it is read.
    pub(super) fn fetch(&mut self) {
        let turn = self.next_turn();
        if let View::Item(view) = &mut self.view
            && let Some(content) = &mut view.content
        {
            content.turn = turn;
            content.read = 0;
            // One that doesn't open leaves the place for the next try.
            if let Load::Ready(Preview::Recording(recording)) = &content.shown {
                let now = recording.now();
                // At its end there is nothing to go on to, so it begins anew, as one that ended does.
                let is_at_end = now.length.is_some_and(|it| now.place + AT_END >= it);
                content.resumes = (!is_at_end).then_some(now.place);
            }
            if matches!(
                content.shown,
                Load::Ready(_) | Load::Failed(Error::Unplayed(_), _)
            ) {
                content.asked = Asked::ByPerson;
            }
            if content.rest().is_some() {
                content.rest = Remainder::Reading;
            } else {
                content.shown = Load::Reading(None);
            }
        }
    }

    pub(super) fn check_stop_fetching(&self) -> Result<(), Refusal> {
        let View::Item(view) = &self.view else {
            return Err(Refusal::NotThere);
        };
        let content = view.content.as_ref();
        let is_reading = content.and_then(ContentView::rest) == Some(&Remainder::Reading);
        let is_coming = content.is_some_and(ContentView::is_coming);
        (is_reading || is_coming)
            .then_some(())
            .ok_or(Refusal::NotThere)
    }

    /// Nothing listens to it any more then, which ends the reading.
    pub(super) fn stop_fetching(&mut self) {
        if let View::Item(view) = &mut self.view
            && let Some(content) = &mut view.content
        {
            if content.is_coming() {
                let kind = Kind::of(&content.of.media_type);
                content.shown = Load::Ready(Preview::Playable(kind, None));
            }
            content.rest = Remainder::Unasked;
            content.resumes = None;
            let text = format!("Stopped reading {}.", content.of.name);
            self.tell(text);
        }
    }

    /// The PDF that shows, where one does.
    pub fn pdf(&self) -> Option<&Pdf> {
        let View::Item(view) = &self.view else {
            return None;
        };
        match &view.content.as_ref()?.shown {
            Load::Ready(Preview::Pdf(pdf)) => Some(pdf),
            _ => None,
        }
    }

    fn pdf_mut(&mut self) -> Option<&mut Pdf> {
        let View::Item(view) = &mut self.view else {
            return None;
        };
        match &mut view.content.as_mut()?.shown {
            Load::Ready(Preview::Pdf(pdf)) => Some(pdf),
            _ => None,
        }
    }

    pub(super) fn see_pages(&mut self, sight: Sight, now: Instant) {
        if let Some(pdf) = self.pdf_mut() {
            pdf.see(sight, now);
        }
    }

    pub(super) fn check_try_page(&self, page: usize) -> Result<(), Refusal> {
        let why = self.pdf().and_then(|it| it.failed(page));
        let may_help = why.is_some_and(PageError::may_pass);
        may_help.then_some(()).ok_or(Refusal::NotThere)
    }

    pub(super) fn try_page(&mut self, page: usize) {
        if let Some(pdf) = self.pdf_mut() {
            pdf.try_again(page);
        }
    }

    /// The recording that shows, where one is open.
    pub fn recording(&self) -> Option<&Recording> {
        let View::Item(view) = &self.view else {
            return None;
        };
        match &view.content.as_ref()?.shown {
            Load::Ready(Preview::Recording(recording)) => Some(recording),
            _ => None,
        }
    }

    /// How loud recordings are.
    pub fn loudness(&self) -> Loudness {
        self.loudness
    }

    pub(super) fn check_playing(&self, playing: Playing) -> Result<(), Refusal> {
        let may_come = playing == Playing::Play && self.may_play();
        let is_there = self.recording().is_some();
        (is_there || may_come)
            .then_some(())
            .ok_or(Refusal::NotThere)
    }

    /// Whether what shows is a recording that Play would fetch, or open once more: from the cache, where it is there still.
    fn may_play(&self) -> bool {
        let View::Item(view) = &self.view else {
            return false;
        };
        match view.content.as_ref().map(|it| &it.shown) {
            Some(Load::Ready(Preview::Playable(..))) => true,
            Some(Load::Ready(Preview::Recording(recording))) => matches!(
                recording.now().state,
                Stands::Failed(why) if why.helps == Helps::Opening
            ),
            _ => false,
        }
    }

    pub(super) fn do_playing(&mut self, playing: Playing) {
        match playing {
            Playing::Play if self.may_play() => self.fetch(),
            Playing::Volume(volume) if !volume.is_nan() => {
                self.loudness = Loudness {
                    volume: volume.clamp(0.0, 1.0),
                    is_muted: false,
                };
            }
            Playing::Mute(is_muted) => self.loudness.is_muted = is_muted,
            _ => {}
        }
        let heard = self.loudness.heard();
        if let Some(recording) = self.recording() {
            match playing {
                Playing::Play => recording.play(),
                Playing::Pause => recording.pause(),
                Playing::Seek(to) => recording.seek(to),
                Playing::Volume(_) | Playing::Mute(_) => recording.volume(heard),
            }
        }
    }

    pub(super) fn check_stages(&self) -> Result<(), Refusal> {
        let View::Item(view) = &self.view else {
            return Err(Refusal::NotThere);
        };
        let stages = view.stages.as_ref();
        stages.map(|_| ()).ok_or(Refusal::NotThere)
    }

    pub(super) fn show_stages(&mut self, shows: bool) {
        if let View::Item(view) = &mut self.view {
            view.opens_stages = Some(shows);
        }
    }

    /// The pauses after which the history of the stages counts as told: a short one since the last of it came, and the
    /// longest that it may take.
    pub(super) fn history_waits(&self) -> impl Iterator<Item = Wait> {
        let stages = match &self.view {
            View::Item(view) => view.stages.as_ref(),
            _ => None,
        };
        let stages = stages.filter(|it| self.is_live && it.live == Live::Connected);
        let pauses = stages.and_then(|it| match it.history {
            History::Coming { quiet, whole } => Some([(quiet, QUIET), (whole, WHOLE)]),
            History::Awaited | History::Told => None,
        });
        pauses.into_iter().flatten().map(|(turn, time)| Wait {
            turn,
            request: Request::Pause(time),
            pace: Pace::Now,
        })
    }

    /// One of those pauses is over.
    pub(super) fn end_history(&mut self, turn: u64) {
        if let View::Item(view) = &mut self.view
            && let Some(stages) = &mut view.stages
            && let History::Coming { quiet, whole } = stages.history
            && (turn == quiet || turn == whole)
        {
            stages.history = History::Told;
        }
    }

    pub(super) fn check_prompt(&self) -> Result<(), Refusal> {
        let origin = match &self.view {
            View::Item(view) => view.origin(),
            _ => None,
        };
        let prompt = origin.and_then(|it| it.making.system_prompt());
        prompt.map(|_| ()).ok_or(Refusal::NotThere)
    }

    pub(super) fn toggle_prompt(&mut self) {
        if let View::Item(view) = &mut self.view {
            view.shows_prompt = !view.shows_prompt;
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
            stages.history = History::Awaited;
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
        going
            .map(|save| Saving::On(save.written))
            .or_else(|| self.saved.of(item))
    }

    /// Lets go of a download that ended, and says how where it was asked for and to whoever listens.
    fn save_ended(&mut self, index: usize, how: How, say: impl FnOnce(&str) -> String) {
        let save = self.saves.remove(index);
        let text = say(&save.item.name);
        self.tell(text.clone());
        let to = Location::Item {
            context: save.context,
            item: save.item.id,
        };
        self.saved.set(save.item.id, how, Notice { text, to });
    }

    /// What saves an item's content: into the person's downloads, by its own name made safe, as a browser does. Where the
    /// system names no such folder, its own dialog asks for a place.
    pub(crate) fn saving(&self, item: &Item) -> Command {
        let item = Box::new(item.clone());
        match &self.downloads {
            Some(folder) => {
                let to = folder.join(item.file_name());
                Command::Save(item, to)
            }
            None => Command::Pick(Pick::Place(item)),
        }
    }

    /// A place is asked for from the item's own page, while that shows it.
    pub(super) fn check_pick_place(&self, item: &Item) -> Result<(), Refusal> {
        self.readable(item.id).ok_or(Refusal::NotThere)?;
        self.check_save(item)
    }

    /// By the time the person has chosen a place they may be elsewhere, and the save goes on from there. Where the item's page
    /// shows and the service refused the item, or has it no more, nothing is saved of it, whoever asks.
    pub(super) fn check_save(&self, item: &Item) -> Result<(), Refusal> {
        let is_let_go = match &self.view {
            View::Item(view) if view.id == item.id => {
                view.detail.error().is_some_and(|it| !it.is_transient())
            }
            View::Unknown(lost) => matches!(
                Location::read(&lost.to_string()),
                Location::Item { item: gone, .. } if gone == item.id
            ),
            _ => false,
        };
        if is_let_go {
            return Err(Refusal::NotThere);
        }
        let is_free = self.saves.iter().all(|save| save.item.id != item.id);
        is_free.then_some(()).ok_or(Refusal::Saving)
    }

    pub(super) fn save(&mut self, item: Box<Item>, to: PathBuf) {
        self.saved.forget(item.id);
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
        if let Some(index) = self.saves.iter().position(|save| save.item.id == item) {
            self.save_ended(index, How::Done, |name| format!("Stopped saving {name}."));
        }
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
            && (content.shown.is_reading() || content.rest() == Some(&Remainder::Reading))
        {
            listens.push(Listen {
                turn: content.turn,
                source: Source::Content(content.of.clone(), content.asked),
            });
        }
        if let Some(content) = &view.content
            && let Some(page) = self.pdf().and_then(Pdf::wanted)
        {
            listens.push(Listen {
                turn: content.turn,
                source: Source::Page(page),
            });
        }
        if let Some(content) = &view.content
            && let Some(recording) = self.recording()
        {
            listens.push(Listen {
                turn: content.turn,
                source: Source::Recording(recording.ear()),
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
        let mut shown = match heard {
            Heard::Read(read) => {
                content.read = read;
                return;
            }
            Heard::Preview(preview) => Ok(preview),
            Heard::Failed(error) => Err(error),
            Heard::Lost => Err(ServiceError::Ended.into()),
            _ => return,
        };
        if let Ok(Preview::Playable(_, doubt)) = &mut shown {
            content.doubt = doubt.take();
        }
        let is_rest = content.rest() == Some(&Remainder::Reading);
        // Nobody else asks for one: it was fetched since a person pressed Play, and goes on from that.
        let is_to_play = matches!(shown, Ok(Preview::Recording(_)));
        let from = content.resumes.filter(|_| is_to_play);
        if is_to_play {
            content.resumes = None;
        }
        match shown {
            Err(error) if is_rest => content.rest = Remainder::Failed(error),
            Ok(preview) if is_rest => {
                (content.shown, content.rest) = (Load::Ready(preview), Remainder::Unasked);
                view.lost_whole = false;
                let is_whole = matches!(content.shown.shown(), Some(Preview::Text(text)) if text.part == Part::Whole);
                if is_whole {
                    let text = format!("All of {} shows.", content.of.name);
                    self.tell(text);
                }
            }
            shown => content.shown.settle(shown),
        }
        if is_to_play && let Some(recording) = self.recording() {
            recording.volume(self.loudness.heard());
            if let Some(from) = from {
                recording.seek(from);
            }
            recording.play();
        }
        self.hold_less();
    }

    /// Takes a page that was drawn, or why it wasn't. Each has a turn of its own, since the same may be wanted again.
    pub(super) fn hear_page(&mut self, listen: &Listen, heard: Heard) {
        let came = match (heard, &listen.source) {
            (Heard::Page(came), _) => came,
            (Heard::Lost, Source::Page(page)) => {
                let why = "the work for it ended early".to_owned();
                page.came(Err(PageError::Failed(why)))
            }
            _ => return,
        };
        let turn = self.next_turn();
        if let Some(pdf) = self.pdf_mut() {
            pdf.take(came);
        }
        if let View::Item(view) = &mut self.view
            && let Some(content) = &mut view.content
        {
            content.turn = turn;
        }
    }

    /// Takes what a recording told. It stands as it does by itself: here is that a tool hears it, and that the next is heard.
    pub(super) fn hear_recording(&mut self, heard: Heard) {
        let turn = self.next_turn();
        if let View::Item(view) = &mut self.view
            && let Some(content) = &mut view.content
        {
            content.turn = turn;
            let name = &content.of.name;
            let text = match heard {
                Heard::Recording(Event::Ended) => format!("{name} is over."),
                Heard::Recording(Event::Failed(why)) => {
                    format!("{name} stopped. {}", sentence(&why.to_string()))
                }
                _ => return,
            };
            self.tell(text);
        }
    }

    pub(super) fn hear_stage(&mut self, heard: Heard) {
        let (now, whole) = (self.next_turn(), self.next_turn());
        let View::Item(view) = &mut self.view else {
            return;
        };
        let Some(shown) = &mut view.stages else {
            return;
        };
        if let (Heard::Stage(Told::Event(_)), History::Coming { quiet, .. }) =
            (&heard, &mut shown.history)
        {
            *quiet = now;
        }
        match heard {
            Heard::Stage(Told::Connected { missed }) => {
                shown.live = Live::Connected;
                if missed {
                    shown.stages = Stages::default();
                }
                if missed || shown.history != History::Told {
                    shown.history = History::Coming { quiet: now, whole };
                }
            }
            Heard::Stage(Told::Event(Ok(progress))) => {
                let progress: Progress = progress;
                shown.is_told |= progress.step.ends_or_retries();
                let is_retried = progress.step == Step::Retried;
                shown.stages.take(progress);
                if let Some(detail) = view.detail.shown() {
                    shown.note_news(&detail.item.ingest, is_retried);
                }
            }
            // The stages go on without it, and the item itself is read again for each such event.
            Heard::Stage(Told::Event(Err(_))) => {}
            Heard::Stage(Told::Reconnecting) => shown.live = Live::Reconnecting,
            Heard::Stage(Told::Lost(error)) => shown.live = Live::Lost(error),
            Heard::Lost => shown.live = Live::Ended,
            _ => {}
        }
    }

    /// Reads the item again where its own events tell of an end or a retry that the read doesn't show, whether the client
    /// hears the [feed](super::fresh) or not. They tell of all the runs before too, at once as they begin, so it isn't asked
    /// for each: only what they say last counts, and only once the read that is under way has ended.
    pub(super) fn follow_stages(&mut self) {
        let View::Item(view) = &mut self.view else {
            return;
        };
        // Sampled before the read below is asked for: the item says still that its ingest goes on, so they are open as they were.
        view.had_stages_open = view.shows_stages();
        let (Load::Ready(detail), Some(shown)) = (&view.detail, &mut view.stages) else {
            return;
        };
        let read = &detail.item.ingest;
        // What ran and doesn't any more has to be read, though a retry agrees with a read of one that waits.
        let is_as_read =
            shown.stages.agree(read) && shown.ingest(read) == shown.stages.lifted(read);
        if std::mem::take(&mut shown.is_told) && !is_as_read {
            self.touch(&[Topic::View]);
        }
    }

    pub(super) fn hear_save(&mut self, listen: &Listen, heard: Heard) {
        let Some(index) = self.saves.iter().position(|it| it.turn == listen.turn) else {
            return;
        };
        match heard {
            Heard::Read(written) => self.saves[index].written = written,
            Heard::Saved(to) => {
                let name = to.file_name().unwrap_or_default().to_string_lossy();
                let folder = to.parent().and_then(Path::file_name);
                let place = folder.map(|it| format!(" in {}", it.display()));
                let told = format!("Saved {name}{}.", place.unwrap_or_default());
                self.save_ended(index, How::Done, |_| told);
            }
            Heard::Failed(error) => self.save_failed(index, &error),
            Heard::Lost => {
                self.save_failed(index, &ServiceError::Ended.into());
            }
            _ => {}
        }
    }

    fn save_failed(&mut self, index: usize, error: &Error) {
        self.save_ended(index, How::Failed { is_seen: false }, |name| {
            format!("{name} wasn't saved. {error}")
        });
    }
}
