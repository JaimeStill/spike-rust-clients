//! The messages that stand over the one to send: those that wait for the answer under way, then those that weren't sent,
//! each with what can be done about it.
//!
//! It is a list of its own over the composer, wherever that stands: in a session, over the list of them, and where a
//! session is gone and there is no composer. However many there are, the
//! message to send stays in view: they take half of the room there is at the most, and scroll within it.
//!
//! One that was discarded keeps its place and its height until the person goes on, so that a second press on the same spot
//! finds nothing there.

use super::body::Which;
use super::names::is_beside;
use super::page::Leave;
use super::session::Placed;
use super::{Command, Id, Region, Screen};
use crate::Feed;
use crate::follow::{self, Queued};
use mikoshi_domain::id::SubagentId;
use mikoshi_state::drafts::{Unsent, UnsentId};
use mikoshi_state::focus::{Focus, InView};
use native_components::{Scrolled, Theme, flow, label_size_within};
use native_surface::{Color, Job, Point, Rect};
use native_view::{Page, Ui, width_inside};

/// How many lines of a message show, and how many letters: enough to know it by. All of it is on the clipboard once the
/// person copies it, and in the draft once they take it there.
const BEGINS: (usize, usize) = (4, 300);

/// How many lines of them show at the least.
pub(super) const LEAST: f32 = 4.0;
/// What is said of one that was discarded, in place of why it wasn't sent.
const DISCARDED: &str = "Discarded. It goes for good once you send a message or leave the session.";
/// The same in the list of sessions.
const DISCARDED_IN_LIST: &str =
    "Discarded. It goes for good once you send a message or leave this list.";

/// What a tool is told they are, by which there are.
const UNSENT: &str = "Not sent";
const QUEUED: &str = "Queued messages";
const BOTH: &str = "Queued messages, and those not sent";

/// Why a message stands there.
#[derive(Clone, Copy, PartialEq)]
enum How {
    /// It went wrong.
    Trouble,
    /// It waits for the answer under way.
    Waits,
    /// It waits, and stops that answer at the next step.
    Interrupts,
}

impl How {
    fn ink(self, theme: &Theme) -> Color {
        match self {
            Self::Trouble => theme.danger.ink,
            Self::Waits => theme.muted,
            Self::Interrupts => theme.accent.ink,
        }
    }
}

/// One message as it stands there.
struct Beside {
    region: Region,
    text: String,
    /// Why it stands there.
    why: String,
    /// What that is, by which it shows.
    how: How,
    acts: Vec<Id>,
    /// Where the person has discarded it, the names of the buttons it had. It keeps their room, so that nothing moves under
    /// the press that did it.
    had: Vec<String>,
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

