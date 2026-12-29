//! A session as it shows, and the frame it shares with the list of them ([`super::sessions`]): whose it is, its controls, what was said in it, how it stands, and the message to send, in the
//! web client's order.
//!
//! The conversation has the room the rest leaves, and a few lines at the least, in which it scrolls by itself. Where the
//! window is lower than that, the view scrolls around it. But while calls wait for a person in a window too low for them,
//! all beneath the tabs scrolls as one, as an item does with its text, and the calls, the message to send and all else show
//! whole in it: [`super::whole`] says when.

use super::actions::is_action;
use super::body::Which;
use super::card::Sign;
use super::controls::count;
use super::decisions::{SEEN, decides, is_decision, waiting};
use super::names::{is_below, is_beside};
use super::page::Leave;
use super::page::is_row;
use super::view::{Banner, each_banner, focused_banner};
use super::{AskedPart, Command, Id, Region, Screen, unsent};
use crate::Feed;
use mikoshi_state::chat::Standing;
use mikoshi_state::focus::{Focus, InView};
use mikoshi_state::numbers::CallNumber;
use mikoshi_state::view::View;
use native_components::layout::{Align, Measure, Outline, Part, Places, Room, outline};
use native_components::{
    Contents, Ends, InPlayer, Over, RowLaid, Scrolled, Sheet, StepMark, Theme, area_height, busy,
    field_height, hint_all, link, mark_button, ring, said, step, tab, tab_size,
};
use native_interface::{Control, Kind as Does};
use native_surface::{Job, Laid, Picture, Point, Rect, Segment};
use native_view::{Around, Focused, Page, Ui, divide, width_inside};
use std::fmt::Debug;
use std::rc::Rc;

/// How many lines of a message show at the most. The rest scrolls.
const LINES: u16 = 8;
/// How many lines the conversation shows at the least.
const LEAST: f32 = 4.0;

/// What a conversation, or the text in an item, is called.
const TALK: Id = Id::Region(Region::Conversation);
/// What leads to the calls that wait, and what it says.
const NEXT_CALL: Id = Id::Region(Region::NextCall);
const NEXT: &str = "Next call";
/// The main view, with all that is in it.
const VIEW: Id = Id::Region(Region::View);
/// Why the last message wasn't sent, or the last answer ended before its time.
const FAILURE: Id = Id::Region(Region::Failure);
/// The messages over the one to send.
const BESIDE: Id = Id::Region(Region::Beside);
/// The heading of the view.
const TOP: Id = Id::View(InView::Top);
/// The message to send.
const MESSAGE: Id = Id::View(InView::Message);
/// How much of it is brought into view as the keyboard goes to it.
const FIRST: f32 = 120.0;

/// Whether it is of the message to send.
fn is_composer(id: &Id) -> bool {
    is_below(id) && !is_beside(id)
}

/// Whether a control is one of the tabs between a context's items and its sessions.
pub(super) fn is_tab(id: &Id) -> bool {
    matches!(id, Id::View(InView::Context | InView::Chat))
}

/// Whether it stands on their row: they, or what leads to the next call.
fn is_by_tabs(id: &Id) -> bool {
    is_tab(id) || *id == NEXT_CALL
}

/// A part of a layout in this client, found by what is there.
pub(super) type Piece = Part<Id>;

/// Says how large what a session is made of is, as it is laid out.
pub(super) struct Measures<'a, 'u, F> {
    pub screen: &'a Screen<F>,
    pub ui: &'a mut Ui<'u, Id>,
    /// How wide all of the layout is, which nothing in it would be wider than.
    pub width: f32,
    /// How high the message to send may be, so that the field shows whole, and with it the caret, which the field itself
    /// keeps in view.
    pub most: f32,
}

impl<F: Feed> Measure<Id> for Measures<'_, '_, F> {
    fn lay(&mut self, job: Job) -> Rc<Laid> {
        self.ui.backend.lay(job)
    }

    /// Of what is as wide as the room it gets, the width is nothing here, and the declaration has it. Known are the page's own
    /// controls, and how the session stands, which has its line with nothing to say.
    fn size(&mut self, id: &Id, room: Room) -> Option<(f32, f32)> {
        let (screen, ui, width) = (self.screen, &mut *self.ui, room.width().min(self.width));
        let theme = &screen.theme;
        Some(match id {
            Id::Region(region) if *region == screen.standing_region() => {
                // How a session stands breaks where the words are wider than the window, at the largest text.
                let words = stands(ui, theme, &screen.stands_on_its_line(ui), width);
                (0.0, words.height.ceil().max(theme.small(theme.muted).line))
            }
            _ if ui.control(id).is_none() => return None,
            Id::View(InView::Message) => {
                let fits = |lines: &u16| field_height(theme, *lines, false) <= self.most;
                let lines = (1..=LINES).rev().find(fits).unwrap_or(1);
                let draft = screen.feed.state().draft();
                (0.0, area_height(ui, theme, draft, width, lines))
            }
            Id::Player(_) => (width, screen.bar_height(ui, width)),
            _ if is_by_tabs(id) => {
                let name = ui.control(id).map_or("", |it| it.name.as_str());
                tab_size(ui.backend, theme, name)
            }
            _ if is_below(id) => {
                // As wide as either name, so that the field stays as wide when Stop takes Send's place.
                let names = ["Send", "Stop"];
                let either = names.map(|it| native_components::label_size(ui, theme, it).0);
                let (wide, high) = screen.size(ui, id, width);
                (either.into_iter().fold(wide, f32::max), high)
            }
            _ => screen.size(ui, id, width),
        })
    }
}

/// Words, and where they go.
pub(super) type Said = (Point, Rc<Laid>);

