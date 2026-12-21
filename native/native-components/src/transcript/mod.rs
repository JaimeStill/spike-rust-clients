//! A conversation: messages, answers that grow, and one selection across all of them.
//!
//! The selection, its highlight, and what is copied are in [`native_markdown::Selection`].

mod describe;
mod pointer;
mod rows;
mod shaped;

use crate::{Grip, Theme, declare_grips, ring, show_grips};
use describe::Describing;
use native_markdown::{At, Command, Conversation, Reference, Scroll, Selection, Speaker};
use native_toolkit::accesskit::{Node, Role as Access};
use native_toolkit::router::{Key, Modifiers, Press, Role};
use native_toolkit::{
    Backend, Control, Groups, List, Many, Page, Point, Rect, Shape, Stop, Ui, node_id,
};
use pointer::Pointer;
use rows::{around, estimate, inset};
use shaped::Shaped;
use std::hash::Hash;
use std::ops::Range;

/// The widest the text gets, in em: layout, not a token.
const WIDEST: f32 = 48.0;

/// A link, by its message and where it stands in the message's source.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct LinkKey {
    /// The message's number.
    pub message: usize,
    /// The link's place in it.
    pub source: usize,
}

/// What the program calls the controls of a transcript.
#[derive(Clone, Copy, Debug)]
pub struct Names<I> {
    /// The conversation itself.
    pub whole: I,
    /// A link in it.
    pub link: fn(LinkKey) -> I,
    /// The link that a name is of.
    pub read: fn(&I) -> Option<LinkKey>,
    /// What selects by touch.
    pub touch: fn(Grip) -> I,
}

/// Shows a [`Conversation`], and lets the person read, select, copy, and follow links.
///
/// Where the end is in view, it stays in view as more arrives, until the person scrolls up or selects
/// something.
pub struct Transcript<I> {
    name: &'static str,
    names: Names<I>,
    conversation: Conversation,
    /// Every block, by its message and its place there.
    list: List<(usize, usize), Shaped>,
    /// The first row of each message.
    starts: Vec<usize>,
    /// Every link, in order.
    links: Vec<Reference>,
    version: u64,
    selection: Option<Selection>,
    pointer: Pointer,
    /// Whether a finger made the selection, which then has handles and a menu.
    is_touched: bool,
    /// The size of the text it was last shown in.
    text: f32,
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
            links: Vec::new(),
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

    /// Starts a message, and returns its number.
    pub fn add(&mut self, speaker: Speaker) -> usize {
        let message = self.conversation.add(speaker);
        self.starts.push(self.list.rows().len());
        self.changed(message, 0);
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
        let from = self.conversation.push(message, text);
        self.changed(message, from);
        let before = |at: At| (at.message, at.block) < (message, from);
        let start = self.links.partition_point(|link| before(link.at));
        let end = self
            .links
            .partition_point(|link| link.at.message <= message);
        let more = self.conversation.links(message, from);
        self.links.splice(start..end, more);
        self.version += 1;
    }

