//! A conversation: messages, answers that grow, and one selection across all of them.
//!
//! The selection, its highlight, and what is copied are in [`native_markdown::Selection`].

mod describe;
mod lead;
mod pointer;
mod rows;
mod shaped;
mod title;

use crate::{Grip, Theme, declare_grips, ring, show_grips};
use describe::Describing;
use lead::lead;
use native_markdown::{
    At, Block, Change, Command, Content, Conversation, Reference, Scroll, Selection, Speaker, Title,
};
use native_toolkit::controls::aria::{Node, Role};
use native_toolkit::controls::{Key, Kind, Modifiers, Press};
use native_toolkit::{
    Backend, Control, Groups, Hint, Job, List, Many, Page, Point, Rect, Shape, Stop, Style, Ui,
    node_id,
};
use pointer::Pointer;
use rows::{around, beside, estimate, is_title, room};
use shaped::Shaped;
use std::hash::Hash;
use std::ops::Range;

/// How many blocks of what a person wrote are laid out together, for its box to be as wide as the widest. One of more
/// has all the room there is.
const TOGETHER: usize = 12;

/// A link, by its message and where it stands in the message's source.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct LinkKey {
    /// The message's number.
    pub message: usize,
    /// The link's place in it.
    pub source: usize,
}

/// Something to use in a conversation.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Inside {
    /// A link.
    Link(LinkKey),
    /// The title that opens and folds the message with this number.
    Fold(usize),
}

/// Something to use in it, as it stands now.
enum Held {
    Link(Reference),
    Fold(usize),
}

impl Held {
    fn at(&self) -> At {
        match self {
            Self::Link(link) => link.at,
            Self::Fold(message) => At {
                message: *message,
                block: 0,
                text: 0,
                offset: 0,
            },
        }
    }

    fn key(&self) -> Inside {
        match self {
            Self::Link(link) => Inside::Link(LinkKey {
                message: link.at.message,
                source: link.source,
            }),
            Self::Fold(message) => Inside::Fold(*message),
        }
    }
}

/// What the program calls the controls of a transcript.
#[derive(Clone, Copy, Debug)]
pub struct Names<I> {
    /// The conversation itself.
    pub whole: I,
    /// A link in it.
    pub link: fn(LinkKey) -> I,
    /// What opens and folds a message, by the message's number.
    pub fold: fn(usize) -> I,
    /// What a name is of.
    pub read: fn(&I) -> Option<Inside>,
    /// What selects by touch.
    pub touch: fn(Grip) -> I,
}

/// Shows a [`Conversation`], and lets the person read, select, copy, and follow links.
///
/// Where the end is in view, it stays in view as more arrives, until the person scrolls up or selects
/// something.
///
/// A message changes in one way, [`Self::set`], whether a word arrives in it, a citation resolves, or it is another
/// message now; [`Self::push`] is the same for text at its end. The person's place, the selection, the focus, and what
/// is open stay through each, as [`Selection::after`] and [`Conversation::set`] say.
pub struct Transcript<I> {
    name: &'static str,
    names: Names<I>,
    conversation: Conversation,
    /// Every block, by its message and its place there.
    list: List<(usize, usize), Shaped>,
    /// The first row of each message.
    starts: Vec<usize>,
    /// Every link and every title that folds, in order.
    held: Vec<Held>,
    version: u64,
    selection: Option<Selection>,
    pointer: Pointer,
    /// Whether a finger made the selection, which then has handles and a menu.
    is_touched: bool,
    /// The size of the text it was last shown in.
    text: f32,
    /// Whether a message was opened or folded since it was last shown.
    has_folded: bool,
}

/// Where everything is on the screen in this frame.
#[derive(Clone, Copy)]
struct View {
    /// What shows the conversation, without the scroll bar.
    rect: Rect,
    /// Where the text starts, and how wide it is.
    left: f32,
    width: f32,
}

impl<I: Clone + PartialEq + Hash> Transcript<I> {
    /// An empty one. `name` tells it from other lists in the same window.
    pub fn new(name: &'static str, names: Names<I>) -> Self {
        Self {
            name,
            names,
            conversation: Conversation::default(),
            list: List::new(name, true),
            starts: Vec::new(),
            held: Vec::new(),
            has_folded: false,
            version: 0,
            selection: None,
            pointer: Pointer::default(),
            is_touched: false,
            text: Theme::TEXT,
        }
    }

    /// What it shows.
    pub fn conversation(&self) -> &Conversation {
        &self.conversation
    }

