//! The messages that stand over the one to send, each with what can be done about it: those that weren't sent.
//!
//! It is a list of its own over the composer, wherever that stands: in a session, over the list of them, and where a
//! session is gone and there is no composer. What else waits there joins it as [`Beside`]s.

use super::names::is_beside;
use super::page::Leave;
use super::session::Placed;
use super::{Command, Id, Region, Screen};
use crate::Feed;
use mikoshi_state::drafts::{Unsent, UnsentId};
use mikoshi_state::focus::{Focus, InView};
use native_components::{Theme, flow};
use native_toolkit::{Job, Page, Point, Rect, Ui};

/// How many lines of a message show, and how many letters: enough to know it by. All of it is in the draft once the person
/// takes it there.
const BEGINS: (usize, usize) = (4, 300);

/// One message as it stands there.
struct Beside {
    region: Region,
    text: String,
    /// Why it stands there.
    why: String,
    acts: Vec<Id>,
}

/// The beginning of a text, which says where it goes on.
fn beginning(text: &str) -> String {
    let (lines, letters) = BEGINS;
    let broken = text.match_indices('\n').nth(lines - 1).map(|(at, _)| at);
    let long = text.char_indices().nth(letters).map(|(at, _)| at);
    let end = broken.into_iter().chain(long).min();
    match end.and_then(|end| text.get(..end)) {
        Some(begins) => format!("{}\u{2026}", begins.trim_end()),
        None => text.to_owned(),
    }
}

impl<F: Feed> Screen<F> {
    fn unsent(&self, id: UnsentId) -> Option<&Unsent> {
        self.feed.state().unsent().find(|it| it.id() == id)
    }

    /// What shows of the text of one. Of a session that is gone that is all, since no draft can take it.
    pub(super) fn unsent_text(&self, id: UnsentId) -> Option<String> {
        let unsent = self.unsent(id)?;
        Some(if unsent.is_homeless() {
            unsent.text().to_owned()
        } else {
            beginning(unsent.text())
        })
    }

    /// Why one wasn't sent.
    fn unsent_why(&self, id: UnsentId) -> String {
        let why = self.unsent(id).map(|it| it.trouble().of_message());
        why.map(|it| it.to_string()).unwrap_or_default()
    }

    /// What is told of one: its text and why, as they show.
    pub(super) fn unsent_said(&self, id: UnsentId) -> String {
        let text = self.unsent_text(id).unwrap_or_default();
        format!("{text}\n{}", self.unsent_why(id))
    }

    /// Declares them, each before what can be done about it.
    pub(super) fn declare_beside(
        &self,
        page: &mut Page<'_, Id, Command>,
        controls: &[Focus],
        leave: Leave<'_>,
    ) {
        if controls.is_empty() {
            return;
        }
        let all = Region::Beside;
        page.open(Id::Region(all), self.region(all), Vec::new());
        let mut last = None;
        for at in controls {
            if let Focus::View(InView::Unsent(id, _)) = at {
                let is_next = last.replace(*id) != Some(*id);
                self.declare_said(page, [(Region::Unsent(*id), is_next)]);
            }
            self.declare_control(page, at, leave);
        }
        page.close();
    }

    /// The messages there are, in the order they show.
    fn beside(&self) -> Vec<Beside> {
        let mut acts = self.ids(is_beside);
        let mut taken = |own: UnsentId| {
            let is_own = |id: &mut Id| matches!(id, Id::View(InView::Unsent(id, _)) if *id == own);
            acts.extract_if(.., is_own).collect()
        };
        let unsent = self.feed.state().unsent();
        let unsent = unsent.map(|it| Beside {
            region: Region::Unsent(it.id()),
            text: self.unsent_text(it.id()).unwrap_or_default(),
            why: self.unsent_why(it.id()),
            acts: taken(it.id()),
        });
        unsent.collect()
    }

    /// Finds the place of them, this wide, from the top down. Where there is none its bottom is 0.
    pub(super) fn arrange_beside(&self, ui: &mut Ui<'_, Id>, theme: &Theme, width: f32) -> Placed {
        let mut placed = Placed::default();
        let (space, gap) = (theme.space, theme.space.xs2);
        let within = (width - 2.0 * space.xs).max(1.0);
        let mut top = 0.0;
        for beside in self.beside() {
            if top > 0.0 {
                top += gap;
            }
            let mut end = top + space.xs2;
            let text = (beside.text, theme.reading(theme.ink));
            let why = (beside.why, theme.small(theme.danger.ink));
            for (said, style) in [text, why] {
                let mut job = Job::new(said, style);
                job.width = within;
                let words = ui.backend.lay(job);
                let height = words.height.ceil();
                placed.said.push((Point::new(space.xs, end), words));
                end += height + space.xs3;
            }
            let sizes: Vec<_> = beside
                .acts
                .iter()
                .map(|id| self.size(ui, id, within))
                .collect();
            let row = Rect::new(space.xs, end, space.xs + within, end);
            let (places, bottom) = flow(row, (gap, gap), sizes);
            placed.controls.extend(beside.acts.into_iter().zip(places));
            let place = Rect::new(0.0, top, width, (bottom + space.xs2).ceil());
            placed.boxes.push(place);
            placed.regions.push((Id::Region(beside.region), place));
            top = place.bottom;
        }
        if top > 0.0 {
            let all = Rect::new(0.0, 0.0, width, top);
            placed.regions.insert(0, (Id::Region(Region::Beside), all));
        }
        placed.bottom = top;
        placed
    }
}