    /// Takes over a message's blocks, of which those from `from` on have changed.
    fn changed(&mut self, message: usize, from: usize) {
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
        self.list.replace(old.start + from..old.end, rows);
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
        let shift = Modifiers {
            shift: true,
            ..Modifiers::NONE
        };
        let control = Modifiers {
            control: true,
            ..Modifiers::NONE
        };
        let scrolls = [
            (Key::Up, Modifiers::NONE, Scroll::Up),
            (Key::Down, Modifiers::NONE, Scroll::Down),
            (Key::Home, Modifiers::NONE, Scroll::Start),
            (Key::End, Modifiers::NONE, Scroll::End),
            (Key::PageUp, Modifiers::NONE, Scroll::PageUp),
            (Key::PageDown, Modifiers::NONE, Scroll::PageDown),
            (Key::Space, shift, Scroll::PageUp),
            (Key::Space, Modifiers::NONE, Scroll::PageDown),
        ];
        let press = |key, modifiers, repeated| Press {
            key,
            modifiers,
            repeated,
            composed: false,
        };
        let scrolls = scrolls.map(|(key, modifiers, scroll)| {
            let press = press(key, modifiers, true);
            (press, wrap(Command::Scroll(scroll)))
        });
        let mut keys = Vec::from(scrolls);
        let all = press(Key::Char('a'), control, false);
        keys.push((all, wrap(Command::SelectAll)));
        keys.push((Key::Escape.into(), wrap(Command::ClearSelection)));
        let whole = Control {
            stop: Stop::Tab,
            ..Control::inert("Conversation", Access::Log)
        };
        page.open(self.names.whole.clone(), whole, keys);
        page.add_many(
            self.name,
            Links {
                transcript: self,
                wrap,
            },
        );
        if self.is_touched && self.selected().is_some() {
            declare_grips(page, self.names.touch, wrap(Command::Copy));
        }
        page.close();
        // What is selected can be copied from anywhere.
        let copy = press(Key::Char('c'), control, false);
        page.hear(copy, wrap(Command::Copy));
        if let Some(first) = self.first_link() {
            page.detour(self.names.whole.clone(), first);
        }
    }

    /// Where Tab goes from the whole: to the first link after the selection, or else in view. Those above
    /// are a Shift and Tab away.
    fn first_link(&self) -> Option<I> {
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
        let link = self.links.partition_point(|link| link.at < from);
        self.links.get(link).map(|link| self.name_of(link))
    }

    fn name_of(&self, link: &Reference) -> I {
        (self.names.link)(LinkKey {
            message: link.at.message,
            source: link.source,
        })
    }

    fn link(&self, id: &I) -> Option<usize> {
        let key = (self.names.read)(id)?;
        let from = |message| self.links.partition_point(|link| link.at.message < message);
        let own = from(key.message)..from(key.message + 1);
        let place = self.links[own.clone()]
            .iter()
            .position(|link| link.source == key.source)?;
        Some(own.start + place)
    }