    /// The letters that are selected, as they would be copied.
    pub fn selected(&self) -> Option<String> {
        let range = self.selection?.range(&self.conversation)?;
        Some(self.conversation.copy(range))
    }

    /// Lets go of the selection.
    pub fn deselect(&mut self) {
        self.selection = None;
        self.is_touched = false;
    }

    /// Goes to the end, and stays there as more arrives.
    pub fn follow(&mut self) {
        self.list.follow();
    }

    /// Starts a message, and returns its number.
    pub fn add(&mut self, speaker: Speaker) -> usize {
        let message = self.conversation.add(speaker);
        self.starts.push(self.list.rows().len());
        self.changed(message, Change { from: 0, kept: 0 });
        if let Some(row) = self.starts[message].checked_sub(1) {
            // It isn't the last any more.
            self.space(row);
        }
        message
    }

    /// Adds text to a message.
    ///
    /// # Panics
    ///
    /// If there is no such message.
    pub fn push(&mut self, message: usize, text: &str) {
        let change = self.conversation.push(message, text);
        self.shows(message, change);
    }

    /// Makes a message say this, whatever it said before.
    ///
    /// # Panics
    ///
    /// If there is no such message.
    pub fn set(&mut self, message: usize, content: &Content<'_>) {
        let grows = self.conversation.is_grown_by(message, content);
        let stood = self
            .selection
            .filter(|_| !grows)
            .map(|it| it.stand(&self.conversation, message));
        let change = self.conversation.set(message, content);
        if let (Some(selection), Some(stood)) = (self.selection, stood) {
            self.selection = selection.after(stood, &self.conversation);
            self.is_touched &= self.selection.is_some();
        }
        self.shows(message, change);
    }

    /// Takes away the messages from this one on.
    pub fn truncate(&mut self, count: usize) {
        if count >= self.starts.len() {
            return;
        }
        if self.selection.is_some_and(|it| it.is_in(count)) {
            self.deselect();
        }
        self.conversation.truncate(count);
        let first = self.starts[count];
        self.starts.truncate(count);
        self.list
            .replace(first..self.list.rows().len(), Vec::new(), 0);
        let end = self.held.partition_point(|it| it.at().message < count);
        self.held.truncate(end);
        self.version += 1;
        if let Some(row) = first.checked_sub(1) {
            // It is the last again.
            self.space(row);
        }
    }

    /// Opens a message that its title folds, or folds it. What a person reads stays where it is.
    fn fold(&mut self, message: usize) {
        if !self.conversation.fold(message) {
            return;
        }
        self.list.hold();
        self.has_folded = true;
        self.shows(message, Change { from: 0, kept: 0 });
    }

    /// Takes over what a message shows, of which these blocks may have changed.
    fn shows(&mut self, message: usize, change: Change) {
        let Change { from, kept } = change;
        let blocks = self.conversation.messages()[message].blocks().len();
        if from == blocks && self.rows_of(message).len() == blocks {
            return;
        }
        // What a person wrote stands in one box, as wide as the widest of its blocks.
        let is_boxed = self.conversation.messages()[message].speaker == Speaker::Person;
        let from = if is_boxed { 0 } else { from };
        self.changed(message, Change { from, kept });
        let before = |at: At| (at.message, at.block) < (message, from);
        let start = self.held.partition_point(|it| before(it.at()));
        let end = self.held.partition_point(|it| it.at().message <= message);
        let folds = self.conversation.messages()[message].is_open().is_some();
        let fold = (folds && from == 0).then_some(Held::Fold(message));
        let links = self.conversation.links(message, from).into_iter();
        let links = links.filter(|link| lead(&link.words, &link.target).is_some());
        let more: Vec<_> = fold.into_iter().chain(links.map(Held::Link)).collect();
        self.held.splice(start..end, more);
        self.version += 1;
    }

    /// Takes over a message's blocks, of which these have changed.
    fn changed(&mut self, message: usize, Change { from, kept }: Change) {
        let old = self.rows_of(message);
        let blocks = self.conversation.messages()[message].blocks();
        let width = self.list.width().unwrap_or(700.0);
        let rows = blocks.iter().enumerate().skip(from).map(|(index, block)| {
            let height = estimate(block, width, self.text);
            let around = around(&self.conversation, message, index);
            ((message, index), height, around)
        });
        let rows: Vec<_> = rows.collect();
        let new = old.start + from + rows.len();
        self.list.replace(old.start + from..old.end, rows, kept);
        for start in &mut self.starts[message + 1..] {
            *start = *start + new - old.end;
        }
        if from > 0 {
            self.space(old.start + from - 1);
        }
    }