/// Where everything of a session goes, from the top of what scrolls.
#[derive(Default)]
pub(super) struct Placed {
    /// Controls that show as any other does.
    pub controls: Vec<(Id, Rect)>,
    pub tabs: Vec<(Id, Rect)>,
    /// What can be done with what shows, and the menu of what has no room.
    pub actions: Vec<(Id, Rect)>,
    /// What is said on one line, whatever it says.
    pub lines: Vec<(Id, Rect)>,
    /// Links in running text.
    pub links: Vec<(Id, Rect)>,
    /// Rows of a list that stand in what scrolls with other things.
    pub rows: Vec<(Id, Rect, RowLaid)>,
    /// Wide buttons with a glyph alone.
    pub marks: Vec<(Id, &'static [Segment], Rect)>,
    pub said: Vec<Said>,
    /// The pieces of texts of any length. Only those in view are drawn.
    pub pieces: Vec<Said>,
    /// The line beneath the tabs.
    pub rule: f32,
    /// The viewer's own controls beneath an item's content, at the end of the view, which the rest scrolls over.
    pub strip: Option<Rc<Placed>>,
    /// Where they start instead, among the rest, in a window so low that they scroll with it.
    pub strip_from: Option<f32>,
    /// The line over what stands beneath, and how far to the right it goes.
    pub line: Option<(f32, f32)>,
    /// The place of an item's details beside its content.
    pub details: Option<Rect>,
    /// The conversation, where it scrolls by itself.
    pub talk: Option<Rect>,
    /// The line that says how the session stands.
    pub standing: Option<Rect>,
    /// How much of it, from its top, stands in the box of the text over it.
    pub in_box: f32,
    /// The calls that wait for a person, under the conversation, which scroll with it.
    pub decisions: Option<Rc<Self>>,
    /// What scrolls with an item's text or its pages, over it and under it, and the place of all three.
    pub around: Option<(Rect, Rc<[Self; 2]>)>,
    /// A picture.
    pub picture: Option<(Rect, Picture)>,
    /// The place of the picture of an item's video.
    pub film: Option<Rect>,
    /// The bar of the recording in an item.
    pub player: Option<Rect>,
    /// The marks of steps, each by the step's place, and where the next begins.
    pub steps: Vec<(Rect, StepMark, Option<f32>)>,
    /// The edges of boxes around what is said.
    pub boxes: Vec<Rect>,
    /// What is drawn behind or beside what is said of a file that can't be shown.
    pub signs: Vec<(Rect, Sign)>,
    /// The regions whose words are among what is said.
    pub regions: Vec<(Id, Rect)>,
    /// That a message is on its way, where no conversation shows it.
    pub sending: Option<Rect>,
    /// The boxes of the layout it comes from, where a person asked to see them.
    pub outlines: Vec<Outline>,
    /// What scrolls by itself, and the place of it: the sessions.
    pub listed: Option<(Rect, Rc<Placed>)>,
    /// The messages over the one to send, which scroll by themselves too, and the place of them.
    pub beside: Option<(Rect, Rc<Placed>)>,
    /// The place of a context's items or a search's matches, which scroll by themselves too.
    pub items: Option<Rect>,
    pub bottom: f32,
}

impl Placed {
    /// Takes in where the parts of a layout came to stand, each control by the way it shows, and a region as one whose words
    /// are among what is said.
    pub(super) fn of(places: &Places<Id>) -> Self {
        let mut placed = Self {
            said: places.words().collect(),
            bottom: places.height(),
            ..Self::default()
        };
        for (id, place) in places.keyed() {
            let all = match id {
                // Each of these shows in a way of its own, which asks for its place.
                Id::Region(
                    Region::Conversation | Region::Beside | Region::Standing | Region::Sending,
                ) => continue,
                Id::Player(_) => {
                    placed.player = Some(place);
                    continue;
                }
                id if is_by_tabs(id) => &mut placed.tabs,
                Id::Region(_) => &mut placed.regions,
                id if is_action(id) => &mut placed.actions,
                _ => &mut placed.controls,
            };
            all.push((id.clone(), place));
        }
        placed
    }

    /// Has the picture of a video no higher than this, over its bar. What is said in its place may be higher than that, in a low
    /// window or in large letters, and then the picture is as high as that is, so that no word stands out of it.
    pub(super) fn keep_film(&mut self, most: f32) {
        let (own, head) = (Id::Region(Region::Picture), Id::Region(Region::CardHead));
        let said = self.regions.iter().find(|it| it.0 == head);
        let said = said.map_or(f32::INFINITY, |it| it.1.top);
        let mut regions = self.regions.iter_mut();
        self.film = regions.find(|it| it.0 == own).map(|(_, place)| {
            place.top = place.top.max((place.bottom - most).min(said));
            *place
        });
    }

    /// Where an item's content is, which scrolls.
    fn content(&self) -> Option<Rect> {
        let around = self.around.as_ref().map(|it| it.0);
        around.or(self.listed.as_ref().map(|it| it.0))
    }

    /// Takes in where a region's words stand, among what is said, where the page has that region now.
    pub(super) fn stands(&mut self, ui: &Ui<'_, Id>, region: Region, place: Rect) {
        let id = Id::Region(region);
        if ui.control(&id).is_some() {
            self.regions.push((id, place));
        }
    }

    /// All that the page has of it, with what is in that.
    fn holds(&self, ui: &Ui<'_, Id>) -> Vec<Id> {
        let mut all = Vec::new();
        self.each(0.0, &mut |id, _| all.push(id.clone()));
        let inside = all.iter().flat_map(|id| ui.inside(id));
        let inside: Vec<_> = inside.map(|(id, _)| id.clone()).collect();
        all.extend(inside);
        all
    }

    /// Where what follows the path and the tabs starts: at the top, where there is neither.
    pub(super) fn under_mast(&self, theme: &Theme) -> f32 {
        if self.rule > 0.0 {
            self.rule + theme.space.xs
        } else {
            0.0
        }
    }

    /// Where the first of its controls starts.
    pub(super) fn tops(&self) -> f32 {
        let tops = self.controls.iter().map(|(_, place)| place.top);
        tops.fold(self.bottom, f32::min)
    }

    /// Adds a region's words, where they go.
    pub(super) fn says(&mut self, ui: &Ui<'_, Id>, region: Region, at: Point, words: Rc<Laid>) {
        let place = Rect::sized(at, words.width.ceil(), words.height);
        self.stands(ui, region, place);
        self.said.push((at, words));
    }

    /// Where what the focus can be on goes: a control, or a region, as a call that it is led to.
    pub(super) fn place(&self, id: &Id) -> Option<Rect> {
        let all = self.controls.iter().chain(&self.tabs);
        let all = all
            .chain(&self.actions)
            .chain(&self.links)
            .chain(&self.regions);
        let mut all = all.map(|(id, place)| (id, place));
        let marks = self.marks.iter().map(|(id, _, place)| (id, place));
        let rows = self.rows.iter().map(|(id, place, _)| (id, place));
        let mut marks = marks.chain(rows);
        if matches!(id, Id::Player(_)) {
            // What a person does in it is of all of it.
            return self.player;
        }
        all.find(|(own, _)| *own == id)
            .or_else(|| marks.find(|(own, _)| *own == id))
            .map(|(_, place)| *place)
    }

    /// The same with what is to be read before it, in a view this high: what an approval for always adds stands over its box, and
    /// what a decision does over its buttons. The control itself comes first, and of those words as much as there is room for
    /// over it.
    fn place_to_read(&self, id: &Id, reach: f32, high: f32) -> Option<Rect> {
        let mut place = self.place(id)?;
        let words = match id {
            Id::View(InView::Always(call)) => self
                .place(&Id::Region(Region::Asked(*call)))
                .map(|it| it.bottom),
            _ => decides(id).and_then(|call| {
                let line = Region::AskedPart(call, AskedPart::Line);
                self.place(&Id::Region(line)).map(|it| it.top)
            }),
        };
        if let Some(words) = words {
            let highest = place.bottom + 2.0 * reach - high;
            place.top = words.max(highest).min(place.top);
        }
        Some(place)
    }

    /// The calls among it, each with its place.
    pub(super) fn calls(&self) -> impl Iterator<Item = (CallNumber, Rect)> {
        self.regions.iter().filter_map(|(id, place)| match id {
            Id::Region(Region::Ask(call)) => Some((*call, *place)),
            _ => None,
        })
    }

