//! A session as it shows, and the frame it shares with the list of them ([`super::sessions`]): whose it is, its controls, what was said in it, how it stands, and the message to send, in the
//! web client's order.
//!
//! The conversation has the room the rest leaves, and a few lines at the least. Where the window is lower than that,
//! all of it scrolls as one, as the web client's page does.

use super::agents::AGENT;
use super::controls::count;
use super::decisions::is_decision;
use super::names::{is_below, is_beside};
use super::page::Leave;
use super::page::is_row;
use super::view::Banner;
use super::{Command, Id, Region, Screen, unsent};
use crate::Feed;
use mikoshi_state::chat::Standing;
use mikoshi_state::focus::{Focus, InView};
use mikoshi_state::view::View;
use native_components::glyph::octicons;
use native_components::layout::{Align, Justify, Length, Outline, Part, Places, Room, outline};
use native_components::{
    Sheet, Theme, Wanted, area_height, busy, field_height, glyph_button, glyph_button_size, link,
    mark_button, ring,
};
use native_toolkit::controls::Kind as Does;
use native_toolkit::{Job, Laid, List, Page, Picture, Point, Rect, Segment, Ui};
use std::rc::Rc;

/// How many lines of a message show at the most. The rest scrolls.
const LINES: u16 = 8;
/// How many lines the conversation shows at the least.
const LEAST: f32 = 4.0;

/// What a conversation, or the text in an item, is called.
const TALK: Id = Id::Region(Region::Conversation);
/// The messages over the one to send.
const BESIDE: Id = Id::Region(Region::Beside);
/// How much of it is brought into view as the keyboard goes to it.
const FIRST: f32 = 120.0;

/// The icon of a control that is one, at the end of the session's own row.
fn icon(id: &Id, is_on: bool) -> Option<&'static [Segment]> {
    Some(match id {
        Id::View(InView::Citations) => octicons::QUOTE,
        Id::View(InView::Delete) => octicons::TRASH,
        Id::View(InView::Answers) => octicons::NOTE,
        Id::View(InView::Keep) if is_on => octicons::BOOKMARK_FILL,
        Id::View(InView::Keep) => octicons::BOOKMARK,
        _ => return None,
    })
}

/// Whether a control is one of the tabs between a context's items and its sessions.
fn is_tab(id: &Id) -> bool {
    matches!(id, Id::View(InView::Context | InView::Chat))
}

/// A part of a layout in this client, found by what is there, and measured as it is drawn.
pub(super) type Piece<'a, 'u> = Part<'a, Id, Ui<'u, Id>>;

/// Words, and where they go.
pub(super) type Said = (Point, Rc<Laid>);

/// Where everything of a session goes, from the top of what scrolls.
#[derive(Default)]
pub(super) struct Placed {
    /// Controls that show as any other does.
    pub controls: Vec<(Id, Rect)>,
    pub tabs: Vec<(Id, Rect)>,
    pub glyphs: Vec<(Id, Rect)>,
    /// What is said on one line, whatever it says.
    pub lines: Vec<(Id, Rect)>,
    /// Links in running text.
    pub links: Vec<(Id, Rect)>,
    /// Wide buttons with a glyph alone.
    pub marks: Vec<(Id, &'static [Segment], Rect)>,
    pub said: Vec<Said>,
    /// The pieces of texts of any length. Only those in view are drawn.
    pub pieces: Vec<Said>,
    /// The line beneath the tabs.
    pub rule: f32,
    /// The line over what stands beneath the list.
    pub line: Option<f32>,
    /// The conversation, and the line that says how the session stands.
    pub talk: Option<(Rect, Rect)>,
    /// The calls that wait for a person, under the conversation, which scroll with it.
    pub decisions: Option<Rc<Self>>,
    /// What scrolls with an item's text, over it and under it, and the place of all three.
    pub around: Option<(Rect, Rc<[Self; 2]>)>,
    /// A picture.
    pub picture: Option<(Rect, Picture)>,
    /// The edges of boxes around what is said.
    pub boxes: Vec<Rect>,
    /// The regions whose words are among what is said.
    pub regions: Vec<(Id, Rect)>,
    /// That a message is on its way, where no conversation shows it.
    pub sending: Option<Rect>,
    /// The boxes of the layout it comes from, where a person asked to see them.
    pub outlines: Vec<Outline>,
    /// What scrolls by itself, and the place of it: the sessions.
    pub listed: Option<(Rect, Rc<Placed>)>,
    /// The choice of agent, which scrolls by itself too: the place of it, and how high all of it is.
    pub agents: Option<(Rect, f32)>,
    /// The messages over the one to send, which scroll by themselves too, and the place of them.
    pub beside: Option<(Rect, Rc<Placed>)>,
    /// The place of a context's items or a search's matches, which scroll by themselves too.
    pub items: Option<Rect>,
    pub bottom: f32,
}

impl Placed {
    /// Takes in where the parts of a layout came to stand, each control by the way it shows.
    pub(super) fn of(places: &Places<Id>) -> Self {
        let mut placed = Self {
            said: places.words().collect(),
            bottom: places.height(),
            ..Self::default()
        };
        for (id, place) in places.keyed() {
            let all = match id {
                Id::Region(_) => continue,
                id if *id == AGENT => continue,
                id if is_tab(id) => &mut placed.tabs,
                id if icon(id, false).is_some() => &mut placed.glyphs,
                _ => &mut placed.controls,
            };
            all.push((id.clone(), place));
        }
        placed
    }