    fn space(&mut self, row: usize) {
        let (message, block) = self.list.rows()[row].key;
        let around = around(&self.conversation, message, block);
        self.list.set_around(row, around);
    }

    fn rows_of(&self, message: usize) -> Range<usize> {
        let end = self.starts.get(message + 1).copied();
        self.starts[message]..end.unwrap_or(self.list.rows().len())
    }

    /// Declares its controls: itself, with the keys that are heard in it, and each link.
    pub fn declare<'a, C: Clone + 'a>(&'a self, page: &mut Page<'a, I, C>, wrap: fn(Command) -> C) {
        let control = Modifiers {
            control: true,
            ..Modifiers::NONE
        };
        let press = |letter| Press {
            modifiers: control,
            ..Key::Char(letter).into()
        };
        let keys = vec![
            (press('a'), wrap(Command::SelectAll)),
            (Key::Escape.into(), wrap(Command::ClearSelection)),
        ];
        let whole = Control {
            stop: Stop::Tab,
            ..Control::inert("Conversation", Role::Log)
        };
        page.open(self.names.whole.clone(), whole, keys);
        // The toolkit's own keys move it.
        page.scrolls(self.name);
        page.add_many(
            self.name,
            Inner {
                transcript: self,
                wrap,
            },
        );
        if self.is_touched && self.selected().is_some() {
            declare_grips(page, self.names.touch, wrap(Command::Copy));
        }
        page.close();
        // What is selected can be copied from anywhere.
        page.hear(press('c'), wrap(Command::Copy));
        if let Some(first) = self.first_held() {
            page.detour(self.names.whole.clone(), first);
        }
    }

    /// Where Tab goes from the whole: to the first link or title after the selection, or else in view. Those above
    /// are a Shift and Tab away.
    fn first_held(&self) -> Option<I> {
        let selection = self.selection;
        let selection = selection.and_then(|selection| selection.place(&self.conversation));
        let from = selection.or_else(|| {
            let row = self.list.rows().get(self.list.shown().start)?;
            let (message, block) = row.key;
            Some(At {
                message,
                block,
                text: 0,
                offset: 0,
            })
        })?;
        let first = self.held.partition_point(|it| it.at() < from);
        self.held.get(first).map(|it| self.name_of(it))
    }

    fn name_of(&self, held: &Held) -> I {
        match held.key() {
            Inside::Link(key) => (self.names.link)(key),
            Inside::Fold(message) => (self.names.fold)(message),
        }
    }

    fn held(&self, id: &I) -> Option<usize> {
        let key = (self.names.read)(id)?;
        let (Inside::Link(LinkKey { message, .. }) | Inside::Fold(message)) = key;
        let from = |message| self.held.partition_point(|it| it.at().message < message);
        let own = from(message)..from(message + 1);
        let place = self.held[own.clone()]
            .iter()
            .position(|it| it.key() == key)?;
        Some(own.start + place)
    }

    /// Shows it. What the person asks for comes from its controls, and [`Self::run`] does it.
    pub fn show(&mut self, ui: &mut Ui<'_, I>, theme: &Theme, outer: Rect) {
        let (rect, track) = List::<(usize, usize), Shaped>::divide(outer);
        let margin = theme.space.s;
        let width = (rect.width() - 2.0 * margin).max(1.0);
        let view = View {
            rect,
            left: (rect.left + margin).round(),
            width: width.floor(),
        };
        self.text = theme.text;
        ui.place_drag(&self.names.whole, rect);
        self.settle(ui, theme, view);
        self.reveal(ui, theme, view);
        self.follow_pointer(ui, view);
        self.list.scroll(ui, outer);
        self.drag(ui, view);
        self.settle(ui, theme, view);
        if std::mem::take(&mut self.has_folded) && self.list.is_at_end() {
            // Its end shows again, or still, and what arrives there is followed as before.
            self.list.follow();
        }
        ui.within(rect, |ui| self.paint(ui, theme, view));
        self.list.paint_bar(ui, track);
        if self.is_touched && self.selected().is_some() {
            let ends = self.ends(view);
            show_grips(ui, theme, self.names.touch, rect, ends);
        }
        if ui.is_marked(&self.names.whole) {
            ring(ui, theme, rect.inset(4.0, 4.0));
        }
        self.describe(ui, theme, view);
        let mut lay = lay(&self.conversation, theme, view.width);
        if self.list.measure(ui.budget(), &mut lay) {
            ui.backend.wake();
        }
    }

