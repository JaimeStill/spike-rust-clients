//! What a session that shows can be looked through for: the places it cites, and the answers to save.

use mikoshi_domain::chat::thread::Lane;
use mikoshi_domain::chat::turn::{Author, Part, Turn};
use mikoshi_domain::id::{ItemId, SubagentId};
use mikoshi_domain::occurrence::Occurrence;

use super::{State, is_savable};
use crate::command::Refusal;
use crate::dialog::Dialog;
use crate::focus::cited;
use crate::location::Location;
use crate::request::{Names, Request};
use crate::view::View;

impl State {
    /// The side of the session that shows.
    fn shown_side(&self) -> Option<(Option<SubagentId>, &Lane)> {
        let View::Session(view) = self.view() else {
            return None;
        };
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
        let lane = self.shown_chat().and_then(|chat| {
            let thread = chat.thread.shown()?;
            thread.lane(None)
        });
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
                let context = self.selected;
                let cited = self.occurrences().into_iter();
                let link = |(_, at): (_, &Occurrence)| Location::Item {
                    context,
                    item: at.item,
                };
                cited.map(link).collect()
            }
            _ => Vec::new(),
        }
    }

    pub(super) fn check_begin_citations(&self) -> Result<(), Refusal> {
        let side = self.shown_side();
        let has_any = side.is_some_and(|(_, lane)| !lane.citations().is_empty());
        has_any.then_some(()).ok_or(Refusal::NotThere)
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
        let has_any = !self.answers().is_empty();
        has_any.then_some(()).ok_or(Refusal::NotThere)
    }
}

/// How an answer begins, to tell it from the others.
pub(crate) fn beginning(turn: &Turn) -> String {
    const SHOWN: usize = 60;
    let said = turn.parts.iter().flatten().find_map(|part| match part {
        Part::Said {
            by: Author::Agent,
            text,
            ..
        } if !text.trim().is_empty() => Some(text),
        _ => None,
    });
    let words: Vec<&str> = said
        .into_iter()
        .flat_map(|it| it.split_whitespace())
        .collect();
    let line = words.join(" ");
    let mut shown: String = line.chars().take(SHOWN).collect();
    if shown.len() < line.len() {
        shown.push('\u{2026}');
    }
    shown
}