    /// Where a control goes that the focus can be on.
    pub(super) fn place(&self, id: &Id) -> Option<Rect> {
        let all = self.controls.iter().chain(&self.tabs);
        let all = all.chain(&self.glyphs).chain(&self.links);
        let mut all = all.map(|(id, place)| (id, place));
        let mut marks = self.marks.iter().map(|(id, _, place)| (id, place));
        all.find(|(own, _)| *own == id)
            .or_else(|| marks.find(|(own, _)| *own == id))
            .map(|(_, place)| *place)
    }

    /// Takes in what `other` has of controls, words and its line, moved down by `down`.
    pub(super) fn append(&mut self, other: Self, down: f32) {
        let moved = |(id, place): (Id, Rect)| (id, place.moved(0.0, down));
        self.controls.extend(other.controls.into_iter().map(moved));
        let marks = other.marks.into_iter();
        self.marks
            .extend(marks.map(|(id, mark, place)| (id, mark, place.moved(0.0, down))));
        let said = other.said.into_iter();
        self.said
            .extend(said.map(|(at, words)| (at.moved(0.0, down), words)));
        self.line = other.line.map(|line| line + down).or(self.line);
    }

    /// Where the part of the view is that has to be in it for a control to be: what scrolls by itself, as a whole. With the
    /// path over a conversation, where a person arrives, that comes too.
    fn part(&self, id: &Id) -> Option<Rect> {
        if let Some((talk, _)) = self.talk {
            let is_talk = *id == TALK || matches!(id, Id::Link(_) | Id::Fold(_));
            if is_talk || is_decision(id) || *id == Id::Region(Region::Decisions) {
                return Some(talk);
            }
            if *id == Id::View(InView::Top) {
                return self.place(id).map(|it| it.join(talk));
            }
        }
        let within = |(place, listed): &(Rect, Rc<Self>)| listed.place(id).map(|_| *place);
        let agents = self.agents.filter(|_| *id == AGENT);
        self.place(id)
            .or_else(|| agents.map(|(place, _)| place))
            .or_else(|| self.listed.as_ref().and_then(within))
            .or_else(|| {
                let (place, beside) = self.beside.as_ref()?;
                let own = beside.place(id)?.moved(place.left, place.top);
                // Where they all have their room they may be higher than the view, and nothing but that scrolls.
                let is_whole = beside.bottom <= place.height();
                Some(if is_whole { own } else { *place })
            })
            .or_else(|| {
                let (place, parts) = self.around.as_ref()?;
                let is_in = *id == TALK || parts.iter().any(|it| it.place(id).is_some());
                is_in.then_some(*place)
            })
            .or_else(|| self.items.filter(|_| is_row(id)))
    }
}

impl<F: Feed> Screen<F> {
    /// Declares a session: its controls, the conversation with how it stands under it, and the message to send.
    pub(super) fn declare_session<'a>(
        &'a self,
        page: &mut Page<'a, Id, Command>,
        controls: &[Focus],
        leave: Leave<'_>,
    ) {
        let (tools, rest) = self.before(controls, |id| is_decision(id) || is_below(id));
        let (decisions, composer) = self.before(rest, is_below);
        for at in tools {
            match at {
                Focus::View(InView::Agent) => self.declare_agents(page, at, leave),
                _ => self.declare_control(page, at, leave),
            }
        }
        self.here.transcript.declare(page, Command::Conversation);
        self.declare_decisions(page, decisions, leave);
        let chat = self.feed.state().shown_chat();
        let is_read = chat.is_some_and(|chat| chat.thread().shown().is_some());
        // Of a side that isn't read yet nobody knows whether it is empty.
        let is_empty = is_read
            && self.here.transcript.conversation().messages().is_empty()
            && !self.has_unread_side();
        self.declare_said(
            page,
            [
                (Region::Empty, is_empty),
                (self.standing_region(), !self.standing().is_empty()),
                (Region::ReadingSide, !self.reading_side().is_empty()),
                (Region::EndedSide, !self.ended_side().is_empty()),
            ],
        );
        let (beside, composer) = self.before(composer, |id| !is_beside(id));
        self.declare_beside(page, beside, leave);
        self.declare_said(page, [(Region::Failure, self.failure().is_some())]);
        self.declare_controls(page, composer, leave);
    }