    /// Does what was asked for, by a person or by a program. Returns a command that isn't the
    /// conversation's to run: where a link leads is for the rest of the program to know.
    pub fn run(&mut self, command: Command, backend: &mut dyn Backend) -> Option<Command> {
        backend.wake();
        let list = &mut self.list;
        match command {
            Command::Copy => self.copy(backend),
            Command::SelectAll => {
                list.hold();
                self.selection = Selection::all(&self.conversation);
            }
            Command::ClearSelection => self.deselect(),
            Command::Scroll(Scroll::Start) => list.scroll_to(0.0),
            Command::Scroll(Scroll::End) => list.follow(),
            Command::Scroll(Scroll::Up) => list.scroll_lines(-1.0),
            Command::Scroll(Scroll::Down) => list.scroll_lines(1.0),
            Command::Scroll(Scroll::PageUp) => list.scroll_pages(-1.0),
            Command::Scroll(Scroll::PageDown) => list.scroll_pages(1.0),
            Command::Fold(message) => self.fold(message),
            Command::Open(_) => return Some(command),
        }
        None
    }

    fn copy(&mut self, backend: &mut dyn Backend) {
        let Some(selection) = self.selection else {
            return;
        };
        if let Some(clicked) = selection.clicked(&self.conversation) {
            // Only clicked: the passage there is meant, and shown as what was copied.
            self.selection = Some(clicked);
        }
        if let Some(text) = self.selected() {
            backend.copy(text);
        }
        if self.is_touched {
            // As on a phone, copying is the end of it.
            self.deselect();
        }
    }

    fn settle(&mut self, ui: &mut Ui<'_, I>, theme: &Theme, view: View) {
        let mut lay = lay(&self.conversation, theme, view.width);
        let look = theme.look(view.width);
        self.list.settle(ui.budget(), view.rect, &look, &mut lay);
    }

    /// Brings into view the link or the title that the keyboard has just reached, and what an accessibility tool asks for.
    fn reveal(&mut self, ui: &mut Ui<'_, I>, theme: &Theme, view: View) {
        let wanted = ui.wanted(self.name);
        let focus = ui.focus().filter(|_| ui.has_gone());
        let held = focus.and_then(|id| self.held(id)).or_else(|| {
            let is_it = |it: &Held| Some(node_id(&self.name_of(it))) == wanted;
            self.held
                .iter()
                .position(|it| wanted.is_some() && is_it(it))
        });
        let (row, part) = if let Some(held) = held {
            let held = &self.held[held];
            let at = held.at();
            let part = match held {
                Held::Link(link) => Some((at.text, at.offset..link.end)),
                Held::Fold(_) => None,
            };
            (self.starts[at.message] + at.block, part)
        } else {
            let mut rows = self.list.rows().iter();
            let is_it = |key| Some(node_id(&(self.name, key))) == wanted;
            let Some(row) = wanted.and_then(|_| rows.position(|row| is_it(row.key))) else {
                return;
            };
            (row, None)
        };
        {
            let mut lay = lay(&self.conversation, theme, view.width);
            self.list.reveal(ui.budget(), row, &mut lay, |shaped| {
                let (text, range) = part?;
                let rects = shaped.rects(text, &range).into_iter();
                rects.reduce(Rect::join).map(|it| (it.top, it.bottom))
            });
        }
        self.settle(ui, theme, view);
    }

    fn describe(&mut self, ui: &mut Ui<'_, I>, theme: &Theme, view: View) {
        let messages = self.conversation.messages();
        let groups = Groups {
            starts: &self.starts,
            node: &|message| {
                let mut node = Node::new(Role::Article);
                let label = match messages[message].speaker {
                    Speaker::Person => "You",
                    Speaker::Answer => "Answer",
                    Speaker::Refusal => "Refusal",
                    Speaker::Step => "Step",
                };
                let title = messages[message].title();
                node.label = Some(title.map_or_else(|| label.to_owned(), Title::words));
                node
            },
            part: Role::Section,
            moving: 4,
        };
        let (name, names) = (self.name, &self.names);
        let id = |key: &(usize, usize)| node_id(&(name, *key));
        self.list
            .describe(ui, view.left, &groups, id, |key, shaped, nodes| {
                let (message, block) = *key;
                let link = |source| node_id(&(names.link)(LinkKey { message, source }));
                let is_open = messages[message].is_open().filter(|_| block == 0);
                // The same whether it is in view or not, so the box of what a person wrote is told as the widest it gets.
                let content = &messages[message].blocks()[block];
                let speaker = messages[message].speaker;
                let beside = beside(theme, speaker, content, view.width);
                let describing = Describing {
                    id: id(key),
                    shift: shaped.map_or(0.0, |it| it.inset - beside.0),
                    fold: is_open.map(|_| node_id(&(names.fold)(message))),
                    is_open: is_open == Some(true),
                    link: &link,
                    block: content,
                    shaped,
                    nodes,
                };
                let mut node = describing.block();
                if speaker == Speaker::Refusal {
                    node.role = Role::Alert;
                }
                (node, beside)
            });
    }

