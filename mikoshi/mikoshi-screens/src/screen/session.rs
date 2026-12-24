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
use super::{Command, Id, Region, Screen};
use crate::Feed;
use mikoshi_state::chat::Standing;
use mikoshi_state::focus::{Focus, InView};
use mikoshi_state::view::View;
use native_components::glyph::octicons;
use native_components::{
    Sheet, Theme, Wanted, area_height, busy, field_height, flow, glyph_button, glyph_button_size,
    link, mark_button, ring,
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

    /// Finds the place of the context's path and of the tabs, which are each view's of a context, and gives back the
    /// rest of the `tools`. What follows starts `space.xs` beneath the line.
    pub(super) fn masthead(
        &mut self,
        ui: &mut Ui<'_, Id>,
        theme: &Theme,
        width: f32,
        tools: Vec<Id>,
    ) -> (Placed, Vec<Id>) {
        let mut placed = Placed::default();
        let mut top = 0.0;
        let quiet = theme.reading(theme.muted);
        // Until the path is read, the heading's own words stand there, or none where the heading has its own place.
        let path = ui.control(&Id::Region(Region::Path));
        if let Some(path) = path.or_else(|| ui.control(&Id::View(InView::Top))) {
            let is_blank = (self.has_items() || self.has_search() || self.item().is_some())
                && self.feed.state().path_said().is_none();
            let mut job = Job::new(if is_blank { " " } else { &path.name }, quiet);
            job.width = width;
            let words = ui.backend.lay(job);
            placed.controls.push((
                Id::View(InView::Top),
                Rect::new(0.0, 0.0, words.width.ceil(), words.height),
            ));
            top = words.height + theme.space.xs;
            placed.said.push((Point::default(), words));
        }
        let mut left = 0.0;
        let mut under = top;
        let (tabs, rest): (Vec<_>, Vec<_>) = tools.into_iter().partition(is_tab);
        for id in tabs {
            let name = ui.control(&id).map(|it| it.name).unwrap_or_default();
            let words = ui.words(&name, theme.reading(theme.ink));
            let high = words.height + 2.0 * theme.space.xs3 + theme.width.thick;
            let place = Rect::sized(Point::new(left, top), words.width.ceil(), high.ceil());
            left = place.right + theme.space.xs;
            under = place.bottom;
            placed.tabs.push((id, place));
        }
        placed.rule = under;
        placed.bottom = under;
        (placed, rest)
    }

    /// Finds the place of everything of a session, from the top left of `inside` down.
    fn arrange(
        &mut self,
        ui: &mut Ui<'_, Id>,
        theme: &Theme,
        inside: Rect,
        tools: Vec<Id>,
    ) -> Placed {
        let (width, gap) = (inside.width(), theme.space.xs2);
        let (mut placed, rest) = self.masthead(ui, theme, width, tools);
        let mut top = placed.rule + theme.space.xs;
        // The session's own row: what is chosen at its start, and what is a glyph at its end.
        let mut plain = Vec::new();
        let mut glyphs = Vec::new();
        for id in rest {
            match id {
                Id::View(InView::Top) => {}
                id if icon(&id, false).is_some() => glyphs.push(id),
                id => plain.push(id),
            }
        }
        let glyph = glyph_button_size(ui, theme, None);
        let wide = (glyph.0 + gap) * glyphs.len() as f32;
        for (index, id) in glyphs.into_iter().enumerate() {
            let left = width - wide + gap + (glyph.0 + gap) * index as f32;
            let place = Rect::sized(Point::new(left, top), glyph.0, glyph.1);
            placed.glyphs.push((id, place));
        }
        let row = Rect::new(0.0, top, (width - wide).max(1.0), top);
        let mut sizes = Vec::new();
        // How high the choice of agent would be with all its room.
        let mut whole = 0.0;
        for id in &plain {
            sizes.push(if *id == AGENT {
                whole = self.size(ui, id, Self::agents_within(row).width()).1;
                let high = Self::agents_height(theme, whole, inside.height());
                (row.width(), high)
            } else {
                self.size(ui, id, row.width())
            });
        }
        let agents = plain.iter().position(|id| *id == AGENT);
        let least_end = top + if wide > 0.0 { glyph.1 } else { 0.0 };
        // Where each goes, and what is under them all, once the choice of agent has given this much of its height.
        let lay = |given: f32| {
            let mut sizes = sizes.clone();
            if let Some(at) = agents {
                sizes[at].1 -= given;
            }
            let (places, end) = flow(row, (gap, gap), sizes);
            let end = if places.is_empty() { row.top } else { end };
            (places, end.max(least_end) + gap)
        };
        let (mut places, under) = lay(0.0);
        top = under;
        // What stands beneath the conversation, by how high it is.
        let beside = self.arrange_beside(ui, theme, width);
        let failure = failed(ui, theme, Region::Failure, width);
        let (composer, composer_height) = self.composer(ui, theme, (width, inside.height()));
        // How it stands breaks where the words are wider than the window, at the largest text.
        let standing = self.stands_on_its_line(ui);
        let one = theme.small(theme.muted).line;
        let status = stands(ui, theme, &standing, width).height.ceil().max(one);
        let close = theme.space.xs3;
        let mut below = close + status + close + composer_height;
        if let Some(words) = &failure {
            below += words.height + gap;
        }
        let beside = beside.map(|beside| {
            let free = inside.height() - top - below - gap;
            // Without a message to write there is nothing that it could take out of view.
            let most = if composer.is_empty() {
                f32::INFINITY
            } else {
                free / 2.0
            };
            let high = self.beside_height(theme, &beside, most);
            below += high + gap;
            (beside, high)
        });
        let least = theme.reading(theme.ink).line * LEAST + 2.0 * theme.space.xs;
        let mut room = inside.height() - top - below;
        if let Some(at) = agents {
            // Where the window is so low, the choice gives way before the message to send does, and what stands beside it or
            // under it is laid out anew.
            let most = Self::agents_give(theme, places[at].height());
            let (anew, under) = lay((least - room).clamp(0.0, most));
            places = anew;
            room += top - under;
            top = under;
        }
        for (id, place) in plain.into_iter().zip(places) {
            if id == AGENT {
                placed.agents = Some((place, whole));
            } else {
                placed.controls.push((id, place));
            }
        }
        let talk = Rect::new(
            0.0,
            top,
            width,
            top + fit(theme.focus_reach, inside, room, least),
        );
        top = talk.bottom + close;
        placed.decisions = self.arrange_decisions(ui, theme, width).map(Rc::new);
        placed.talk = Some((talk, Rect::new(0.0, top, width, top + status)));
        top += status + close;
        if let Some((beside, high)) = beside {
            let place = Rect::new(0.0, top, width, top + high);
            placed.beside = Some((place, Rc::new(beside)));
            top = place.bottom + gap;
        }
        if let Some(words) = failure {
            let height = words.height;
            placed.said.push((Point::new(0.0, top), words));
            top += height + gap;
        }
        let composer = composer.into_iter();
        placed
            .controls
            .extend(composer.map(|(id, place)| (id, place.moved(0.0, top))));
        placed.bottom = top + composer_height;
        placed
    }

    /// The message to send, with its button beside it at the bottom, and how high they are: no higher than the view, so that
    /// the field shows whole, and with it the caret, which the field itself keeps in view.
    pub(super) fn composer(
        &mut self,
        ui: &mut Ui<'_, Id>,
        theme: &Theme,
        (width, most): (f32, f32),
    ) -> (Vec<(Id, Rect)>, f32) {
        let message = Id::View(InView::Message);
        let (fields, buttons): (Vec<Id>, Vec<Id>) = self
            .ids(|id| is_below(id) && !is_beside(id))
            .into_iter()
            .partition(|id| *id == message);
        // Room for the ring around what has the keyboard, as the web's has.
        let around = theme.focus_reach;
        let width = width - 2.0 * around;
        let sizes: Vec<_> = buttons.iter().map(|id| self.size(ui, id, 0.0)).collect();
        // Room for either name, so that the field stays as wide when Stop takes Send's place.
        let either = ["Send", "Stop"].map(|name| native_components::label_size(ui, theme, name).0);
        let wide = sizes
            .iter()
            .map(|it| it.0)
            .chain(either)
            .fold(0.0, f32::max);
        let gap = theme.space.xs2;
        let room = (width - (wide + gap) * buttons.len() as f32).max(1.0);
        let mut height = sizes.iter().map(|it| it.1).fold(0.0, f32::max);
        if !fields.is_empty() {
            let draft = self.feed.state().draft();
            let mut counts = (1..=LINES).rev();
            let is_fit = |lines: &u16| field_height(theme, *lines, false) <= most - 2.0 * around;
            let lines = counts.find(is_fit).unwrap_or(1);
            height = height.max(area_height(ui, theme, draft, room, lines));
        }
        let mut placed = Vec::new();
        let place = |left: f32, top: f32, right: f32| {
            Rect::new(left, top, right, height).moved(around, around)
        };
        let mut right = width;
        for (id, (_, high)) in buttons.into_iter().zip(sizes).rev() {
            placed.push((id, place(right - wide, height - high, right)));
            right -= wide + gap;
        }
        for id in fields {
            placed.insert(0, (id, place(0.0, 0.0, room)));
        }
        (placed, height + 2.0 * around)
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