    /// Shows a session in `view`, its parts within `inside`, under the `banners` where they scroll with it and are `over`
    /// it this high.
    pub(super) fn session(
        &mut self,
        ui: &mut Ui<'_, Id>,
        (view, inside): (Rect, Rect),
        tools: Vec<Id>,
        (banners, over): (&[Banner], f32),
    ) {
        let theme = self.theme.clone();
        let reach = theme.focus_reach;
        let shown = Rect {
            top: inside.top - reach,
            ..view
        };
        let placed = if self.is_nowhere() {
            self.arrange_nowhere(ui, &theme, inside.width(), tools)
        } else if self.item().is_some() {
            self.arrange_item(ui, &theme, inside, tools)
        } else if self.has_items() {
            self.arrange_items(ui, &theme, inside, tools)
        } else if self.has_search() {
            self.arrange_search(ui, &theme, inside, tools)
        } else if self.has_sessions() {
            self.arrange_sessions(ui, &theme, inside, tools)
        } else {
            self.arrange(ui, &theme, inside, tools)
        };
        let focus = ui.focus().and_then(|id| placed.part(id));
        let focus = focus.map(|it| {
            // What is higher than the view shows from its top.
            let bottom = (it.bottom + 2.0 * reach).min(it.top + shown.height());
            (over + it.top, over + bottom)
        });
        let main = Id::Region(Region::View);
        ui.place(&main, shown);
        let height = over + placed.bottom + 2.0 * reach;
        let top = self
            .here
            .scrolled
            .settle(ui, &theme, shown, height, focus, None)
            + reach;
        ui.within(shown, |ui| {
            if over > 0.0 {
                self.show_banners(ui, banners, inside, top);
            }
            let top = top + over;
            self.show_session(ui, &theme, &placed, (inside, top));
            self.show_listed(ui, &theme, &placed, (inside.left, top));
            self.show_agents(ui, &theme, &placed, (inside.left, top));
            self.show_beside(ui, &theme, &placed, (inside.left, top));
            if let Some((place, parts)) = &placed.around {
                self.show_text(ui, &theme, place.moved(inside.left, top), parts);
            }
            if let Some(place) = placed.items {
                let place = place.moved(inside.left, top);
                if self.has_search() {
                    self.show_matches(ui, &theme, place);
                } else {
                    self.show_items(ui, &theme, place);
                }
            }
        });
        self.here.scrolled.frame(ui, &theme, &main, (shown, reach));
    }

    /// The tab of what shows: the context's items, or its sessions. An item is neither, nor a search, as in the web client.
    pub(super) fn current_tab(&self) -> Option<Id> {
        let tab = match self.feed.state().view() {
            View::Item(_) | View::Search(_) => return None,
            View::Context(_) => InView::Context,
            _ => InView::Chat,
        };
        Some(Id::View(tab))
    }