    /// The boxes around a link or a title on the screen, where it's in view.
    fn rects_of(&self, view: View, held: &Held) -> Vec<Rect> {
        let at = held.at();
        let row = self.starts[at.message] + at.block;
        if !self.list.shown().contains(&row) {
            return Vec::new();
        }
        let origin = self.origin(view, row);
        let shaped = &self.list.rows()[row].laid;
        let rects = match held {
            Held::Link(link) => shaped.rects(at.text, &(at.offset..link.end)),
            Held::Fold(_) => vec![Rect::new(0.0, 0.0, shaped.reach, shaped.height)],
        };
        let rects = rects.into_iter();
        rects.map(|rect| rect.moved(origin.x, origin.y)).collect()
    }

    /// The top left corner of a row on the screen.
    fn origin(&self, view: View, row: usize) -> Point {
        let inset = self.list.rows()[row].laid.inset;
        Point::new(view.left + inset, self.list.top(row))
    }

    fn paint(&self, ui: &mut Ui<'_, I>, theme: &Theme, view: View) {
        let range = self.selection;
        let range = range.and_then(|selection| selection.range(&self.conversation));
        self.paint_boxes(ui.backend, theme, view);
        for index in self.list.shown() {
            let row = &self.list.rows()[index];
            let (message, number) = row.key;
            let block = &self.conversation.messages()[message].blocks()[number];
            let selected = |text: usize| -> Option<(Range<usize>, bool)> {
                let range = range?;
                let at = At {
                    message,
                    block: number,
                    text,
                    offset: 0,
                };
                let part = self.conversation.part(range, at)?;
                Some((part, at < range.1.start()))
            };
            let origin = self.origin(view, index);
            let time = ui.time();
            let backend = &mut *ui.backend;
            if let (native_markdown::Kind::Title(title), Some(laid)) =
                (&block.kind, row.laid.title())
            {
                title::paint(backend, theme, title, laid, (origin, time));
                continue;
            }
            row.laid
                .paint(backend, view.rect, theme, origin, block, selected);
        }
        let held = self.pointer.held_at();
        let is_dragging = held.is_some() && range.is_some();
        let pointer = ui.pointer_on(&self.names.whole).or(held);
        let mut shape = Shape::Text;
        for held in self.held_shown() {
            let held = &self.held[held];
            let id = self.name_of(held);
            let rects = self.rects_of(view, held);
            if let (Held::Link(link), Some(around)) =
                (held, rects.iter().copied().reduce(Rect::join))
                && !is_dragging
                && (ui.pointer_on(&id).is_some() || ui.is_marked(&id))
                && let Some(lead) = lead(&link.words, &link.target)
            {
                tell_where(ui, theme, view, &id, around, &lead.shown);
            }
            for rect in rects {
                ui.place(&id, rect);
                if !is_dragging && pointer.is_some_and(|at| rect.contains(at)) {
                    shape = Shape::Hand;
                }
                if ui.is_marked(&id) {
                    ring(ui, theme, rect);
                }
            }
        }
        if pointer.is_some() {
            ui.backend.point(shape);
        }
    }

