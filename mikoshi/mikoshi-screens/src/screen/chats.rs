//! The chats of every context as they show, the latest first: in the side pane beside a chat, or as a view of their own. The
//! rows are the same in both, each with where it is, when something last happened in it, and whether it waits for a person.

use super::names::offered;
use super::page::{Leave, last_used, refusal};
use super::session::Placed;
use super::{Command, Id, Region, Screen};
use crate::Feed;
use mikoshi_domain::id::SessionId;
use mikoshi_domain::time::Timestamp;
use mikoshi_state::conversations::List;
use mikoshi_state::focus::{Focus, InPane, InView};
use mikoshi_state::kit::list::Rest;
use mikoshi_state::state::State;
use mikoshi_state::view::View;
use native_components::glyph::octicons;
use native_components::{Asks, Entries, Row, Theme, Tone, glyph_button_size, mark_button};
use native_interface::aria::Role;
use native_interface::{Control, Many};
use native_surface::{Job, Point, Rect};
use native_view::{Page, Ui};
use std::borrow::Cow;
use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::rc::Rc;

/// The list in the side pane, by the name that it scrolls under.
pub(super) const CHATS: &str = "chats";
/// What is said while the first of them are read, and where there are none.
const READING: &str = "Reading the chats\u{2026}";
const NONE: &str = "No chats yet.";
/// What is said beside the list while none of it is open, and beside one with nothing in it.
const CHOOSE: &str = "Choose a chat from the list, or start a new one.";
const BEGIN: &str = "Start a new chat to ask about what a context holds.";
/// How wide the field that finds a chat is at least, in em, for words to stand beside it: what it finds one by fits then.
const FIELD: f32 = 20.0;
/// What sets one apart that waits for a decision, and how a tool is told it.
const WAITS: &str = "waiting for you";

/// Where each of the chats goes in the list, kept as long as that is the same.
pub(super) struct Places {
    edition: u64,
    at: HashMap<SessionId, usize>,
}

/// The chats as the rows of a list, with a line that says why in the place of one that can't be read, and the way to more.
pub(super) struct Rows<'a> {
    state: &'a State,
    list: &'a List,
    places: Rc<Places>,
    /// Whether they stand in the side pane.
    is_beside: bool,
    now: Timestamp,
}

impl<'a> Rows<'a> {
    /// `None` where there is no row.
    fn new(
        (state, now): (&'a State, Timestamp),
        places: Rc<Places>,
        is_beside: bool,
    ) -> Option<Self> {
        let rows = Self {
            state,
            list: state.conversations()?,
            places,
            is_beside,
            now,
        };
        (rows.count() > 0).then_some(rows)
    }

    fn session(&self, index: usize) -> Option<SessionId> {
        let entry = self.list.entries().get(index)?.as_ref().ok()?;
        Some(entry.session.id)
    }

    /// The way to more of them, in the last row.
    fn more(&self) -> Focus {
        if self.is_beside {
            Focus::Pane(InPane::MoreChats)
        } else {
            Focus::View(InView::Older)
        }
    }

    fn one(&self, id: SessionId) -> Focus {
        if self.is_beside {
            Focus::Pane(InPane::Chat(id))
        } else {
            Focus::View(InView::Session(id))
        }
    }

    fn focus(&self, index: usize) -> Option<Focus> {
        if index == self.list.entries().len() {
            return Some(self.more());
        }
        self.session(index).map(|id| self.one(id))
    }

    /// Why the chat in this place can't be read.
    fn why(&self, index: usize) -> String {
        let entry = self.list.entries().get(index);
        let why = entry.and_then(|it| it.as_ref().err());
        why.map(ToString::to_string).unwrap_or_default()
    }
}

impl Many<Id, Command> for Rows<'_> {
    fn count(&self) -> usize {
        let has_more = self.state.control(&self.more()).is_some();
        self.list.entries().len() + usize::from(has_more)
    }