    /// The context's path over the tabs, which are each view's of a context.
    fn mast<'a, 'u>(&self, ui: &Ui<'u, Id>, theme: &Theme, tabs: Vec<Id>) -> Piece<'a, 'u> {
        // Until the path is read, the heading's own words stand there, or none where the heading has its own place.
        let path = ui.control(&Id::Region(Region::Path));
        let path = path.or_else(|| ui.control(&Id::View(InView::Top)));
        let is_blank = (self.has_items() || self.has_search() || self.item().is_some())
            && self.feed.state().path_said().is_none();
        let path = path.map(|path| {
            let said = if is_blank { " " } else { &path.name };
            let words = Part::words(Job::new(said, theme.reading(theme.muted)));
            words.key(Id::View(InView::Top)).align_self(Align::Start)
        });
        let (ink, under) = (theme.ink, 2.0 * theme.space.xs3 + theme.width.thick);
        let style = theme.reading(ink);
        let tabs = tabs.into_iter().map(|id| {
            let style = style.clone();
            Part::measured(id.clone(), move |ui: &mut Ui<'u, Id>, _| {
                let name = ui.control(&id).map(|it| it.name).unwrap_or_default();
                let words = ui.words(&name, style.clone());
                (words.width.ceil(), (words.height + under).ceil())
            })
        });
        let tabs = Part::row().gap(theme.space.xs).with(tabs);
        Part::column().gap(theme.space.xs).with(path).with([tabs])
    }

    /// Finds the place of the context's path and of the tabs, and gives back the rest of the `tools`. What follows starts
    /// `space.xs` beneath the line.
    pub(super) fn masthead(
        &self,
        ui: &mut Ui<'_, Id>,
        theme: &Theme,
        width: f32,
        tools: Vec<Id>,
    ) -> (Placed, Vec<Id>) {
        let (tabs, rest) = tools.into_iter().partition(is_tab);
        let places = self.mast(ui, theme, tabs).lay(ui, width);
        let mut placed = Placed::of(&places);
        placed.rule = places.height();
        placed.bottom = placed.rule;
        (placed, rest)
    }

    /// A control as a part of a layout: one that fills its row, or one as wide as its name, which breaks where there is less
    /// room.
    pub(super) fn part<'a, 'u>(&'a self, ui: &Ui<'u, Id>, id: Id) -> Piece<'a, 'u> {
        let kind = ui.control(&id).map(|it| it.kind);
        let fills = matches!(
            kind,
            Some(Does::Choice { .. } | Does::Field { .. } | Does::Area { .. } | Does::Lines)
        );
        let key = id.clone();
        let part = Part::measured(key, move |ui, room| self.size(ui, &id, room.width()));
        let part = part.min_width(0.0);
        if fills {
            part.width(Length::Share(1.0))
        } else {
            part
        }
    }

    /// The session's own row: what is chosen at its start, and what is a glyph at its end.
    fn tools<'a, 'u>(&'a self, ui: &mut Ui<'u, Id>, theme: &Theme, ids: Vec<Id>) -> Piece<'a, 'u> {
        let gap = theme.space.xs2;
        let size = glyph_button_size(ui, theme, None);
        let ids = ids.into_iter().filter(|id| *id != Id::View(InView::Top));
        let (glyphs, plain): (Vec<_>, Vec<_>) = ids.partition(|id| icon(id, false).is_some());
        let line = field_height(theme, 1, false);
        let plain = plain.into_iter().map(|id| match id {
            AGENT => Part::sized(AGENT, (0.0, line)).width(Length::Share(1.0)),
            id => self.part(ui, id),
        });
        let start = Part::row().wrap().gap(gap).align_items(Align::Center);
        let start = start.flex_share(1.0).with(plain);
        let end = (!glyphs.is_empty()).then(|| {
            let glyphs = glyphs.into_iter().map(|id| Part::sized(id, size));
            Part::row().gap(gap).shrink(0.0).with(glyphs)
        });
        let row = Part::row().gap(gap).align_items(Align::Start);
        row.with([start]).with(end)
    }

    /// Finds the place of everything of a session, from the top left of `inside` down. The conversation and the messages over
    /// the one to send share what the rest leaves.
    fn arrange(&self, ui: &mut Ui<'_, Id>, theme: &Theme, inside: Rect, tools: Vec<Id>) -> Placed {
        let (width, high) = (inside.width(), inside.height());
        let (gap, close) = (theme.space.xs2, theme.space.xs3);
        let line = theme.reading(theme.ink).line;
        let status = Id::Region(self.standing_region());
        let (tabs, tools) = tools.into_iter().partition(is_tab);
        let beside = self.arrange_beside(ui, theme, width);
        let (composer, is_written) = self.compose(ui, theme, high);

        // What is higher than the view scrolls with it, so that they show whole within it even then.
        let least = (line * LEAST + 2.0 * theme.space.xs).min(high - theme.focus_reach);
        let talk = Part::open(TALK).flex_share(1.0).min_height(least);
        // How it stands breaks where the words are wider than the window, at the largest text.
        let said = self.stands_on_its_line(ui);
        let one = theme.small(theme.muted).line;
        let stands = Part::measured(status.clone(), move |ui, room| {
            let words = stands(ui, theme, &said, room.width());
            (0.0, words.height.ceil().max(one))
        });
        let waiting = beside.as_ref().map(|beside| {
            let part = Part::open(BESIDE).margin_bottom(gap);
            if is_written {
                // Half of the room at the most, and a few lines of them at the least.
                let least = beside.bottom.min(line * unsent::LEAST);
                part.flex_share(1.0)
                    .min_height(least)
                    .max_height(beside.bottom)
            } else {
                part.height(beside.bottom)
            }
        });
        let failure = failed(ui, theme, Region::Failure, width);
        let page = Part::column().min_height(high).with([
            self.mast(ui, theme, tabs).margin_bottom(theme.space.xs),
            self.tools(ui, theme, tools).margin_bottom(gap),
            talk.margin_bottom(close),
            stands.margin_bottom(close),
        ]);
        let page = page.with(waiting);
        let page = page.with(failure.map(|it| Part::laid(it).margin_bottom(gap)));
        let places = page.with([composer]).lay(ui, width);

        let mut placed = Placed::of(&places);
        placed.outlines = self.outlines(&places).collect();
        placed.rule = placed.tabs.last().map_or(0.0, |(_, tab)| tab.bottom);
        placed.agents = places.get(&AGENT).map(|place| {
            let within = Self::agents_within(place).width();
            (place, self.size(ui, &AGENT, within).1)
        });
        placed.talk = places.get(&TALK).zip(places.get(&status));
        placed.beside = places.get(&BESIDE).zip(beside.map(Rc::new));
        placed.decisions = self.arrange_decisions(ui, theme, width).map(Rc::new);
        placed
    }

    /// The boxes of a layout, where they are to show.
    pub(super) fn outlines(&self, places: &Places<Id>) -> impl Iterator<Item = Outline> {
        let shown = self.shows_boxes.then(|| places.outlines());
        shown.into_iter().flatten()
    }

    /// The message to send, with its button beside it at the bottom, and whether there is any of it. It is no higher than
    /// `most`, so that the field shows whole, and with it the caret, which the field itself keeps in view.
    fn compose<'a, 'u>(
        &'a self,
        ui: &mut Ui<'u, Id>,
        theme: &'a Theme,
        most: f32,
    ) -> (Piece<'a, 'u>, bool) {
        let ids = self.ids(|id| is_below(id) && !is_beside(id));
        let is_there = !ids.is_empty();
        // Room for the ring around what has the keyboard, as the web's has.
        let around = theme.focus_reach;
        // As wide as the widest, and as either name, so that the field stays as wide when Stop takes Send's place.
        let either = ["Send", "Stop"].map(|name| native_components::label_size(ui, theme, name).0);
        let is_field = |id: &Id| *id == Id::View(InView::Message);
        let buttons = ids.iter().filter(|id| !is_field(id));
        let own: Vec<f32> = buttons.map(|id| self.size(ui, id, 0.0).0).collect();
        let wide = own.into_iter().chain(either).fold(0.0, f32::max);
        let fits = |lines: &u16| field_height(theme, *lines, false) <= most - 2.0 * around;
        let lines = (1..=LINES).rev().find(fits).unwrap_or(1);
        let parts = ids.into_iter().map(|id| {
            if !is_field(&id) {
                let (_, high) = self.size(ui, &id, 0.0);
                return Part::sized(id, (wide, high)).shrink(0.0);
            }
            let field = Part::measured(id, move |ui, room: Room| {
                let draft = self.feed.state().draft();
                (0.0, area_height(ui, theme, draft, room.width(), lines))
            });
            field.flex_share(1.0).align_self(Align::Stretch)
        });
        let row = Part::row().padding(around, around).gap(theme.space.xs2);
        let row = row.align_items(Align::End).justify_content(Justify::End);
        (row.with(parts), is_there)
    }

    /// Where the message to send and its button go, and how high they are.
    pub(super) fn composer(
        &self,
        ui: &mut Ui<'_, Id>,
        theme: &Theme,
        (width, most): (f32, f32),
    ) -> (Vec<(Id, Rect)>, f32) {
        let places = self.compose(ui, theme, most).0.lay(ui, width);
        let keyed = places.keyed().map(|(id, place)| (id.clone(), place));
        (keyed.collect(), places.height())
    }

    /// Shows everything where it was placed, moved to where the view has scrolled.
    pub(super) fn show_session(
        &mut self,
        ui: &mut Ui<'_, Id>,
        theme: &Theme,
        placed: &Placed,
        (inside, top): (Rect, f32),
    ) {
        let left = inside.left;
        let at = |place: &Rect| place.moved(left, top);
        if let Some(line) = placed.line {
            let line = Rect::new(
                left,
                top + line,
                inside.right,
                top + line + theme.width.thin,
            );
            ui.backend.fill(line, 0.0, theme.rule);
        }
        if let Some((place, picture)) = &placed.picture {
            let place = at(place);
            ui.place(&Id::Region(Region::Picture), place);
            ui.backend.picture(place, picture);
        }
        for (id, place) in &placed.regions {
            ui.place(id, at(place));
        }
        for place in &placed.boxes {
            let (round, thin) = (theme.radius.s, theme.width.thin);
            ui.backend.edge(at(place), round, thin, theme.rule);
        }
        for (id, mark, place) in &placed.marks {
            mark_button(ui, theme, id, (mark, at(place)));
        }
        for (place, words) in &placed.said {
            ui.backend.text(place.moved(left, top), words, None);
        }
        for (place, words) in &placed.pieces {
            let corner = place.moved(left, top);
            if ui.shows(Rect::sized(corner, words.width, words.height)) {
                ui.backend.text(corner, words, None);
            }
        }
        for (id, place) in &placed.lines {
            self.show_line(ui, theme, id, at(place));
        }
        for (id, place) in &placed.links {
            link(ui, theme, id, at(place));
        }
        for (id, place) in &placed.controls {
            if *id == Id::View(InView::Top) {
                // Its words are among what is said: of a session the path stands there, as in the web client.
                ui.place(id, at(place));
                if ui.is_marked(id) {
                    ring(ui, theme, at(place));
                }
            } else {
                self.put(ui, id, at(place));
                if *id == Id::View(InView::Filters) {
                    count(ui, theme, self.filters_applied(), at(place));
                }
            }
        }
        let current = self.current_tab();
        for (id, place) in &placed.tabs {
            tab(ui, theme, id, at(place), Some(id) == current.as_ref());
        }
        // What scrolls by itself has none.
        let is_whole = !placed.tabs.is_empty();
        let rule = Rect::new(
            left,
            top + placed.rule - theme.width.thin,
            inside.right,
            top + placed.rule,
        );
        if is_whole {
            ui.backend.fill(rule, 0.0, theme.rule);
        }
        for (id, place) in &placed.tabs {
            if Some(id) == current.as_ref() {
                let place = at(place);
                let under = Rect {
                    top: place.bottom - theme.width.thick,
                    ..place
                };
                ui.backend.fill(under, 0.0, theme.accent.stroke);
            }
        }
        for (id, place) in &placed.glyphs {
            let kind = ui.control(id).map(|it| it.kind);
            let is_on = matches!(kind, Some(Does::Check { checked: true, .. }));
            if let Some(icon) = icon(id, is_on) {
                glyph_button(ui, theme, id, (icon, None), at(place));
            }
        }
        if let Some(line) = &placed.sending {
            let said = ui.control(&Id::Region(Region::Sending));
            let said = said.map(|it| it.name).unwrap_or_default();
            say(ui, theme, at(line), (&said, true));
        }
        outline(ui, theme, &placed.outlines, Point::new(left, top));
        let Some((talk, status)) = &placed.talk else {
            return;
        };
        let talk = at(talk);
        self.show_talk(ui, theme, talk, placed.decisions.as_deref());
        ui.backend
            .edge(talk, theme.radius.s, theme.width.thin, theme.rule);
        if let Some(empty) = ui.control(&Id::Region(Region::Empty)) {
            let mut job = Job::new(&empty.name, theme.reading(theme.muted));
            job.width = (talk.width() - 2.0 * theme.space.s).max(1.0);
            let words = ui.backend.lay(job);
            let corner = talk.corner().moved(theme.space.s, theme.space.xs);
            ui.within(talk, |ui| ui.backend.text(corner, &words, None));
        }
        self.show_standing(ui, theme, at(status));
    }

    /// Shows the conversation, with the calls that wait for a person at its end. Where a person reads on at the end the first
    /// of those comes into view as it comes, from its top, and they find what it asks before what answers it.
    fn show_talk(
        &mut self,
        ui: &mut Ui<'_, Id>,
        theme: &Theme,
        view: Rect,
        decisions: Option<&Placed>,
    ) {
        let first = self.first_card();
        let under = decisions.map_or(0.0, |it| it.bottom);
        let was_at_end = self.here.transcript.is_at_end();
        // Until the session is read nobody knows which calls wait.
        let chat = self.feed.state().shown_chat();
        let is_read = chat.is_some_and(|chat| chat.thread().shown().is_some());
        let (due, goes_on) = match is_read {
            true => self.here.cards.turn_to(first, was_at_end),
            false => (None, false),
        };
        if goes_on {
            self.here.transcript.follow();
        }
        if self.here.cards.is_due() {
            ui.backend.wake();
        }
        let Some(decisions) = decisions else {
            self.here.transcript.show(ui, theme, view);
            return;
        };
        let (top, bottom) = self.here.transcript.span();
        let over = bottom - top;
        let reach = theme.focus_reach;
        let focus = ui.focus().and_then(|id| {
            let mut place = decisions.place(id)?;
            // What an approval for always adds is said between the choice and its box, and is read before that is pressed. The
            // box itself comes first, and of those words as much as there is room for over it.
            if let Id::View(InView::Always(ask)) = id {
                let words = decisions.place(&Id::View(InView::Verdict(*ask)))?.bottom;
                let highest = place.bottom + 2.0 * reach - view.height();
                place.top = words.max(highest).min(place.top);
            }
            Some(place)
        });
        let focus = focus.map(|it| (over + it.top - reach, over + it.bottom + reach));
        let came = due.map(|share| (over, over + under.min(view.height() * share)));
        let transcript = &mut self.here.transcript;
        self.here
            .held
            .keep(ui, view, (over + under, focus), |ui, _, wanted| {
                let wanted = came.or(wanted);
                let sheet = Sheet {
                    under,
                    wanted: wanted.map(|(top, bottom)| Wanted::Part(top, bottom)),
                    ..Sheet::default()
                };
                transcript.show_in(ui, theme, view, sheet).0
            });
        let (_, bottom) = self.here.transcript.span();
        ui.within(view, |ui| {
            self.show_session(ui, theme, decisions, (view, bottom));
        });
    }

    /// Shows how the session stands on its one line, with the mark of what is under way.
    fn show_standing(&self, ui: &mut Ui<'_, Id>, theme: &Theme, line: Rect) {
        let state = self.feed.state();
        let is_busy = match state.view() {
            View::Session(view) => matches!(
                state.standing(view.session),
                Standing::Sending | Standing::Answering
            ),
            _ => false,
        };
        let said = self.stands_on_its_line(ui);
        say(ui, theme, line, (&said, is_busy));
    }

    /// How the session stands, and what is said of the sub-agent whose side shows, one after the other.
    fn stands_on_its_line(&self, ui: &Ui<'_, Id>) -> String {
        let regions = [
            self.standing_region(),
            Region::ReadingSide,
            Region::EndedSide,
        ];
        let said = regions.map(|it| ui.control(&Id::Region(it)).map(|it| it.name));
        let said = said.into_iter().flatten().filter(|it| !it.is_empty());
        said.collect::<Vec<_>>().join(" ")
    }

    /// Shows the text of an item in its box, with the rest of the item over it and under it.
    fn show_text(
        &mut self,
        ui: &mut Ui<'_, Id>,
        theme: &Theme,
        view: Rect,
        [over, under]: &[Placed; 2],
    ) {
        ui.place(&Id::Region(Region::Listed), view);
        let reach = theme.focus_reach;
        let (top, bottom) = self.here.transcript.span();
        let focus = ui.focus().and_then(|id| {
            if *id == TALK {
                // Its first lines are enough.
                return Some((over.bottom, over.bottom + FIRST));
            }
            let under = || Some(under.place(id)?.moved(0.0, over.bottom + bottom - top));
            over.place(id)
                .or_else(under)
                .map(|it| (it.top - reach, it.bottom + reach))
        });
        let is_itself = ui.focus() == Some(&TALK);
        let height = over.bottom + under.bottom;
        let transcript = &mut self.here.transcript;
        let held = &mut self.here.listed.held;
        held.keep(ui, view, (height, focus), |ui, _, wanted| {
            let sheet = Sheet {
                over: over.bottom,
                under: under.bottom,
                inset: reach,
                wanted: wanted.map(|(top, bottom)| match is_itself {
                    true => Wanted::Itself(FIRST),
                    false => Wanted::Part(top, bottom),
                }),
            };
            transcript.show_in(ui, theme, view, sheet).0 - over.bottom
        });
        let (top, bottom) = self.here.transcript.span();
        let (within, _) = List::<u8, ()>::divide(view);
        ui.within(view, |ui| {
            let place = Rect::new(view.left + reach, top, within.right - reach, bottom);
            let (round, thin) = (theme.radius.s, theme.width.thin);
            ui.backend.edge(place, round, thin, theme.rule);
            self.show_session(ui, theme, over, (view, top - over.bottom));
            self.show_session(ui, theme, under, (view, bottom));
        });
    }

    /// Shows the sessions, or what else scrolls by itself, where they have scrolled to.
    fn show_listed(
        &mut self,
        ui: &mut Ui<'_, Id>,
        theme: &Theme,
        placed: &Placed,
        (left, top): (f32, f32),
    ) {
        let Some((place, listed)) = &placed.listed else {
            return;
        };
        let view = place.moved(left, top);
        let region = Id::Region(Region::Listed);
        ui.place(&region, view);
        let focus = ui.focus().and_then(|id| listed.place(id));
        let reach = theme.focus_reach;
        let focus = focus.map(|it| (it.top - reach, it.bottom + reach));
        let top = self
            .here
            .listed
            .settle(ui, theme, view, listed.bottom, focus, None);
        ui.within(view, |ui| {
            self.show_session(ui, theme, listed, (view, top));
        });
        self.here.listed.frame(ui, theme, &region, (view, 0.0));
    }
}