    /// The boxes behind what the person wrote, and behind quotes.
    fn paint_boxes(&self, backend: &mut dyn Backend, theme: &Theme, view: View) {
        let rows = self.list.rows();
        let block = |row: usize| {
            let (message, block) = rows[row].key;
            &self.conversation.messages()[message].blocks()[block]
        };
        let mut next = self.list.shown().start;
        while next < self.list.shown().end {
            let (message, _) = rows[next].key;
            let own = self.rows_of(message);
            let is_person = self.conversation.messages()[message].speaker == Speaker::Person;
            let (from, to) = if is_title(block(next)) {
                next += 1;
                continue;
            } else if is_person {
                let titled = usize::from(is_title(block(own.start)));
                (own.start + titled, own.end)
            } else if block(next).quotes > 0 {
                let is_quoted = |row: &usize| block(*row).quotes > 0;
                let before = (own.start..next).rev().take_while(is_quoted).count();
                let after = (next..own.end).take_while(is_quoted).count();
                (next - before, next + after)
            } else {
                next += 1;
                continue;
            };
            let depth = (from..to).map(|row| block(row).depth).min().unwrap_or(0);
            let (padding, left) = if is_person {
                let inset = rows[next].laid.inset;
                (theme.space.xs, inset - theme.space.xs)
            } else {
                (theme.space.xs2, shaped::list_indent(theme, depth))
            };
            let whole = Rect::new(
                view.left + left,
                self.list.top(from) - padding,
                view.left + view.width,
                self.list.top(to - 1) + rows[to - 1].height + padding,
            );
            backend.fill(whole, theme.radius.m, theme.bg.raised);
            next = to;
        }
    }
}

/// Lays a block out, as a list asks for it.
fn lay<'a>(
    conversation: &'a Conversation,
    theme: &'a Theme,
    width: f32,
) -> impl FnMut(&mut dyn Backend, &(usize, usize), &mut Shaped) -> f32 + 'a {
    move |backend, (message, block), shaped| {
        let said = &conversation.messages()[*message];
        let block = &said.blocks()[*block];
        let earlier = std::mem::take(shaped);
        let shape = |backend: &mut dyn Backend, block: &Block, earlier: Shaped| {
            let room = room(theme, said.speaker, block, width);
            let who = (said.speaker, said.is_open() == Some(true));
            Shaped::new(backend, theme, who, block, room, earlier)
        };
        *shaped = shape(backend, block, earlier);
        if said.speaker == Speaker::Person {
            // At the right, in a box as wide as the widest of its blocks.
            let own = shaped.reach;
            if is_title(block) {
                shaped.inset = width - own;
            } else {
                let all = said.blocks().iter().filter(|it| !is_title(it));
                let wide = if all.clone().count() > TOGETHER {
                    room(theme, said.speaker, block, width)
                } else {
                    all.map(|it| shape(backend, it, Shaped::default()).reach)
                        .fold(own, f32::max)
                };
                shaped.inset = width - wide - theme.space.xs;
            }
        }
        shaped.height
    }
}

/// Shows where a link leads as soon as a person is on it, as a browser's status line does, so that they have seen it
/// before they follow it.
fn tell_where<I: Clone + PartialEq + Hash>(
    ui: &mut Ui<'_, I>,
    theme: &Theme,
    view: View,
    id: &I,
    around: Rect,
    shown: &str,
) {
    let mut job = Job::new(
        shown,
        Style {
            color: theme.bg.base,
            ..theme.notes()
        },
    );
    job.width = view.width;
    let hint = Hint {
        words: ui.backend.lay(job),
        ground: theme.ink,
        pad: (theme.space.xs2, theme.space.xs3),
        gap: theme.space.xs3,
        waits: false,
    };
    ui.hint(id, around, hint);
}

/// The links and the titles that fold of a transcript, each a control.
struct Inner<'a, I, C> {
    transcript: &'a Transcript<I>,
    wrap: fn(Command) -> C,
}

impl<I: Clone + PartialEq + Hash, C> Many<I, C> for Inner<'_, I, C> {
    fn count(&self) -> usize {
        self.transcript.held.len()
    }

    fn id(&self, index: usize) -> I {
        self.transcript.name_of(&self.transcript.held[index])
    }

    fn index(&self, id: &I) -> Option<usize> {
        self.transcript.held(id)
    }

    fn control(&self, index: usize) -> Control<C> {
        match &self.transcript.held[index] {
            Held::Link(link) => {
                let open = (self.wrap)(Command::Open(link.target.clone()));
                Control::new(link.words.as_str(), Kind::Link(open))
            }
            Held::Fold(message) => {
                let messages = self.transcript.conversation.messages();
                let title = messages[*message].title().map(Title::words);
                let fold = (self.wrap)(Command::Fold(*message));
                Control::button(title.unwrap_or_default(), fold)
            }
        }
    }

    fn version(&self) -> u64 {
        self.transcript.version
    }

    fn stop(&self) -> Option<usize> {
        None
    }
}