    /// Says each piece of it that has a name, with its edges `down` from its top.
    pub(super) fn each(&self, down: f32, each: &mut dyn FnMut(&Id, (f32, f32))) {
        let mut say = |id: &Id, place: &Rect| each(id, (down + place.top, down + place.bottom));
        let all = [&self.controls, &self.tabs, &self.actions, &self.lines];
        let all = all.into_iter().chain([&self.links, &self.regions]);
        all.flatten().for_each(|(id, place)| say(id, place));
        self.marks.iter().for_each(|(id, _, place)| say(id, place));
        self.rows.iter().for_each(|(id, place, _)| say(id, place));
        let mut region = |region, place: Option<&Rect>| {
            if let Some(place) = place {
                say(&Id::Region(region), place);
            }
        };
        // What the page has beside a list, and scrolls in it, is held in that: here it goes with the list.
        let (talk, status) = (self.talk.as_ref(), self.standing.as_ref());
        for own in [Region::Conversation, Region::Decisions, Region::Empty] {
            region(own, talk);
        }
        for own in [Region::Standing, Region::ReadingSide, Region::EndedSide] {
            region(own, status);
        }
        region(Region::Sending, self.sending.as_ref().or(status));
        region(Region::Picture, self.picture.as_ref().map(|it| &it.0));
        region(Region::Beside, self.beside.as_ref().map(|it| &it.0));
        let listed = self.content();
        for own in [Region::Listed, Region::Chats] {
            // The page has one of the two, by what the list is of.
            region(own, listed.or(self.items).as_ref());
        }
        if let Some(place) = &listed {
            say(&Id::View(InView::Top), place);
        }
        if let Some(place) = &self.player {
            // Whoever is on a part of it sees all of it.
            let parts = [InPlayer::Bar, InPlayer::Play, InPlayer::Place];
            let parts = parts.into_iter().chain([InPlayer::Mute, InPlayer::Volume]);
            parts.for_each(|part| say(&Id::Player(part), place));
        }
    }

    /// Takes in what `other` has of controls, words, regions and its line, moved down by `down`.
    pub(super) fn append(&mut self, other: Self, down: f32) {
        let moved = |(id, place): (Id, Rect)| (id, place.moved(0.0, down));
        self.controls.extend(other.controls.into_iter().map(moved));
        self.actions.extend(other.actions.into_iter().map(moved));
        self.tabs.extend(other.tabs.into_iter().map(moved));
        if other.rule > 0.0 {
            self.rule = other.rule + down;
        }
        self.outlines
            .extend(other.outlines.into_iter().map(|it| Outline {
                rect: it.rect.moved(0.0, down),
                ..it
            }));
        let marks = other.marks.into_iter();
        self.marks
            .extend(marks.map(|(id, mark, place)| (id, mark, place.moved(0.0, down))));
        let said = other.said.into_iter();
        self.said
            .extend(said.map(|(at, words)| (at.moved(0.0, down), words)));
        self.lines.extend(other.lines.into_iter().map(moved));
        let regions = other.regions.into_iter();
        self.regions
            .extend(regions.map(|(id, place)| (id, place.moved(0.0, down))));
        let player = other.player.map(|it| it.moved(0.0, down));
        self.player = player.or(self.player);
        let line = other.line.map(|(top, right)| (top + down, right));
        self.line = line.or(self.line);
    }

    /// Takes in what a part of it has, found from that part's own corner, which goes here.
    pub(super) fn take_in(&mut self, part: &Self, (left, top): (f32, f32)) {
        let moved = |(id, place): &(Id, Rect)| (id.clone(), place.moved(left, top));
        self.controls.extend(part.controls.iter().map(moved));
        self.regions.extend(part.regions.iter().map(moved));
        let boxes = part.boxes.iter().map(|it| it.moved(left, top));
        self.boxes.extend(boxes);
        let signs = part.signs.iter();
        self.signs
            .extend(signs.map(|(place, sign)| (place.moved(left, top), *sign)));
        let player = part.player.map(|it| it.moved(left, top));
        self.player = player.or(self.player);
        self.film = part.film.map(|it| it.moved(left, top)).or(self.film);
        let steps = part.steps.iter();
        self.steps.extend(
            steps.map(|(place, mark, next)| {
                (place.moved(left, top), *mark, next.map(|it| it + top))
            }),
        );
        let pieces = part.pieces.iter();
        let pieces = pieces.map(|(at, words)| (at.moved(left, top), Rc::clone(words)));
        self.pieces.extend(pieces);
        self.outlines.extend(part.outlines.iter().map(|it| Outline {
            rect: it.rect.moved(left, top),
            ..it.clone()
        }));
    }

    /// Where one of the messages over the one to send goes, or as many of them as show at once.
    fn place_beside(&self, id: &Id) -> Option<Rect> {
        let (place, beside) = self.beside.as_ref()?;
        let own = beside.place(id)?.moved(place.left, place.top);
        // Where they all have their room they may be higher than the view, and nothing but that scrolls.
        let is_whole = beside.bottom <= place.height();
        Some(if is_whole { own } else { *place })
    }