    fn id(&self, index: usize) -> Id {
        let own = self.focus(index);
        let own = own.and_then(|it| super::names::name(&it));
        own.unwrap_or(Id::Region(Region::Damaged(index)))
    }

    fn index(&self, id: &Id) -> Option<usize> {
        let is_last = super::names::name(&self.more()).as_ref() == Some(id);
        match id {
            _ if is_last => Some(self.list.entries().len()).filter(|it| *it < self.count()),
            Id::Pane(InPane::Chat(session)) if self.is_beside => {
                self.places.at.get(session).copied()
            }
            Id::View(InView::Session(session)) if !self.is_beside => {
                self.places.at.get(session).copied()
            }
            Id::Region(Region::Damaged(index)) => {
                let entry = self.list.entries().get(*index);
                entry.filter(|it| it.is_err()).map(|_| *index)
            }
            _ => None,
        }
    }

    fn control(&self, index: usize) -> Control<Command> {
        let own = self.focus(index).and_then(|it| self.state.control(&it));
        let Some(own) = own else {
            return Control::inert(self.why(index), Role::Text);
        };
        let listed = self
            .session(index)
            .and_then(|it| self.state.chat_listed(it));
        // What a tool is told after its name is all that a person sees of it.
        let about = listed.map(|it| {
            let place = Some(it.place).filter(|it| !it.is_empty());
            let place = place.map(|it| format!("in {it}"));
            let waits = it.waits.then(|| WAITS.to_owned());
            let all = [
                waits,
                place,
                Some(last_used(self.state, it.active, self.now)),
            ];
            all.into_iter().flatten().collect::<Vec<_>>().join(", ")
        });
        Control {
            refused: refusal(&own.kind).map(ToString::to_string),
            about,
            is_current: self.is_chosen(index),
            ..Control::new(own.label, own.kind.map(offered))
        }
    }

    fn version(&self) -> u64 {
        // A row says the time of today alone, so each day has another.
        let today = self.now.local(self.state.zone()).date_in_words();
        let mut both = std::hash::DefaultHasher::new();
        (self.state.conversations_edition(), today).hash(&mut both);
        both.finish()
    }

    fn stop(&self) -> Option<usize> {
        None
    }

    fn is_passed(&self, index: usize) -> bool {
        self.focus(index).is_none()
    }
}

impl Entries<Id, Command> for Rows<'_> {
    fn entry(&self, index: usize) -> Result<Row, String> {
        let Some(id) = self.session(index) else {
            let more = self.state.control(&self.more());
            let more = more.filter(|_| index == self.list.entries().len());
            let more = more.ok_or_else(|| self.why(index))?;
            let tone = match self.list.rest() {
                Rest::Failed(..) => Tone::Trouble,
                Rest::Reading(_) => Tone::Note,
                Rest::More(_) | Rest::End => Tone::More,
            };
            return Ok(Row::of(tone, more.label));
        };
        let listed = self.state.chat_listed(id).ok_or_else(String::new)?;
        let place = Some(listed.place).filter(|it| !it.is_empty());
        // It goes to the next line whole.
        let active = last_used(self.state, listed.active, self.now).replace(' ', "\u{a0}");
        Ok(Row {
            mark: listed.waits.then(|| (WAITS.to_owned(), Asks::Care)),
            more: place.into_iter().chain([active]).map(Into::into).collect(),
            ..Row::new(listed.name)
        })
    }

    fn is_chosen(&self, index: usize) -> bool {
        let shown = match self.state.view() {
            View::Session(view) => Some(view.session),
            _ => None,
        };
        shown.is_some() && self.session(index) == shown
    }
}

impl<F: Feed> Screen<F> {
    /// Where each of them goes, where they were read.
    fn chat_places(&self) -> Option<Rc<Places>> {
        let state = self.feed.state();
        let list = state.conversations()?;
        let edition = state.conversations_edition();
        let mut kept = self.chats_at.borrow_mut();
        let known = kept.as_ref().filter(|it| it.edition == edition);
        let places = known.map(Rc::clone).unwrap_or_else(|| {
            let entries = list.entries().iter().enumerate();
            let ids = entries.filter_map(|(at, it)| Some((it.as_ref().ok()?.session.id, at)));
            let at = ids.collect();
            Rc::new(Places { edition, at })
        });
        *kept = Some(Rc::clone(&places));
        Some(places)
    }