/// How high what scrolls by itself within the view is: the `room` there is for it, but `least`, where that itself shows
/// whole within `inside` with the focus's `reach` over it, for the view scrolls then as well. There may be no room at all.
pub(super) fn fit(reach: f32, inside: Rect, room: f32, least: f32) -> f32 {
    let most = inside.height() - reach;
    room.max(least.min(most)).floor().max(0.0)
}

/// Lays out how something stands, with room before it for the mark of what is under way.
fn stands(ui: &mut Ui<'_, Id>, theme: &Theme, said: &str, width: f32) -> Rc<Laid> {
    let style = theme.small(theme.muted);
    let mut job = Job::new(said, style.clone());
    job.width = (width - style.line - theme.space.xs3).max(1.0);
    ui.backend.lay(job)
}

/// Says how something stands, with the mark of what is under way.
fn say(ui: &mut Ui<'_, Id>, theme: &Theme, line: Rect, (said, is_busy): (&str, bool)) {
    if said.is_empty() {
        return;
    }
    let time = ui.time();
    let mut left = line.left;
    if is_busy {
        let middle = Point::new(left, line.center().y);
        left += busy(ui.backend, theme, middle, time) + theme.space.xs3;
    }
    let words = stands(ui, theme, said, line.width());
    ui.within(line, |ui| {
        ui.backend.text(Point::new(left, line.top), &words, None);
    });
}