    /// Where the part of the view is that has to be in it for a control to be: what scrolls by itself, as a whole. With the
    /// path over a conversation, where a person arrives, that comes too.
    fn part(&self, id: &Id) -> Option<Rect> {
        if let Some(talk) = self.talk {
            let is_talk = *id == TALK || matches!(id, Id::Link(_) | Id::Fold(_));
            if is_talk
                || is_decision(id)
                || matches!(id, Id::Region(Region::Decisions | Region::Ask(_)))
            {
                return Some(talk);
            }
            if *id == Id::View(InView::Top) {
                return self.place(id).map(|it| it.join(talk));
            }
        }
        // What scrolls by itself is a stop where no control in it reaches its end.
        if *id == Id::Region(Region::Beside) {
            return self.beside.as_ref().map(|it| it.0);
        }
        if *id == Id::Region(Region::Listed) {
            return self.content().or(self.items);
        }
        let within = |(place, listed): &(Rect, Rc<Self>)| listed.place(id).map(|_| *place);
        self.place(id)
            .or_else(|| self.listed.as_ref().and_then(within))
            .or_else(|| self.place_beside(id))
            .or_else(|| {
                let (place, parts) = self.around.as_ref()?;
                let has = |it: &Self| it.place(id).or_else(|| it.place_beside(id)).is_some();
                let is_whole = *id == TALK || *id == Id::Region(Region::Pages);
                let is_whole = is_whole || is_row(id);
                let is_in =
                    is_whole || matches!(id, Id::Link(_) | Id::Fold(_)) || parts.iter().any(has);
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
        let (tabs, tools) = self.before(tools, |id| !is_tab(id));
        self.declare_controls(page, tabs, leave);
        let (name, tools) = self.before(tools, is_action);
        let (actions, tools) = self.before(tools, |id| !is_action(id));
        if let Some(call) = self.next_call() {
            page.add(
                NEXT_CALL,
                Control::new(NEXT, Does::Link(Command::ToCall(call))),
            );
        }
        let is_whole = self.is_whole();
        if is_whole {
            let listed = Region::Listed;
            page.open(Id::Region(listed), self.region(listed), Vec::new());
            self.here.transcript.declare_around(page);
        }
        self.declare_controls(page, name, leave);
        self.declare_path_under(page);
        self.declare_actions(page, actions, leave);
        self.declare_controls(page, tools, leave);
        let has_talk = self.has_talk();
        if has_talk {
            self.here.transcript.declare(page, Command::Conversation);
        }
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
        // Why a session can't be read stands by what reads it again, over the messages.
        let failure = [(Region::Failure, self.failure().is_some())];
        if !has_talk {
            self.declare_said(page, failure);
        }
        self.declare_beside(page, beside, leave);
        if has_talk {
            self.declare_said(page, failure);
        }
        self.declare_controls(page, composer, leave);
        if is_whole {
            page.close();
        }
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
        } else if self.has_chats() {
            self.arrange_chats(ui, &theme, inside)
        } else if self.has_sessions() {
            self.arrange_sessions(ui, &theme, inside, tools)
        } else if self.is_whole() {
            self.arrange_whole(ui, &theme, inside, tools)
        } else {
            self.arrange(ui, &theme, inside, tools)
        };
        let is_list = self.has_list();
        let head = &mut self.here.head;
        // They are one in this frame, and from the next on what is over and under the rows is the page's own again.
        let parts = over > 0.0 && is_list && head.scrolls;
        if over > 0.0 && is_list {
            // What holds atop the view is higher than the rest then, and scrolls with the page. A list under it scrolls by itself, so that
            // whoever is on a row or on what is under them keeps it in view as that comes.
            head.is_to_scroll = false;
        }
        if head.is_to_scroll != head.scrolls {
            ui.backend.wake();
        }
        let placed = self.with_heading(ui, (&theme, inside.width()), placed);
        let main = Id::Region(Region::View);
        ui.place(&main, shown);
        let strip = placed
            .strip
            .clone()
            .map(|it| (inside.bottom - it.bottom, it));
        // The rest has what the strip leaves of the view.
        let shown = Rect {
            bottom: strip.as_ref().map_or(shown.bottom, |it| it.0),
            ..shown
        };
        let focus = ui.focus().and_then(|id| placed.part(id));
        let focus = focus.map(|it| {
            // What is higher than the view shows from its top.
            let bottom = (it.bottom + 2.0 * reach).min(it.top + shown.height());
            (over + it.top, over + bottom)
        });
        let focus = focus.or_else(|| focused_banner(ui, banners, reach));
        let height = over + placed.bottom + 2.0 * reach;
        let pieces = |each: &mut dyn FnMut(&Id, (f32, f32))| {
            each_banner(banners, reach, each);
            placed.each(over + reach, each);
        };
        let apart = strip.as_ref().map(|(_, strip)| strip.holds(ui));
        let find = |id: &Id| {
            let place = placed.place(id)?;
            Some((over + place.top, over + place.bottom + 2.0 * reach))
        };
        let scrolled = Scrolled {
            apart: apart.as_deref().unwrap_or_default(),
            came: ui.focus().filter(|_| parts).map(|id| vec![id.clone()]),
            find: &find,
            ..Scrolled::still(height, focus, &pieces)
        };
        let place = (&main, shown, reach);
        let (mut details, mut beneath) = (None, None);
        self.show_body(Which::View, ui, &theme, place, scrolled, |it, ui, top| {
            let top = top + reach;
            if over > 0.0 {
                it.show_banners(ui, banners, (Rect { top, ..inside }, shown));
            }
            let top = top + over;
            details = placed.details.map(|it| it.moved(inside.left, top));
            // A strip that scrolls with the rest.
            beneath = placed.strip_from.map(|from| {
                let place = Rect::new(inside.left, top + from, inside.right, top + placed.bottom);
                place.cut(&shown)
            });
            it.show_session(ui, &theme, &placed, (inside, top));
            it.show_listed(ui, &theme, &placed, (inside.left, top));
            if placed.around.is_none() {
                it.show_beside(ui, &theme, &placed, (inside.left, top));
            }
            if let Some((place, parts)) = &placed.around {
                let view = place.moved(inside.left, top);
                if it.has_rows() {
                    it.show_rows(ui, &theme, view, Some(parts));
                } else if it.pdf().is_some() {
                    let room = place.height().max(inside.height() - place.top);
                    it.show_pages(ui, &theme, (view, room), parts);
                } else {
                    it.show_text(ui, &theme, view, parts);
                }
            }
            if let Some(place) = placed.items {
                it.show_rows(ui, &theme, place.moved(inside.left, top), None);
            }
        });
        if let Some((top, strip)) = &strip {
            self.show_session(ui, &theme, strip, (inside, *top));
            beneath = Some(Rect {
                top: *top,
                ..inside
            });
        }
        // The wheel over the strip, and over what little lies between it and the content, turns the content, and then what that is in.
        let beneath = beneath.map(|strip| Rect {
            top: (strip.top - theme.focus_reach).max(shown.top),
            ..strip
        });
        if let Some(place) = beneath {
            let here = &self.here;
            if self.pdf().is_some() {
                here.leaves.turn_over(ui, place);
            } else if self.has_text() {
                here.transcript.turn_over(ui, place);
            } else {
                here.listed.turn_over(ui, place);
            }
            here.scrolled.turn_over(ui, place);
        }
        if let Some(place) = details {
            // A region of its own, which stays in view as the item's name scrolls away in a low window.
            let place = Rect {
                top: place.top.max(shown.top),
                bottom: place.bottom.min(inside.bottom),
                ..place
            };
            self.show_details(ui, place, false);
        }
    }

    /// Shows the rows of a list in their place, with what scrolls with them over them and under them, where that does.
    fn show_rows(
        &mut self,
        ui: &mut Ui<'_, Id>,
        theme: &Theme,
        view: Rect,
        around: Option<&[Placed; 2]>,
    ) {
        let region = Id::Region(self.region_of_rows());
        ui.place(&region, view);
        let ends = around.map_or_else(Ends::default, |[over, under]| Ends {
            over: over.bottom,
            under: under.bottom,
            focus: focused_beside(
                theme,
                ui.focus(),
                (&region, self.here.items.span()),
                ([over, under], view.height()),
            ),
        });
        let place = (view, self.margin());
        let span = if self.has_chats() {
            self.show_chats(ui, theme, place, ends)
        } else if self.has_search() {
            self.show_matches(ui, theme, place, ends)
        } else {
            self.show_items(ui, theme, place, ends)
        };
        let (Some((top, bottom)), Some([over, under])) = (span, around) else {
            return;
        };
        // Its words begin where all else in the view does, while the rows go to its edges.
        let inside = view.inset(self.margin(), 0.0);
        ui.within(view, |ui| {
            self.show_session(ui, theme, over, (inside, top - over.bottom));
            self.show_session(ui, theme, under, (inside, bottom));
        });
    }

    /// The same with a place for the heading and for the context's path, where nothing on the screen stands for them, since the
    /// tree or the list beside has them marked and named: the first line there is.
    pub(super) fn with_heading(
        &self,
        ui: &Ui<'_, Id>,
        (theme, width): (&Theme, f32),
        mut placed: Placed,
    ) -> Placed {
        let heading = Id::View(InView::Top);
        let first = placed.said.first();
        let words =
            first.map(|(at, words)| Rect::sized(*at, words.width.max(1.0).ceil(), words.height));
        let line = theme.reading(theme.ink).line;
        let line = Rect::sized(Point::default(), width, line);
        let place = words.unwrap_or(line);
        if ui.control(&heading).is_some() && placed.part(&heading).is_none() {
            placed.controls.push((heading.clone(), place));
        }
        if placed.part(&Id::Region(Region::Path)).is_none() {
            let place = placed.place(&heading).unwrap_or(place);
            placed.stands(ui, Region::Path, place);
        }
        placed
    }

    /// The tab of what shows: the context's items, or its sessions. An item is neither, nor a search, as in the web client.
    pub(super) fn current_tab(&self) -> Option<Id> {
        let tab = match self.feed.state().view() {
            View::Item(_) | View::Search(_) | View::Chats => return None,
            View::Context(_) => InView::Context,
            _ => InView::Chat,
        };
        Some(Id::View(tab))
    }

    /// Whether what shows has a name of its own, which stands with what can be done with it, beneath the tabs.
    fn has_own_name(&self) -> bool {
        matches!(self.feed.state().view(), View::Item(_) | View::Session(_))
    }

    /// Whether the context is a quiet line under the name of what is in it, as in a row of a list. Only tabs belong to the context
    /// itself, so where they stand its path is over them, and said there alone.
    pub(super) fn has_path_under(&self) -> bool {
        self.has_own_name() && self.feed.state().has_areas()
    }

    /// Whether it is over the tabs, once it is read.
    pub(super) fn has_path_over(&self) -> bool {
        !self.has_path_under() && self.feed.state().path_said().is_some()
    }

    /// Declares the context after the name that it is under.
    pub(super) fn declare_path_under(&self, page: &mut Page<'_, Id, Command>) {
        let holds = self.has_path_under() && self.feed.state().path_said().is_some();
        self.declare_said(page, [(Region::Path, holds)]);
    }

    /// Whether the docked tree says which context it is: it has that marked and named, so it isn't said again. A tree that was put
    /// away says nothing.
    pub(super) fn is_path_beside(&self) -> bool {
        let state = self.feed.state();
        state.is_wide() && state.shows_contexts() && !state.pane_has_chats()
    }

    /// The context's path over the tabs, which are each view's of a context, with what can be done with it beside them.
    fn mast(&self, path: Option<String>, tabs: Vec<Id>) -> Piece {
        let theme = &self.theme;
        let state = self.feed.state();
        let is_named = self.has_own_name();
        let is_of_context = matches!(state.view(), View::Context(_) | View::Sessions(_));
        // As high with the actions beside the tabs as without, so that the tabs are where they were as a person goes on. Where the
        // actions have a line of their own beneath, the tabs keep their place, and what is under both comes lower.
        let (clear, high) = (theme.space.xs3, self.actions.high());
        // Until the path is read, the heading's own words stand there, or none where they say nothing of the context.
        let is_blank =
            (self.has_items() || self.has_search() || is_named) && state.path_said().is_none();
        let is_told = self.is_path_beside();
        // Until the path is read the page has no region for it, and one that the page doesn't have would keep the wheel from
        // what scrolls beneath it.
        let head = if is_named {
            state.path_said().map(|_| Id::Region(Region::Path))
        } else {
            Some(TOP)
        };
        let named = |part: Piece| match head.clone() {
            Some(head) => part.key(head),
            None => part,
        };
        let path = path
            .filter(|_| !is_told && !self.has_path_under())
            .map(|path| {
                let said = if is_blank { " " } else { &path };
                let style = theme.reading(theme.ink).weighing(theme.strong);
                Job::new(said, style)
            });
        // Where no tabs stand beside what can be done with the context, its path does, as the name of a file or a chat does.
        let (name, path) = if is_of_context && tabs.is_empty() {
            (path, None)
        } else {
            (None, path)
        };
        let path = path.map(|path| named(Part::words(path)).align_self(Align::Start));
        let tabs = tabs.into_iter();
        let tabs = tabs.map(|id| Part::named(id).shrink(0.0).align_self(Align::End));
        // The row stands for the heading then, for whoever hears it or comes to it by keyboard.
        let row = if path.is_none() && tabs.len() > 0 {
            named(Part::row())
        } else {
            Part::row()
        };
        // The areas and the tree lead to what the tabs do, where there are those, and then no room is kept for tabs.
        let has_row = tabs.len() > 0 || is_of_context || self.next_call().is_some();
        let row = row.min_height(high + clear);
        let has_both = is_of_context && tabs.len() > 0;
        // In the narrowest view with the largest text the actions may go to a line of their own beneath the tabs.
        let row = if has_both { row.wrap() } else { row };
        let tabs = row.gap(theme.space.xs).with(tabs);
        let actions = is_of_context.then(|| {
            let bar = self.lay_actions(theme, name, None);
            let bar = if has_both {
                bar.grow(1.0)
            } else {
                bar.flex_share(1.0)
            };
            // Clear of the line beneath the tabs.
            bar.margin_bottom(clear)
        });
        // At the row's end, so that it comes and goes and moves nothing.
        let next = Part::named(NEXT_CALL).shrink(0.0);
        let next = Part::row().flex_share(1.0).justify_end().with([next]);
        let tabs = tabs.with(actions);
        let tabs = tabs.with(self.next_call().map(|_| next));
        let tabs = has_row.then_some(tabs);
        Part::column().gap(theme.space.xs).with(path).with(tabs)
    }

    /// The name of the item or the chat that shows, with what can be done with it beside that.
    pub(super) fn lay_head(&self, theme: &Theme) -> Piece {
        let name = self.control(&Focus::View(InView::Top));
        let name = name.map_or(String::new(), |it| it.name.to_string());
        let name = Job::new(name, theme.title(theme.size.l));
        let has_path = self.has_path_under() && !self.is_path_beside();
        let under = has_path.then(|| {
            let quiet = theme.small(theme.muted);
            // Its line is there before it is read, so that nothing moves as it comes.
            match self.feed.state().path_said() {
                Some(path) => Part::words(Job::new(path, quiet)).key(Id::Region(Region::Path)),
                None => Part::words(Job::new(" ", quiet)),
            }
        });
        self.lay_actions(theme, Some(name), under)
    }

    /// Finds the place of the context's path and of the tabs, and gives back the rest of the `tools`. What follows starts
    /// `space.xs` beneath the line.
    pub(super) fn masthead(
        &self,
        ui: &mut Ui<'_, Id>,
        width: f32,
        tools: Vec<Id>,
    ) -> (Placed, Vec<Id>) {
        let (tabs, rest): (Vec<_>, _) = tools.into_iter().partition(is_tab);
        let mast = self.mast(path_of(ui), tabs);
        let has_own_name = self.has_own_name();
        let page =
            Contents::of(ui, &VIEW).only(|id| is_by_tabs(id) || (!has_own_name && is_action(id)));
        let places = self.laid(
            mast,
            &page,
            &mut self.measures(ui, (width, f32::INFINITY)),
            width,
        );
        let mut placed = Placed::of(&places);
        placed.rule = places.height();
        placed.bottom = placed.rule;
        place_path(ui, &mut placed);
        (placed, rest)
    }

    /// These parts laid out, this wide, as they are shown.
    pub(super) fn settled(
        &self,
        ui: &mut Ui<'_, Id>,
        page: &Contents<Id>,
        parts: Piece,
        width: f32,
    ) -> Placed {
        let measures = &mut self.measures(ui, (width, f32::INFINITY));
        let places = self.laid(parts, page, measures, width);
        let mut placed = Placed::of(&places);
        placed.outlines = self.outlines(&places).collect();
        placed
    }

    /// Lays out what has to give each of these of the page's a place, and keeps what is wrong in it.
    pub(super) fn laid(
        &self,
        parts: Piece,
        page: &Contents<Id>,
        with: &mut impl Measure<Id>,
        width: f32,
    ) -> Places<Id> {
        let places = page.lay(parts, with, width);
        self.faults.take_from(&places);
        places
    }

    /// What says how large everything is, where the message to send may be this high.
    pub(super) fn measures<'a, 'u>(
        &'a self,
        ui: &'a mut Ui<'u, Id>,
        (width, most): (f32, f32),
    ) -> Measures<'a, 'u, F> {
        Measures {
            screen: self,
            ui,
            width,
            most,
        }
    }

    /// What there is to choose or to read again of a session, in a row beneath its name, where there is any of it.
    fn tools(&self, ids: Vec<Id>) -> Option<Piece> {
        let ids = ids.into_iter().filter(|id| *id != TOP);
        let parts: Vec<_> = ids.map(|id| Part::named(id).min_width(0.0)).collect();
        let row = Part::row().wrap().gap(self.theme.space.xs2);
        (!parts.is_empty()).then(|| row.align_items(Align::Start).with(parts))
    }

    /// A session, as high as the view at the least. The conversation and the messages over the one to send share what the
    /// rest leaves. `beside` is how high those messages are, and `failure` what went wrong.
    fn declare_places(
        &self,
        (path, tools): (Option<String>, Vec<Id>),
        (beside, failure): (Option<f32>, Option<Piece>),
        high: f32,
    ) -> Piece {
        let theme = &self.theme;
        let (gap, close) = (theme.space.xs2, theme.space.xs3);
        let line = theme.reading(theme.ink).line;
        let (tabs, tools) = tools.into_iter().partition(is_tab);
        let composer = self.composer_ids();

        // What is higher than the view scrolls with it, so that they show whole within it even then.
        let least = (line * LEAST + 2.0 * theme.space.xs).min(high - theme.focus_reach);
        let talk = Part::open(TALK).flex_share(1.0).min_height(least);
        let waiting = beside.map(|whole| {
            let part = Part::open(BESIDE).margin_bottom(gap);
            if composer.is_empty() {
                return part.height(whole);
            }
            // Half of the room at the most, and a few lines of them at the least.
            let part = part.flex_share(1.0).max_height(whole);
            part.min_height(whole.min(line * unsent::LEAST))
        });
        let failure = failure.map(|it| it.margin_bottom(gap));
        let standing = Part::named(Id::Region(self.standing_region())).margin_bottom(close);
        // Over the name are the tabs, with the way to the next call at their end, or nothing.
        let has_mast = !self.has_path_under() || self.next_call().is_some();
        let mast = has_mast.then(|| self.mast(path, tabs).margin_bottom(theme.space.xs));
        let page = Part::column().min_height(high).with(mast);
        let page = page.with([self.lay_head(theme).margin_bottom(gap)]);
        let page = page.with(self.tools(tools).map(|it| it.margin_bottom(gap)));
        if !self.has_talk() {
            // Under what reads it again stands that it is read, or why it can't be, and the message to send where it will be.
            let is_said = !self.standing().is_empty()
                || !self.reading_side().is_empty()
                || !self.ended_side().is_empty();
            let page = page.with(is_said.then_some(standing)).with(failure);
            let page = page.with([Part::column().grow(1.0)]).with(waiting);
            return page.with([self.compose(composer)]);
        }
        let page = page.with([talk.margin_bottom(close), standing]);
        page.with(waiting)
            .with(failure)
            .with([self.compose(composer)])
    }

    /// Finds the place of everything of a session, from the top left of `inside` down.
    fn arrange(&self, ui: &mut Ui<'_, Id>, theme: &Theme, inside: Rect, tools: Vec<Id>) -> Placed {
        let (width, high) = (inside.width(), inside.height());
        let beside = self.arrange_beside(ui, theme, width);
        let whole = beside.as_ref().map(|it| it.bottom);
        let page = Contents::of(ui, &VIEW);
        let page = page.only(|id| {
            let is_own = [FAILURE, NEXT_CALL, TOP].contains(id) || is_action(id);
            is_own || tools.contains(id) || is_composer(id)
        });
        let failure = page.ids().contains(&FAILURE);
        let failure = failure.then(|| said(ui, &FAILURE, theme.reading(theme.danger.ink)));
        let parts = self.declare_places((path_of(ui), tools), (whole, failure), high);
        let most = high - 2.0 * theme.focus_reach;
        let places = self.laid(parts, &page, &mut self.measures(ui, (width, most)), width);

        let mut placed = Placed::of(&places);
        placed.outlines = self.outlines(&places).collect();
        placed.rule = placed.tabs.last().map_or(0.0, |(_, tab)| tab.bottom);
        place_path(ui, &mut placed);
        let status = Id::Region(self.standing_region());
        (placed.talk, placed.standing) = (places.get(&TALK), places.get(&status));
        placed.beside = beside.and_then(|it| Some((places.get(&BESIDE)?, Rc::new(it))));
        placed.decisions = self.arrange_decisions(ui, theme, width).map(Rc::new);
        self.faults.take_from(&places);
        placed
    }

    /// The same where all beneath the tabs scrolls as one: in two parts, over the conversation and under it, the calls that
    /// wait first. The conversation and its words stand where they do beside the rest.
    fn arrange_whole(
        &self,
        ui: &mut Ui<'_, Id>,
        theme: &Theme,
        inside: Rect,
        tools: Vec<Id>,
    ) -> Placed {
        let reach = theme.focus_reach;
        let (gap, close) = (theme.space.xs2, theme.space.xs3);
        let width = inside.width();
        let (mut placed, tools) = self.masthead(ui, width, tools);
        // It starts further out than the rest of the view, by the room for the ring around what has the focus.
        let top = placed.under_mast(theme) - reach;
        let least = 6.0 * theme.reading(theme.ink).line;
        let room = fit(reach, inside, inside.height() - top, least);
        let place = Rect::new(-reach, top, width + reach, top + room);
        let across = width_inside(place.width());
        let page = Id::Region(Region::Listed);

        let own = Contents::of(ui, &page);
        let own = own.only(|id| tools.contains(id) || is_action(id) || *id == TOP);
        let row = Part::column().padding(reach, reach);
        let row = row.gap(gap).with([self.lay_head(theme)]);
        let row = row.with(self.tools(tools));
        let measures = (across, f32::INFINITY);
        let places = self.laid(row, &own, &mut self.measures(ui, measures), across);
        let mut over = Placed::of(&places);
        over.outlines = self.outlines(&places).collect();
        over.bottom = places.height() - reach + gap;

        let calls = self.arrange_decisions(ui, theme, width);
        let beside = self.arrange_beside(ui, theme, width);
        let own = Contents::of(ui, &page).only(|id| *id == FAILURE || is_composer(id));
        let status = Id::Region(self.standing_region());
        let waiting = beside.as_ref().map(|it| {
            let part = Part::open(BESIDE).height(it.bottom);
            part.margin_bottom(gap)
        });
        let failure = own.ids().contains(&FAILURE);
        let failure = failure.then(|| {
            let words = said(ui, &FAILURE, theme.reading(theme.danger.ink));
            words.margin_bottom(gap)
        });
        let in_box = calls.as_ref().map_or(0.0, |it| it.bottom);
        let rest = Part::column().padding(reach, 0.0).with([
            Part::open(TALK).height(in_box).margin_bottom(close),
            Part::named(status.clone()).margin_bottom(close),
        ]);
        let rest = rest.with(waiting).with(failure);
        let rest = rest.with([self.compose(self.composer_ids())]);
        let measures = (across, room - 2.0 * reach);
        let places = self.laid(rest, &own, &mut self.measures(ui, measures), across);
        let mut under = Placed::of(&places);
        under.outlines = self.outlines(&places).collect();
        under.in_box = in_box;
        under.standing = places.get(&status);
        under.beside = beside.and_then(|it| Some((places.get(&BESIDE)?, Rc::new(it))));
        if let Some(calls) = calls {
            under.take_in(&calls, (reach, 0.0));
            let said = calls.said.iter();
            let said = said.map(|(at, words)| (at.moved(reach, 0.0), Rc::clone(words)));
            under.pieces.extend(said);
        }
        placed.around = Some((place, Rc::new([over, under])));
        placed.bottom = place.bottom;
        placed
    }

    /// The boxes of a layout, where they are to show.
    pub(super) fn outlines<K: Debug>(&self, places: &Places<K>) -> impl Iterator<Item = Outline> {
        let shown = self.shows_boxes.then(|| places.outlines());
        shown.into_iter().flatten()
    }

    /// The message to send and its buttons, where a person can write one.
    fn composer_ids(&self) -> Vec<Id> {
        self.ids(is_composer)
    }

    /// The message to send, with its button beside it at the bottom, and room over and under them for the ring around what has
    /// the keyboard. At their sides it goes past the view's edge, which they begin and end on as all else does.
    fn compose(&self, ids: Vec<Id>) -> Piece {
        let around = self.theme.focus_reach;
        let parts = ids.into_iter().map(|id| match id {
            MESSAGE => Part::named(MESSAGE)
                .flex_share(1.0)
                .min_width(0.0)
                .align_self(Align::Stretch),
            id => Part::named(id).shrink(0.0),
        });
        let row = Part::row().padding(0.0, around).gap(self.theme.space.xs2);
        let row = row.align_items(Align::End).justify_end();
        row.with(parts)
    }

    /// Where the message to send and its button go, and how high they are, of `most` at the most.
    pub(super) fn composer(
        &self,
        ui: &mut Ui<'_, Id>,
        (width, most): (f32, f32),
    ) -> (Vec<(Id, Rect)>, f32) {
        let most = most - 2.0 * self.theme.focus_reach;
        let page = Contents::of(ui, &VIEW).only(is_composer);
        let composer = self.compose(page.ids().to_vec());
        let places = self.laid(
            composer,
            &page,
            &mut self.measures(ui, (width, most)),
            width,
        );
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
        if let Some((line, right)) = placed.line {
            let line = Rect::new(
                left,
                top + line,
                left + right,
                top + line + theme.width.thin,
            );
            ui.backend.fill(line, 0.0, theme.rule);
        }
        if let Some((place, picture)) = &placed.picture {
            let place = at(place);
            ui.place(&Id::Region(Region::Picture), place);
            ui.backend.picture(place, picture);
            // As a page of a PDF has its edge: with round corners what is in a picture's own would stand outside.
            ui.backend.edge(place, 0.0, theme.width.thin, theme.rule);
        }
        if let Some(place) = &placed.film {
            self.show_film(ui, at(place));
        }
        for (id, place) in &placed.regions {
            ui.place(id, at(place));
            // Some take the focus from what a person chose: how an item is read, a call and all of them, and what isn't sent.
            if ui.is_marked(id) {
                ring(ui, theme, at(place));
            }
            // Technical words are no part of what shows.
            if matches!(id, Id::Region(Region::PageNote | Region::Failure))
                && ui.control(id).is_some_and(|it| it.about.is_some())
            {
                hint_all(ui, theme, id, at(place));
            }
        }
        for place in &placed.boxes {
            let (round, thin) = (theme.radius.s, theme.width.thin);
            ui.backend.edge(at(place), round, thin, theme.rule);
        }
        for (place, sign) in &placed.signs {
            sign.show(ui, theme, at(place));
        }
        if let Some(place) = &placed.player {
            self.show_bar(ui, theme, at(place));
        }
        for (place, mark, next) in &placed.steps {
            let next = next.map(|it| it + top);
            step(ui, theme, at(place).corner(), (*mark, next));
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
        for (id, place, row) in &placed.rows {
            ui.place(id, at(place));
            // As far out at its right as at its left.
            let right = inside.right - place.left;
            row.show(ui, theme, (id, at(place), right), false);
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
            let Some(control) = ui.control(id) else {
                continue;
            };
            let place = at(place);
            ui.place(id, place);
            let name = (control.name.as_str(), Some(id) == current.as_ref());
            tab(ui, theme, name, place);
            if ui.is_marked(id) {
                ring(ui, theme, place);
            }
        }
        for (id, place) in &placed.actions {
            if *id == Id::More {
                self.put(ui, id, at(place));
            } else {
                self.actions.show(ui, theme, id, at(place));
            }
        }
        if let Some(line) = &placed.sending {
            let said = ui.control(&Id::Region(Region::Sending));
            let said = said.map_or("", |it| it.name.as_str());
            say(ui, theme, at(line), (said, true));
        }
        outline(ui.backend, theme, &placed.outlines, Point::new(left, top));
        if let Some(status) = &placed.standing {
            self.show_standing(ui, theme, at(status));
        }
        let Some(talk) = &placed.talk else {
            return;
        };
        let talk = at(talk);
        self.show_talk(ui, theme, talk, placed.decisions.as_deref());
        ui.backend
            .edge(talk, theme.radius.s, theme.width.thin, theme.rule);
        if let Some(empty) = ui.control(&Id::Region(Region::Empty)) {
            let mut job = Job::new(&*empty.name, theme.reading(theme.muted));
            job.width = (talk.width() - 2.0 * theme.space.s).max(1.0);
            let words = ui.backend.lay(job);
            let corner = talk.corner().moved(theme.space.s, theme.space.xs);
            let place = Rect::sized(corner, words.width.ceil(), words.height);
            ui.place(&Id::Region(Region::Empty), place);
            ui.within(talk, |ui| ui.backend.text(corner, &words, None));
        }
    }

    /// Takes in which calls wait at the conversation's end, as it is shown. Where a person reads on at the end the first of those
    /// comes into view as it comes, from its top, and they find what it asks before what answers it. Not where another is in view
    /// already, which nothing moves. Says whether it is to come now.
    fn turn_to_calls(&mut self, ui: &Ui<'_, Id>, theme: &Theme, view: Rect) -> bool {
        // Until the session is read nobody knows which calls wait, and one that waits for the end of a press is still to come. One
        // that they were just led to shows already, and the press was for it.
        let chat = self.feed.state().shown_chat();
        let is_read = chat.is_some_and(|chat| chat.thread().shown().is_some());
        let is_known = is_read && (self.shows_all() || self.here.cards.is_led());
        let first = self.first_card();
        let was_at_end = self.here.transcript.is_at_end() || self.here.cards.shows_end;
        let (has_come, goes_on) = match is_known {
            true => {
                let shows = self.here.transcript.shows_waiting();
                self.here.cards.turn_to(first, (was_at_end, shows))
            }
            false => (false, false),
        };
        if goes_on {
            self.here.transcript.follow();
        }
        let window = ui.window();
        let size = (window.width(), window.height());
        let by = (size, theme.em(1.0), ui.backend.fonts());
        self.here.cards.fit(by, view, has_come) || has_come
    }

    /// Shows the conversation, with the calls that wait for a person at its end.
    fn show_talk(
        &mut self,
        ui: &mut Ui<'_, Id>,
        theme: &Theme,
        view: Rect,
        decisions: Option<&Placed>,
    ) {
        let under = decisions.map_or(0.0, |it| it.bottom);
        let has_come = self.turn_to_calls(ui, theme, view);
        self.here.cards.shows_end = false;
        let Some(decisions) = decisions else {
            self.here.transcript.show(ui, theme, view);
            return;
        };
        let (top, bottom) = self.here.transcript.span();
        let over = bottom - top;
        let reach = theme.focus_reach;
        let focus = ui.focus().filter(|id| !Self::is_on_all_calls(id));
        let focus = focus.and_then(|id| decisions.place_to_read(id, reach, view.height()));
        let focus = focus.map(|it| Focused::Part(over + it.top - reach, over + it.bottom + reach));
        let came = self
            .here
            .cards
            .brought(decisions, (under, view.height()), theme.em(SEEN));
        let came = came.map(|(top, bottom)| (over + top, over + bottom));
        let waits = waiting(theme, decisions);
        let transcript = &mut self.here.transcript;
        if has_come {
            transcript.bring_part();
        }
        if transcript.shows_waiting() && !self.here.cards.is_laid_anew() {
            // What stands over the view takes another row or one less as the calls change, which moves none in view. In another
            // width of the window, or another size of text, it goes with the view, whose top may be further down.
            transcript.outstay();
        }
        let sheet = Sheet {
            under,
            around: Around {
                height: over + under,
                focus,
            },
            came,
            waits,
            ..Sheet::default()
        };
        let (_, bottom) = transcript.show_in(ui, theme, view, sheet, None);
        let least = theme.em(SEEN);
        self.here.cards.note(ui, decisions, (bottom, view), least);
        ui.within(view, |ui| {
            self.show_session(ui, theme, decisions, (view, bottom));
        });
    }

    /// Shows how the session stands on its one line, with the mark of what is under way.
    fn show_standing(&self, ui: &mut Ui<'_, Id>, theme: &Theme, line: Rect) {
        let state = self.feed.state();
        let is_busy = match state.view() {
            View::Session(view) => {
                let stands = state.standing(view.session);
                matches!(stands, Standing::Sending | Standing::Answering) || self.checks_long()
            }
            _ => false,
        };
        // They are one text on the line, so each stands on all of it.
        for region in self.on_the_line().map(Id::Region) {
            if ui.control(&region).is_some() {
                ui.place(&region, line);
            }
        }
        let said = self.stands_on_its_line(ui);
        say(ui, theme, line, (&said, is_busy));
    }

    /// How the session stands, and what is said of the sub-agent whose side shows, one after the other.
    fn stands_on_its_line(&self, ui: &Ui<'_, Id>) -> String {
        let said = self
            .on_the_line()
            .map(|it| ui.control(&Id::Region(it)).map(|it| it.name.as_str()));
        let said = said.into_iter().flatten().filter(|it| !it.is_empty());
        said.collect::<Vec<_>>().join(" ")
    }

    /// What may be told of on the line that says how the session stands, in order.
    fn on_the_line(&self) -> [Region; 3] {
        [
            self.standing_region(),
            Region::ReadingSide,
            Region::EndedSide,
        ]
    }

    /// Shows a text in its box, with what scrolls with it over it and under it: that of an item, or the conversation where a
    /// session scrolls as one.
    fn show_text(
        &mut self,
        ui: &mut Ui<'_, Id>,
        theme: &Theme,
        view: Rect,
        [over, under]: &[Placed; 2],
    ) {
        ui.place(&Id::Region(Region::Listed), view);
        let reach = theme.focus_reach;
        let has_come = self.turn_to_calls(ui, theme, view);
        // Who is typing a message keeps that in view, and reads over it that the answer waits for them, with what leads there.
        if has_come && !self.is_typing() {
            self.here.transcript.bring_part();
        }
        let (top, bottom) = self.here.transcript.span();
        let over_calls = over.bottom + bottom - top;
        let came = self
            .here
            .cards
            .brought(under, (under.in_box, view.height()), theme.em(SEEN));
        let came = came.map(|(top, bottom)| (over_calls + top, over_calls + bottom));
        // What they type in has its place instead.
        let waits = match self.is_typing() {
            true => Vec::new(),
            false => waiting(theme, under),
        };
        let focus = ui.focus().filter(|id| !Self::is_on_all_calls(id));
        let whole = (&TALK, (top, bottom));
        let sheet = Sheet {
            came,
            waits,
            ..sheet(theme, focus, whole, ([over, under], view.height()))
        };
        let pieces = |each: &mut dyn FnMut(&Id, (f32, f32))| over.each(0.0, each);
        let held = Over {
            region: &Id::Region(Region::Listed),
            height: over.bottom,
            pieces: &pieces,
        };
        let transcript = &mut self.here.transcript;
        let (top, bottom) = transcript.show_in(ui, theme, view, sheet, Some(&held));
        let (within, _) = divide(view);
        let end = bottom + under.in_box;
        self.here.cards.shows_end = under.in_box > 0.0 && end <= view.bottom;
        let least = theme.em(SEEN);
        self.here.cards.note(ui, under, (bottom, view), least);
        ui.within(view, |ui| {
            let place = Rect::new(view.left + reach, top, within.right - reach, end);
            let (round, thin) = (theme.radius.s, theme.width.thin);
            ui.backend.edge(place, round, thin, theme.rule);
            self.show_session(ui, theme, over, (view, top - over.bottom));
            self.show_session(ui, theme, under, (view, bottom));
            self.show_beside(ui, theme, under, (view.left, bottom));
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
        let pieces = |each: &mut dyn FnMut(&Id, (f32, f32))| listed.each(0.0, each);
        let scrolled = Scrolled::still(listed.bottom, focus, &pieces);
        let place = (&region, view, 0.0);
        self.show_body(Which::Listed, ui, theme, place, scrolled, |it, ui, top| {
            it.show_session(ui, theme, listed, (view, top));
        });
    }
}

/// How what stands over and under an item's text or its pages scrolls with it: `whole`, which was in this span.
pub(super) fn sheet(
    theme: &Theme,
    focus: Option<&Id>,
    (whole, (top, bottom)): (&Id, (f32, f32)),
    ([over, under], high): ([&Placed; 2], f32),
) -> Sheet {
    Sheet {
        under: under.bottom,
        inset: theme.focus_reach,
        around: Around {
            height: over.bottom + under.bottom,
            focus: focused_beside(theme, focus, (whole, (top, bottom)), ([over, under], high)),
        },
        ..Sheet::default()
    }
}

/// Where what has the focus is in what scrolls: `whole`, which was in this span, and what stands over it and under it, in a view this
/// high.
fn focused_beside(
    theme: &Theme,
    focus: Option<&Id>,
    (whole, (top, bottom)): (&Id, (f32, f32)),
    ([over, under], high): ([&Placed; 2], f32),
) -> Option<Focused> {
    let reach = theme.focus_reach;
    let id = focus?;
    if id == whole {
        // Its beginning is enough.
        return Some(Focused::Rows(FIRST));
    }
    let under = || {
        let place = under.place_to_read(id, reach, high);
        let place = place.or_else(|| under.place_beside(id))?;
        Some(place.moved(0.0, over.bottom + bottom - top))
    };
    let place = over.place(id).or_else(under)?;
    Some(Focused::Part(place.top - reach, place.bottom + reach))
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

/// The path of the context, or until it is read what stands for it.
fn path_of(ui: &Ui<'_, Id>) -> Option<String> {
    let path = ui.control(&Id::Region(Region::Path));
    let path = path.or_else(|| ui.control(&TOP));
    path.map(|it| it.name.to_string())
}

/// The path is said where the heading has its place, but where the layout has a place for each.
pub(super) fn place_path(ui: &Ui<'_, Id>, placed: &mut Placed) {
    if placed.place(&Id::Region(Region::Path)).is_some() {
        return;
    }
    if let Some(place) = placed.place(&TOP) {
        placed.stands(ui, Region::Path, place);
    }
}

/// Why something failed, laid out this wide.
pub(super) fn failed(
    ui: &mut Ui<'_, Id>,
    theme: &Theme,
    region: Region,
    width: f32,
) -> Option<Rc<Laid>> {
    let failure = ui.control(&Id::Region(region))?;
    let mut job = Job::new(&*failure.name, theme.reading(theme.danger.ink));
    job.width = width;
    Some(ui.backend.lay(job))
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