    /// What stands where there is no row of them. Where nothing was found it says for what, and in which context, for that is
    /// easily forgotten.
    pub(super) fn chats_said(&self) -> Cow<'static, str> {
        let state = self.feed.state();
        if state.finds_no_chat() {
            let words = state.chats_typed().trim();
            return Cow::Owned(match state.chats_within() {
                Some(context) if words.is_empty() => {
                    format!("There are no chats in {context}, nor beneath it.")
                }
                Some(context) => format!(
                    "Nothing was found for \u{201c}{words}\u{201d}. Only {context} and what is beneath it was looked through."
                ),
                None => format!(
                    "Nothing was found for \u{201c}{words}\u{201d}. A chat is found by its name and its context, not yet by what \
                     was said in it."
                ),
            });
        }
        let list = state.conversations();
        Cow::Borrowed(match list.map(|it| (it.entries().is_empty(), it.rest())) {
            None | Some((true, Rest::Reading(_))) => READING,
            Some((true, Rest::End)) => NONE,
            _ => "",
        })
    }

    /// What to do is said beside the list, while none of it is open.
    pub(super) fn chats_ask(&self) -> &'static str {
        if self.chats_said() == NONE || self.feed.state().finds_no_chat() {
            BEGIN
        } else {
            CHOOSE
        }
    }

    /// Declares the list: where a new chat begins, and the rows, in a region of their own.
    pub(super) fn declare_chats<'a>(
        &'a self,
        page: &mut Page<'a, Id, Command>,
        controls: &[Focus],
        (is_beside, leave): (bool, Leave<'_>),
    ) {
        // The rows declare themselves, those too that can't be read, which are no controls of the state's.
        let is_row = |id: &Id| {
            matches!(
                id,
                Id::Pane(InPane::Chat(_) | InPane::MoreChats | InPane::LookInAll)
                    | Id::View(InView::Session(_) | InView::Older | InView::LookInAll)
            )
        };
        let (over, rest) = self.before(controls, is_row);
        self.declare_controls(page, over, leave);
        let has_list = is_beside || !self.feed.state().lists_chats_beside();
        self.declare_said(
            page,
            [
                (Region::ChooseChat, !has_list),
                (
                    Region::Unsought,
                    has_list && self.feed.state().chats_trouble().is_some(),
                ),
                (Region::NoChats, has_list && !self.chats_said().is_empty()),
            ],
        );
        if !has_list {
            return;
        }
        let is_instead = |id: &Id| {
            let instead = [Id::Pane(InPane::LookInAll), Id::View(InView::LookInAll)];
            instead.contains(id)
        };
        let (_, instead) = self.before(rest, is_instead);
        self.declare_controls(page, instead, leave);
        let places = self.chat_places();
        let rows = places.and_then(|it| Rows::new((self.feed.state(), self.now), it, is_beside));
        if let Some(rows) = rows {
            page.open(
                Id::Region(Region::Chats),
                self.region(Region::Chats),
                Vec::new(),
            );
            let list = if is_beside {
                &self.chats
            } else {
                &self.here.items
            };
            list.declare(page, rows);
            page.close();
        }
    }

    /// Shows them in the side pane, under where a new one begins.
    pub(super) fn chats_pane(&mut self, ui: &mut Ui<'_, Id>, pane: Rect) {
        let theme = self.theme.clone();
        let space = theme.space;
        ui.place(&Id::Region(Region::Pane), pane);
        ui.backend.fill(pane, 0.0, theme.bg.raised);
        let inside = pane.inset(space.xs2, space.xs2);
        let mut over = Placed::default();
        let bottom = self.arrange_finding(ui, &theme, (0.0, inside.width()), &mut over);
        let rows = Rect {
            top: inside.top + bottom + space.xs2,
            // The line between the pane and the view is the pane's own last pixel.
            right: pane.right - theme.width.thin,
            ..pane
        };
        self.arrange_none(
            ui,
            &theme,
            (bottom + 2.0 * space.xs2, inside.width()),
            &mut over,
        );
        let (left, top) = (inside.left, inside.top);
        for (id, place) in &over.regions {
            ui.place(id, place.moved(left, top));
        }
        for (at, words) in &over.said {
            ui.backend.text(at.moved(left, top), words, None);
        }
        for (id, mark, place) in &over.marks {
            mark_button(ui, &theme, id, (mark, place.moved(left, top)));
        }
        for (id, place) in &over.controls {
            self.put(ui, id, place.moved(left, top));
        }
        let places = self.chat_places();
        if let Some(own) = places.and_then(|it| Rows::new((self.feed.state(), self.now), it, true))
        {
            ui.place(&Id::Region(Region::Chats), rows);
            self.chats.show(ui, &theme, (rows, space.xs), &own);
        }
    }

    /// Shows them in the main view.
    pub(super) fn show_chats(&mut self, ui: &mut Ui<'_, Id>, theme: &Theme, place: Rect) {
        let margin = self.margin();
        let places = self.chat_places();
        if let Some(rows) =
            places.and_then(|it| Rows::new((self.feed.state(), self.now), it, false))
        {
            self.here.items.show(ui, theme, (place, margin), &rows);
        }
    }

    /// Finds the place of everything in the view of the chats, from the top left of `inside` down: the list, or what stands
    /// there while that is beside it.
    pub(super) fn arrange_chats(
        &mut self,
        ui: &mut Ui<'_, Id>,
        theme: &Theme,
        inside: Rect,
    ) -> Placed {
        let (width, space) = (inside.width(), theme.space);
        let mut placed = Placed::default();
        let heading = Id::View(InView::Top);
        let name = ui.control(&heading).map_or("", |it| it.name.as_str());
        let mut job = Job::new(name, theme.title(theme.size.l));
        job.width = width;
        let words = ui.backend.lay(job);
        let mut top = words.height + space.xs;
        let place = Rect::sized(Point::default(), words.width.ceil(), words.height);
        placed.controls.push((heading, place));
        placed.said.push((Point::default(), words));
        // One place alone says that there is none.
        let has_list = !self.feed.state().lists_chats_beside();
        if has_list {
            top = self.arrange_finding(ui, theme, (top, width), &mut placed) + space.xs;
            top = self.arrange_none(ui, theme, (top, width), &mut placed);
        } else if let Some(words) = self.quietly(ui, theme, Region::ChooseChat, width) {
            let at = Point::new(0.0, top);
            top += words.height + space.xs;
            placed.says(ui, Region::ChooseChat, at, words);
        }
        if has_list {
            let free = inside.height() - top;
            let room = self.room_of_rows(theme, inside, free);
            let places = self.chat_places();
            if let Some(rows) =
                places.and_then(|it| Rows::new((self.feed.state(), self.now), it, false))
            {
                let high = self.here.items.fit(ui, theme, room, &rows);
                let place = Rect::sized(Point::new(-room.2, top), room.0, high);
                top = place.bottom;
                placed.stands(ui, Region::Chats, place);
                placed.items = Some(place);
            }
        }
        placed.bottom = top;
        placed
    }

    /// Finds the place of what stands over the list: the field that narrows it, with what empties that and where a new chat
    /// begins, under it the context that is looked in, and why what a person looks for isn't what shows. Returns its bottom.
    fn arrange_finding(
        &self,
        ui: &mut Ui<'_, Id>,
        theme: &Theme,
        (top, width): (f32, f32),
        placed: &mut Placed,
    ) -> f32 {
        let gap = theme.space.xs2;
        // As narrow as a mark can be, for the room is the field's.
        let mark = glyph_button_size(ui, theme, None);
        let one = |ui: &Ui<'_, Id>, pane, view| {
            let own = [Id::Pane(pane), Id::View(view)];
            own.into_iter().find(|id| ui.control(id).is_some())
        };
        let clear = one(ui, InPane::ClearChats, InView::ClearChats);
        let new = one(ui, InPane::NewChat, InView::NewChat);
        let in_all = one(ui, InPane::ChatsOfAll, InView::ChatsOfAll);
        let rows = [
            (one(ui, InPane::FindChat, InView::FindChat), clear, new),
            (
                one(ui, InPane::ChatsWithin, InView::ChatsWithin),
                in_all,
                None,
            ),
        ];
        let mut bottom = top;
        for (first, removes, new) in rows {
            let mut place = |id: Id, sign, (left, down): (f32, f32), (wide, high)| {
                let place = Rect::sized(Point::new(left, down), wide, high);
                match sign {
                    Some(sign) => placed.marks.push((id, sign, place)),
                    None => placed.controls.push((id, place)),
                }
                place.right + gap
            };
            let removes = removes.map(|id| (id, Some(octicons::X), mark));
            // Its words stand where the field keeps its room beside them, and else a mark alone.
            let new = new.map(|id| {
                let taken = removes.as_ref().map_or(0.0, |_| mark.0 + gap);
                let words = self.size(ui, &id, width);
                let has_room = first.is_none() || width - taken - words.0 - gap >= theme.em(FIELD);
                if has_room {
                    (id, None, words)
                } else {
                    (id, Some(octicons::PLUS), mark)
                }
            });
            let beside: Vec<_> = removes.into_iter().chain(new).collect();
            let taken: f32 = beside.iter().map(|(.., size)| size.0 + gap).sum();
            let first = first.map(|id| {
                let size = self.size(ui, &id, (width - taken).max(1.0));
                (id, None, size)
            });
            let all: Vec<_> = first.into_iter().chain(beside).collect();
            let row = all.iter().map(|(.., size)| size.1).fold(0.0, f32::max);
            if all.is_empty() {
                continue;
            }
            let top = if bottom > top { bottom + gap } else { top };
            let mut left = 0.0;
            for (id, sign, size) in all {
                let down = top + ((row - size.1) / 2.0).round();
                left = place(id, sign, (left, down), size);
            }
            bottom = top + row;
        }
        if let Some(why) = ui.control(&Id::Region(Region::Unsought)) {
            let mut job = Job::new(&*why.name, theme.small(theme.danger.ink));
            job.width = width;
            let words = ui.backend.lay(job);
            let at = Point::new(0.0, bottom + gap);
            bottom = at.y + words.height;
            placed.says(ui, Region::Unsought, at, words);
        }
        bottom
    }

    /// Finds the place of what is said where there is no row, with what to do then, and returns where the rows begin.
    fn arrange_none(
        &self,
        ui: &mut Ui<'_, Id>,
        theme: &Theme,
        (mut top, width): (f32, f32),
        placed: &mut Placed,
    ) -> f32 {
        if let Some(words) = self.quietly(ui, theme, Region::NoChats, width) {
            let at = Point::new(0.0, top);
            top += words.height + theme.space.xs;
            placed.says(ui, Region::NoChats, at, words);
        }
        for id in [Id::Pane(InPane::LookInAll), Id::View(InView::LookInAll)] {
            if ui.control(&id).is_some() {
                let (wide, high) = self.size(ui, &id, width);
                let place = Rect::sized(Point::new(0.0, top), wide, high);
                top = place.bottom + theme.space.xs;
                placed.controls.push((id, place));
            }
        }
        top
    }

    /// Lays out what a region says in quiet words, where the page has it.
    fn quietly(
        &self,
        ui: &mut Ui<'_, Id>,
        theme: &Theme,
        region: Region,
        width: f32,
    ) -> Option<Rc<native_surface::Laid>> {
        let own = ui.control(&Id::Region(region))?;
        let mut job = Job::new(&*own.name, theme.reading(theme.muted));
        job.width = width;
        Some(ui.backend.lay(job))
    }
}