/// Why something failed, laid out this wide.
pub(super) fn failed(
    ui: &mut Ui<'_, Id>,
    theme: &Theme,
    region: Region,
    width: f32,
) -> Option<Rc<Laid>> {
    let failure = ui.control(&Id::Region(region))?;
    let mut job = Job::new(&failure.name, theme.reading(theme.danger.ink));
    job.width = width;
    Some(ui.backend.lay(job))
}

/// Shows a link as a tab.
fn tab(ui: &mut Ui<'_, Id>, theme: &Theme, id: &Id, place: Rect, is_current: bool) {
    let Some(control) = ui.control(id) else {
        return;
    };
    ui.place(id, place);
    let color = if is_current {
        theme.ink
    } else {
        theme.primary.ink
    };
    let words = ui.words(&control.name, theme.reading(color));
    let at = place.corner().moved(0.0, theme.space.xs3);
    ui.backend.text(at, &words, None);
    if ui.is_marked(id) {
        ring(ui, theme, place);
    }
}

#[cfg(test)]
mod tests {
    use super::{Rect, fit};

    #[test]
    fn what_scrolls_by_itself_is_never_lower_than_nothing() {
        let inside = |high| Rect::new(0.0, 0.0, 390.0, high);
        assert_eq!(fit(4.0, inside(500.0), 300.0, 120.0), 300.0);
        assert_eq!(fit(4.0, inside(500.0), -20.0, 120.0), 120.0);
        assert_eq!(fit(4.0, inside(100.0), -20.0, 120.0), 96.0);
        assert_eq!(fit(4.0, inside(3.0), -97.0, 120.0), 0.0);
    }
}