    /// Shows it. What the person asks for comes from its controls, and [`Self::run`] does it.
    pub fn show(&mut self, ui: &mut Ui<'_, I>, theme: &Theme, outer: Rect) {
        let (rect, track) = List::<(usize, usize), Shaped>::divide(outer);
        let margin = theme.space.s;
        let width = (rect.width() - 2.0 * margin).clamp(1.0, theme.em(WIDEST));
        let view = View {
            rect,
            left: (rect.left + ((rect.width() - width) / 2.0)).round(),
            width: width.floor(),
        };
        self.text = theme.text;
        ui.place_drag(&self.names.whole, rect);
        self.settle(ui, theme, view);
        self.reveal(ui, theme, view);
        self.follow_pointer(ui, theme, view);
        self.list.scroll(ui, outer);
        self.drag(ui, theme, view);
        self.settle(ui, theme, view);
        ui.within(rect, |ui| self.paint(ui, theme, view));
        self.list.paint_bar(ui, track);
        if self.is_touched && self.selected().is_some() {
            let ends = self.ends(theme, view);
            show_grips(ui, theme, self.names.touch, rect, ends);
        }
        if ui.is_marked(&self.names.whole) {
            ring(ui, theme, rect.inset(4.0, 4.0));
        }
        self.tell(ui, theme, view);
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

    /// Brings into view the link that the keyboard has just reached, and what an accessibility tool asks for.
    fn reveal(&mut self, ui: &mut Ui<'_, I>, theme: &Theme, view: View) {
        let wanted = ui.wanted(self.name);
        let focus = ui.focus().filter(|_| ui.has_gone());
        let link = focus.and_then(|id| self.link(id)).or_else(|| {
            let is_it = |link: &Reference| Some(node_id(&self.name_of(link))) == wanted;
            self.links
                .iter()
                .position(|link| wanted.is_some() && is_it(link))
        });
        let (row, part) = if let Some(link) = link {
            let link = &self.links[link];
            let row = self.starts[link.at.message] + link.at.block;
            (row, Some((link.at.text, link.at.offset..link.end)))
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

    fn tell(&mut self, ui: &mut Ui<'_, I>, theme: &Theme, view: View) {
        let messages = self.conversation.messages();
        let groups = Groups {
            starts: &self.starts,
            node: &|message| {
                let mut node = Node::new(Access::Article);
                node.set_label(match messages[message].speaker {
                    Speaker::Person => "You",
                    Speaker::Answer => "Answer",
                    Speaker::Refusal => "Refusal",
                });
                node
            },
            part: Access::Section,
            moving: 4,
        };
        let (name, names) = (self.name, &self.names);
        let id = |key: &(usize, usize)| node_id(&(name, *key));
        self.list
            .tell(ui, view.left, &groups, id, |key, shaped, nodes| {
                let (message, block) = *key;
                let link = |source| node_id(&(names.link)(LinkKey { message, source }));
                let describing = Describing {
                    id: id(key),
                    link: &link,
                    block: &messages[message].blocks()[block],
                    shaped,
                    nodes,
                };
                let mut node = describing.block();
                let speaker = messages[message].speaker;
                if speaker == Speaker::Refusal {
                    node.set_role(Access::Alert);
                    if let Some(live) = native_toolkit::politeness(Access::Alert) {
                        node.set_live(live);
                    }
                }
                (node, inset(theme, speaker))
            });
    }

    /// The boxes around a link on the screen, where it's in view.
    fn rects_of(&self, theme: &Theme, view: View, link: &Reference) -> Vec<Rect> {
        let row = self.starts[link.at.message] + link.at.block;
        if !self.list.shown().contains(&row) {
            return Vec::new();
        }
        let origin = self.origin(theme, view, row);
        let shaped = &self.list.rows()[row].laid;
        let rects = shaped.rects(link.at.text, &(link.at.offset..link.end));
        let rects = rects.into_iter();
        rects.map(|rect| rect.moved(origin.x, origin.y)).collect()
    }

    /// The top left corner of a row on the screen.
    fn origin(&self, theme: &Theme, view: View, row: usize) -> Point {
        let (message, _) = self.list.rows()[row].key;
        let speaker = self.conversation.messages()[message].speaker;
        Point::new(view.left + inset(theme, speaker), self.list.top(row))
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
            let origin = self.origin(theme, view, index);
            let backend = &mut *ui.backend;
            row.laid
                .paint(backend, view.rect, theme, origin, block, selected);
        }
        let held = self.pointer.held_at();
        let is_dragging = held.is_some() && range.is_some();
        let pointer = ui.pointer_on(&self.names.whole).or(held);
        let mut shape = Shape::Text;
        for link in self.links_shown() {
            let id = self.name_of(&self.links[link]);
            for rect in self.rects_of(theme, view, &self.links[link]) {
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
            let (from, to) = if is_person {
                (own.start, own.end)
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
                (theme.space.xs, 0.0)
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
        let width = width - 2.0 * inset(theme, said.speaker);
        let block = &said.blocks()[*block];
        let earlier = std::mem::take(shaped);
        *shaped = Shaped::new(backend, theme, said.speaker, block, width, earlier);
        shaped.height
    }
}

/// The links of a transcript, each a control.
struct Links<'a, I, C> {
    transcript: &'a Transcript<I>,
    wrap: fn(Command) -> C,
}

impl<I: Clone + PartialEq + Hash, C> Many<I, C> for Links<'_, I, C> {
    fn count(&self) -> usize {
        self.transcript.links.len()
    }

    fn id(&self, index: usize) -> I {
        self.transcript.name_of(&self.transcript.links[index])
    }

    fn index(&self, id: &I) -> Option<usize> {
        self.transcript.link(id)
    }

    fn control(&self, index: usize) -> Control<C> {
        let link = &self.transcript.links[index];
        let open = (self.wrap)(Command::Open(link.target.clone()));
        Control::new(link.words.as_str(), Role::Link(open))
    }

    fn version(&self) -> u64 {
        self.transcript.version
    }

    fn stop(&self) -> Option<usize> {
        None
    }
}