    fn discarded(&self) -> &'static str {
        if self.has_conversation() {
            DISCARDED
        } else {
            DISCARDED_IN_LIST
        }
    }

    /// Why one wasn't sent.
    fn unsent_why(&self, id: UnsentId) -> String {
        let Some(unsent) = self.unsent(id) else {
            return String::new();
        };
        let why = unsent.trouble().of_message();
        match unsent.addressee() {
            Some(whom) => format!("{why} It was written to {whom}."),
            None => why,
        }
    }

    /// What is told of one: its text and why, as they show.
    pub(super) fn unsent_said(&self, id: UnsentId) -> String {
        let text = self.unsent_text(id).unwrap_or_default();
        let is_discarded = self.unsent(id).is_some_and(Unsent::is_discarded);
        let why = if is_discarded {
            self.discarded().to_owned()
        } else {
            self.unsent_why(id)
        };
        format!("{text}\n{why}")
    }

    /// The messages that wait for the answer under way, each with how it waits and whom it was written to, where that is known.
    fn queued(&self) -> Vec<Beside> {
        let state = self.feed.state();
        let to = |agent: Option<SubagentId>| {
            let name = agent.and_then(|agent| state.agent_named(agent));
            name.map_or(String::new(), |name| {
                format!(" \u{b7} To {}", name.within())
            })
        };
        let thread = state.shown_chat().and_then(|chat| chat.thread().shown());
        // Without another agent there is only one that they can be for.
        let has_others =
            thread.is_some_and(|it| !it.workers().is_empty() || !it.unreadable().is_empty());
        let how = |interrupts| {
            if interrupts {
                How::Interrupts
            } else {
                How::Waits
            }
        };
        let said = |interrupts| if interrupts { "Interrupt" } else { "Queued" };
        let queued = follow::queued(state).into_iter().enumerate();
        let queued = queued.map(|(at, it)| {
            let (region, text, why, how) = match it {
                Queued::Waits(it) => {
                    let message = &it.message;
                    let whom = match it.to {
                        _ if !has_others => String::new(),
                        Some(None) => " \u{b7} To the main agent".to_owned(),
                        Some(agent) => to(agent),
                        None => " \u{b7} To which agent isn't known".to_owned(),
                    };
                    let why = format!("{}{whom}", said(message.interrupts));
                    let region = Region::Queued(message.id);
                    (
                        region,
                        beginning(&message.text),
                        why,
                        how(message.interrupts),
                    )
                }
                Queued::Unreadable(it) => {
                    let region = Region::UnreadQueued(at);
                    (
                        region,
                        "Unreadable".to_owned(),
                        it.to_string(),
                        How::Trouble,
                    )
                }
                Queued::Sent(message) => {
                    let whom = match message.agent() {
                        None if has_others => " \u{b7} To the main agent".to_owned(),
                        agent => to(agent),
                    };
                    let why = format!("Sending{whom}");
                    (Region::Queueing, beginning(message.text()), why, How::Waits)
                }
            };
            Beside {
                region,
                text,
                why,
                how,
                acts: Vec::new(),
                had: Vec::new(),
            }
        });
        queued.collect()
    }

    /// What is told of one that waits: its text and how it waits, as they show.
    pub(super) fn queued_said(&self, region: Region) -> String {
        let own = self.queued().into_iter().find(|it| it.region == region);
        own.map_or(String::new(), |it| format!("{}\n{}", it.text, it.why))
    }

    /// What they are, by which there are.
    pub(super) fn beside_name(&self) -> &'static str {
        let has_unsent = self.feed.state().unsent().next().is_some();
        match (self.queued().is_empty(), has_unsent) {
            (true, _) => UNSENT,
            (false, false) => QUEUED,
            (false, true) => BOTH,
        }
    }

    /// Declares them, each before what can be done about it.
    pub(super) fn declare_beside(
        &self,
        page: &mut Page<'_, Id, Command>,
        controls: &[Focus],
        leave: Leave<'_>,
    ) {
        let queued = self.queued();
        if controls.is_empty() && queued.is_empty() {
            return;
        }
        let all = Region::Beside;
        page.open(Id::Region(all), self.region(all), Vec::new());
        self.here.beside.declare(page);
        self.declare_said(page, queued.iter().map(|it| (it.region, true)));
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
            how: How::Trouble,
            region: Region::Unsent(it.id()),
            text: self.unsent_text(it.id()).unwrap_or_default(),
            why: self.unsent_why(it.id()),
            acts: taken(it.id()),
            had: if it.is_discarded() {
                it.acts().into_iter().map(|(_, name)| name).collect()
            } else {
                Vec::new()
            },
        });
        self.queued().into_iter().chain(unsent).collect()
    }

    /// Finds the place of them, this wide, from the top down, where there are any.
    pub(super) fn arrange_beside(
        &self,
        ui: &mut Ui<'_, Id>,
        theme: &Theme,
        width: f32,
    ) -> Option<Placed> {
        let mut placed = Placed::default();
        let (space, gap) = (theme.space, theme.space.xs2);
        // Beside the scroll bar.
        let across = width_inside(width);
        let within = (across - 2.0 * space.xs).max(1.0);
        let mut top = 0.0;
        for beside in self.beside() {
            if top > 0.0 {
                top += gap;
            }
            let is_discarded = !beside.had.is_empty();
            let ink = if is_discarded { theme.muted } else { theme.ink };
            let mut end = top + space.xs2;
            for (said, style, is_why) in [
                (&beside.text, theme.reading(ink), false),
                (&beside.why, theme.small(beside.how.ink(theme)), true),
            ] {
                let mut lay = |said: &str, style| {
                    let mut job = Job::new(said, style);
                    job.width = within;
                    ui.backend.lay(job)
                };
                let words = lay(said, style);
                let mut height = words.height.ceil();
                // How one waits stands beside its words, where these are one line that leaves the room.
                let last = placed.said.last().map(|(at, last)| (*at, last.clone()));
                if let (true, Some((at, last))) = (is_why && beside.how != How::Trouble, last)
                    && last.lines().len() == 1
                    && last.width + space.xs + words.width <= within
                {
                    let left = at.x + last.width.ceil() + space.xs;
                    let down = ((last.height - words.height) / 2.0).round();
                    placed.said.push((Point::new(left, at.y + down), words));
                    continue;
                }
                let words = if is_why && is_discarded {
                    let words = lay(self.discarded(), theme.small(theme.muted));
                    height = height.max(words.height.ceil());
                    words
                } else {
                    words
                };
                placed.said.push((Point::new(space.xs, end), words));
                end += height + space.xs3;
            }
            let sizes: Vec<_> = if is_discarded {
                let had = beside.had.iter();
                had.map(|name| label_size_within(ui, theme, name.as_str(), within))
                    .collect()
            } else {
                let acts = beside.acts.iter();
                acts.map(|id| self.size(ui, id, within)).collect()
            };
            let row = Rect::new(space.xs, end, space.xs + within, end);
            let (mut places, bottom) = flow(row, (gap, gap), sizes);
            if is_discarded && let Some((back, first)) = beside.acts.first().zip(places.first_mut())
            {
                // The first of them is never where Discard was.
                let (wide, high) = self.size(ui, back, within);
                *first = Rect::sized(first.corner(), wide, high);
            }
            placed.controls.extend(beside.acts.into_iter().zip(places));
            let place = Rect::new(0.0, top, across, (bottom + space.xs2).ceil());
            placed.boxes.push(place);
            placed.regions.push((Id::Region(beside.region), place));
            top = place.bottom;
        }
        placed.bottom = top;
        (top > 0.0).then_some(placed)
    }

    /// How high the place of them is, where that is to be this `most`: all of them where they fit, and a few lines at the
    /// least.
    pub(super) fn beside_height(&self, theme: &Theme, beside: &Placed, most: f32) -> f32 {
        let least = theme.reading(theme.ink).line * LEAST;
        beside.bottom.min(most.max(least).floor())
    }

    /// Shows them where they have scrolled to. One that has just come after the others is brought into view, unless the
    /// person is at one of them.
    pub(super) fn show_beside(
        &mut self,
        ui: &mut Ui<'_, Id>,
        theme: &Theme,
        placed: &Placed,
        (left, top): (f32, f32),
    ) {
        let Some((place, beside)) = &placed.beside else {
            self.here.last_beside = None;
            return;
        };
        let view = place.moved(left, top);
        let region = Id::Region(Region::Beside);
        ui.place(&region, view);
        let last = beside.regions.last().cloned();
        let focus = ui.focus().and_then(|id| beside.place(id));
        let reach = theme.focus_reach;
        let focus = focus.map(|it| (it.top - reach, it.bottom + reach));
        let is_new = |(id, _): &(Id, Rect)| self.here.last_beside.as_ref() != Some(id);
        let came = last.as_ref().filter(|last| focus.is_none() && is_new(last));
        let came = came.map(|(id, _)| vec![id.clone()]);
        self.here.last_beside = last.map(|(id, _)| id);
        let scrolled = Scrolled {
            height: beside.bottom,
            focus,
            came,
            find: &|id| {
                let mut regions = beside.regions.iter();
                let (_, place) = regions.find(|(own, _)| own == id)?;
                Some((place.top, place.bottom))
            },
            pieces: &|each| beside.each(0.0, each),
            apart: &[],
        };
        let place = (&region, view, 0.0);
        self.show_body(Which::Beside, ui, theme, place, scrolled, |it, ui, top| {
            it.show_session(ui, theme, beside, (view, top));
        });
    }
}
