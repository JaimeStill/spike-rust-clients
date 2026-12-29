//! What a session that shows can be looked through for: the places it cites, and the answers to save.

use mikoshi_domain::chat::thread::Lane;
use mikoshi_domain::chat::turn::Turn;
use mikoshi_domain::id::{ItemId, SubagentId};
use mikoshi_domain::occurrence::Occurrence;

use super::State;
use crate::chat::Chat;
use crate::command::Refusal;
use crate::dialog::Dialog;
use crate::focus::cited;
use crate::kept_answers::SavedAnswer;
use crate::location::Location;
use crate::request::{Names, Request};

impl State {
    /// The side of the session that shows.
    fn shown_side(&self) -> Option<(Option<SubagentId>, &Lane)> {
        let (_, view) = self.session_shown()?;
        let lane = self.shown_chat()?.thread.shown()?.lane(view.agent)?;
        Some((view.agent, lane))
    }

    /// Every place the open dialog of citations lists, with the handle it is cited by: all those of one handle
    /// together and each once, in the order they are first cited.
    pub fn occurrences(&self) -> Vec<(&str, &Occurrence)> {
        let Some(Dialog::Citations { agent, .. }) = self.dialog() else {
            return Vec::new();
        };
        let side = self.shown_side().filter(|(shown, _)| shown == agent);
        let cited = side.into_iter().flat_map(|(_, lane)| lane.citations());
        let each = cited.flat_map(|it| {
            let places = it.occurrences.iter().enumerate();
            let first = places.filter(|(index, at)| !it.occurrences[..*index].contains(at));
            first.map(|(_, at)| (it.handle.as_str(), at))
        });
        each.collect()
    }

    /// The turns of the main agent in the session that shows whose answer can be saved, in order.
    pub fn answers(&self) -> Vec<&Turn> {
        let chat = self.shown_chat();
        chat.map(|chat| self.answers_of(chat)).unwrap_or_default()
    }

    /// The same of any session that is held.
    pub(super) fn answers_of<'a>(&self, chat: &'a Chat) -> Vec<&'a Turn> {
        let lane = chat.thread.shown().and_then(|thread| thread.lane(None));
        let turns = lane.into_iter().flat_map(Lane::turns).flatten();
        turns.filter(|turn| is_savable(turn)).collect()
    }

    /// The places that links in the open dialog lead to.
    pub(super) fn dialog_links(&self) -> Vec<Location> {
        match self.dialog() {
            Some(Dialog::Upload { .. }) => {
                let there = self.uploads().iter().filter(|it| it.item().is_some());
                there.map(|it| it.place()).collect()
            }
            Some(Dialog::Citations { .. }) => {
                let cited = self.occurrences().into_iter();
                cited.filter_map(|(_, at)| self.cited_at(at.item)).collect()
            }
            Some(Dialog::Answers { .. }) => {
                let shown = self.shown_chat().into_iter();
                let saved = shown.flat_map(|chat| self.kept_answers.saved_of(chat.id));
                let place = |it: &SavedAnswer| self.saved_at(it.item);
                saved.filter_map(place).collect()
            }
            _ => Vec::new(),
        }
    }

    /// Where an item is found that the side which shows cites: in the context that its agent works over.
    pub(crate) fn cited_at(&self, item: ItemId) -> Option<Location> {
        let (_, view) = self.session_shown()?;
        let context = self.shown_chat()?.works_over(view.agent);
        Some(Location::Item { context, item })
    }

    /// Where an analysis is found that an answer of the session which shows was saved as.
    pub(crate) fn saved_at(&self, item: ItemId) -> Option<Location> {
        let context = self.shown_chat()?.context();
        Some(Location::Item { context, item })
    }

    pub(super) fn check_begin_citations(&self) -> Result<(), Refusal> {
        let side = self.shown_side();
        let has_any = side.is_some_and(|(_, lane)| !lane.citations().is_empty());
        has_any.then_some(()).ok_or(Refusal::CitesNothing)
    }

    pub(super) fn begin_citations(&mut self) {
        if let Some((agent, _)) = self.shown_side() {
            self.ask(Dialog::Citations {
                agent,
                names: Names::default(),
                asked: Vec::new(),
            });
        }
    }

    /// The names that the open dialog of citations still lacks. An answer that streams can cite more.
    pub(super) fn cited_read(&self) -> Option<Request> {
        let Some(Dialog::Citations { agent, asked, .. }) = self.dialog() else {
            return None;
        };
        let (_, lane) = self.shown_side().filter(|(shown, _)| shown == agent)?;
        let mut lacking = cited(lane);
        lacking.retain(|item| !asked.contains(item));
        (!lacking.is_empty()).then_some(Request::Cited(lacking))
    }

    pub(super) fn take_cited(&mut self, items: &[ItemId], read: Names) {
        if let Some(Dialog::Citations { names, asked, .. }) = self.dialog_mut() {
            asked.extend(items);
            names.items.extend(read.items);
        }
    }

    pub(super) fn check_begin_answers(&self) -> Result<(), Refusal> {
        if self.shown_side().is_some_and(|(agent, _)| agent.is_some()) {
            return Err(Refusal::MainAnswers);
        }
        let has_any = !self.answers().is_empty();
        has_any.then_some(()).ok_or(Refusal::NoAnswer)
    }
}

/// Whether what the agent said in `turn` can be saved now. The service is told which by the turn's number, and the
/// number of one that has just streamed here was counted here, so it waits until the session is read again.
fn is_savable(turn: &Turn) -> bool {
    turn.created.is_some() && turn.has_answer()
}
