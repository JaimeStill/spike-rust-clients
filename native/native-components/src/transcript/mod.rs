//! A conversation: messages, answers that grow, and one selection across all of them.
//!
//! The selection, its highlight, and what is copied are in [`native_markdown::Selection`].

mod command;
mod describe;
mod lead;
mod pointer;
mod rows;
mod shaped;
mod title;

use crate::pieces::{Each, Pieces};
use crate::{Grip, Theme, declare_grips, look, ring, show_grips};
pub use command::{Command, Scroll};
use describe::Describing;
use lead::lead;
pub use lead::{Destination, Lead};
use native_interface::aria::{Node, NodeId, Role};
use native_interface::{Control, Key, Kind, Many, Modifiers, Press, Stop, node_id};
use native_markdown::{
    At, Block, Change, Content, Conversation, Document, Piece, Reference, Selection, Speaker, Title,
};
use native_surface::{Backend, Job, Point, Rect, Shape, Style};
use native_view::{
    Around, Groups, Hint, LayRow, Laying, List, Listener, Page, Rows, Seen, Target, Ui, Waiting,
    Wanted, Went, divide, show_rows,
};
use pointer::Pointer;
use rows::{around, beside, boxed, estimate, is_title, joins, room};
use shaped::{Shaped, Widths};
use std::cell::RefCell;
use std::fmt::Debug;
use std::hash::Hash;
use std::ops::Range;
use std::sync::Arc;

/// How many blocks of what a person wrote are laid out together, for its box to be as wide as the widest. One of more
/// has all the room there is.
const TOGETHER: usize = 12;

/// A link, by its message and where it stands in the message's source.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct LinkKey {
    /// The message's number.
    pub message: u64,
    /// The link's place in it.
    pub source: usize,
}

/// Something to use in a conversation.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Inside {
    /// A link.
    Link(LinkKey),
    /// The title that opens and folds the message with this key.
    Fold(u64),
}

/// Something to use in it, as it stands now.
enum Held {
    /// A link that can be followed, and where it leads.
    Link(Reference, Box<Lead>),
    Fold(usize),
}

impl Held {
    fn at(&self) -> At {
        match self {
            Self::Link(link, _) => link.at,
            Self::Fold(message) => At {
                message: *message,
                block: 0,
                text: 0,
                offset: 0,
            },
        }
    }

    /// The last block that some of it is in: a link goes on in the next where its block is cut within it.
    fn end(&self) -> At {
        match self {
            Self::Link(link, _) => link.rest.last().map_or(link.at, |(at, _)| *at),
            Self::Fold(_) => self.at(),
        }
    }

    /// What names it, in this conversation.
    fn key(&self, conversation: &Conversation) -> Inside {
        let message = conversation.messages()[self.at().message].key;
        match self {
            Self::Link(link, _) => Inside::Link(LinkKey {
                message,
                source: link.source,
            }),
            Self::Fold(_) => Inside::Fold(message),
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
    /// What opens and folds a message, by the message's key.
    pub fold: fn(u64) -> I,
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
    /// What a tool is told it is called, and what it is.
    told: (String, Role),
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
    /// How wide the columns are of tables that are cut.
    widths: RefCell<Widths>,
    /// Whether a message was opened or folded since it was last shown.
    has_folded: bool,
    /// What stands over it.
    over: Pieces<I>,
}

/// What a document stands in: it scrolls with what stands over it and under it, which who shows it paints.
#[derive(Clone, Debug, Default)]
pub struct Sheet {
    /// How high what stands under it is.
    pub under: f32,
    /// How far it is set in at each side.
    pub inset: f32,
    /// What of that has the focus, or that the document itself has it.
    pub around: Around,
    /// The part that was [brought](Transcript::bring_part) last, by its top and bottom from the top of all.
    pub came: Option<(f32, f32)>,
    /// What of what stands under it waits for the person, which nothing moves away from them.
    pub waits: Vec<Waiting>,
}

/// What stands over a document, in the region that scrolls with it: what the page declares there before the document.
pub struct Over<'a, I> {
    /// The region.
    pub region: &'a I,
    /// How high it is.
    pub height: f32,
    /// Says each piece of it, by its edges from the top of all. What a person has just pressed there stays where it is as
    /// something there changes. Else their line in the text does, and where none of that shows, what they see over it.
    pub pieces: &'a Each<'a, I>,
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
            told: ("Conversation".to_owned(), Role::Log),
            names,
            conversation: Conversation::default(),
            list: List::new(name, true),
            starts: Vec::new(),
            held: Vec::new(),
            has_folded: false,
            over: Pieces::default(),
            widths: RefCell::default(),
            version: 0,
            selection: None,
            pointer: Pointer::default(),
            is_touched: false,
            text: Theme::TEXT,
        }
    }

    /// An empty one for a document, which is read from its top: nothing is said in it. `told` is what a tool is told it is
    /// called.
    pub fn document(name: &'static str, names: Names<I>, told: String) -> Self {
        Self {
            told: (told, Role::Region),
            list: List::new(name, false),
            ..Self::new(name, names)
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

    /// Starts a message at the end, whose key is its number, and returns that.
    pub fn add(&mut self, speaker: Speaker) -> usize {
        let at = self.starts.len();
        self.insert(at, at as u64, speaker);
        at
    }

    /// Makes the messages from this number on the ones of these keys. One that was there goes on: a person's place, what
    /// they have selected in it, and whether they opened it are its own. One that wasn't says nothing yet.
    ///
    /// # Panics
    ///
    /// If there are fewer messages than that.
    pub fn arrange(&mut self, from: usize, keys: &[u64]) {
        for (index, key) in keys.iter().enumerate() {
            let at = from + index;
            let rest = &self.conversation.messages()[at..];
            match rest.iter().position(|it| it.key == *key) {
                Some(gone) => self.remove(at..at + gone),
                None => self.insert(at, *key, Speaker::Answer),
            }
        }
        self.truncate(from + keys.len());
    }

    fn insert(&mut self, at: usize, key: u64, speaker: Speaker) {
        let row = self.starts.get(at).copied();
        let row = row.unwrap_or(self.list.rows().len());
        self.conversation.insert(at, key, speaker);
        self.starts.insert(at, row);
        self.renumber(at, 0, 1);
        self.changed(at, Change { from: 0, kept: 0 });
        if let Some(row) = row.checked_sub(1) {
            // It isn't the last any more.
            self.space(row);
        }
    }

    /// Follows the messages from `at` on, of which this many went and as many others came, by their new numbers.
    fn renumber(&mut self, at: usize, gone: usize, came: usize) {
        self.selection = self.selection.and_then(|it| it.moved(at, gone, came));
        self.is_touched &= self.selection.is_some();
        let next = self.held.partition_point(|it| it.at().message < at + gone);
        let moved = |message: &mut usize| *message = *message - gone + came;
        for held in &mut self.held[next..] {
            match held {
                Held::Link(link, _) => {
                    let rest = link.rest.iter_mut().map(|(at, _)| at);
                    for at in rest.chain([&mut link.at]) {
                        moved(&mut at.message);
                    }
                }
                Held::Fold(message) => moved(message),
            }
        }
        if let Some(row) = self.starts.get(at + came) {
            let name = |(message, block): &(usize, usize)| (*message - gone + came, *block);
            self.list.rename(*row, name);
        }
        self.version += 1;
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
        self.remove(count..self.starts.len());
    }

    fn remove(&mut self, messages: Range<usize>) {
        if messages.is_empty() {
            return;
        }
        let Range { start: at, end } = messages;
        let rows = self.starts[at]..self.rows_of(end - 1).end;
        let from = self.held.partition_point(|it| it.at().message < at);
        let to = self.held.partition_point(|it| it.at().message < end);
        self.held.drain(from..to);
        self.conversation.remove(at..end);
        self.list.replace(rows.clone(), Vec::new(), 0);
        self.starts.drain(at..end);
        for start in &mut self.starts[at..] {
            *start -= rows.len();
        }
        self.renumber(at, end - at, 0);
        // What stood on either side stands beside another now, or is the last.
        for row in [rows.start.checked_sub(1), Some(rows.start)] {
            if let Some(row) = row.filter(|row| *row < self.list.rows().len()) {
                self.space(row);
            }
        }
    }

    /// Makes a message say what was read elsewhere. What a person reads stays where it is, as long as it says that still.
    pub fn show_document(&mut self, message: usize, document: Arc<Document>) {
        let change = self.conversation.show(message, document);
        self.shows(message, change);
    }

    /// Opens a message that its title folds, or folds it. What a person reads stays where it is.
    fn fold(&mut self, key: u64) {
        let Some(message) = self.conversation.number_of(key) else {
            return;
        };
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
        let links = links.filter_map(|link| {
            let lead = lead(&link.words, &link.target, link.about.as_deref())?;
            Some(Held::Link(link, Box::new(lead)))
        });
        let more: Vec<_> = fold.into_iter().chain(links).collect();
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
        let mut next = from;
        while next < blocks.len() {
            let above = blocks[..=next].iter().rev().take_while(|it| joins(it));
            let first = next - above.count();
            let after = blocks[next + 1..].iter().take_while(|it| joins(it));
            next += after.count() + 1;
            self.list.join(old.start + first..old.start + next);
        }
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

    /// Declares that the region that is open scrolls with it, for what stands in a [sheet](Sheet) over it or under it.
    pub fn declare_around<C: Clone>(&self, page: &mut Page<'_, I, C>) {
        self.list.declare(page);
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
        let keys = vec![(press('a'), wrap(Command::SelectAll))];
        let whole = Control {
            stop: Stop::Tab,
            ..Control::inert(self.told.0.clone(), self.told.1)
        };
        page.open(self.names.whole.clone(), whole, keys);
        // The toolkit's own keys move it.
        self.list.declare(page);
        page.add_many(
            self.list.name(),
            Inner {
                transcript: self,
                wrap,
            },
        );
        if self.is_touched && self.selected().is_some() {
            declare_grips(page, self.names.touch, wrap(Command::Copy));
        }
        page.close();
        let selected = self.selection.and_then(|it| it.range(&self.conversation));
        if selected.is_some() {
            // What Escape closes or stops comes first, as in a browser, where a selection stays then.
            let clear = wrap(Command::ClearSelection);
            page.hear_last(self.names.whole.clone(), Key::Escape.into(), clear);
        }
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
        match held.key(&self.conversation) {
            Inside::Link(key) => (self.names.link)(key),
            Inside::Fold(message) => (self.names.fold)(message),
        }
    }

    fn held(&self, id: &I) -> Option<usize> {
        let key = (self.names.read)(id)?;
        let (Inside::Link(LinkKey { message, .. }) | Inside::Fold(message)) = key;
        let message = self.conversation.number_of(message)?;
        let from = |message| self.held.partition_point(|it| it.at().message < message);
        let own = from(message)..from(message + 1);
        let place = self.held[own.clone()]
            .iter()
            .position(|it| it.key(&self.conversation) == key)?;
        Some(own.start + place)
    }

    /// Where its messages started and ended on the screen as it was last shown.
    pub fn span(&self) -> (f32, f32) {
        self.list.span()
    }

    /// By how much the person scrolled it in the frame that was shown last, down where that is more than 0: `None` where they
    /// didn't.
    pub fn scrolled(&self) -> Option<f64> {
        self.list.scrolled()
    }

    /// Has the part that the [sheet](Sheet::came) says come into view, once the person doesn't scroll: see [`List::bring_part`].
    pub fn bring_part(&mut self) {
        self.list.bring_part();
    }

    /// Has what shows stay where it is in the window as it is shown next in a place that starts higher or lower: see
    /// [`List::outstay`].
    pub fn outstay(&mut self) {
        self.list.outstay();
    }

    /// Has the wheel turn it here too, over what stands beneath it and scrolls nothing itself.
    pub fn turn_over(&self, ui: &mut Ui<'_, I>, place: Rect) {
        self.list.turn_over(ui, place);
    }

    /// Whether any of what [waits](Sheet::waits) for the person showed as it was last shown.
    pub fn shows_waiting(&self) -> bool {
        self.list.shows_waiting()
    }

    /// Whether its end, with what scrolls under it, was in view as it was last shown.
    pub fn is_at_end(&self) -> bool {
        self.list.is_at_end()
    }

    /// Shows it. What the person asks for comes from its controls, and [`Self::run`] does it.
    pub fn show(&mut self, ui: &mut Ui<'_, I>, theme: &Theme, outer: Rect)
    where
        I: Debug,
    {
        self.show_in(ui, theme, outer, Sheet::default(), None);
    }

    /// The same, with what scrolls with it, `over` it where something does. Returns where it starts and ends, from which that is
    /// painted.
    ///
    /// # Panics
    ///
    /// In a debug build, where the page has something over it that is no [piece](Over::pieces), nor in one.
    pub fn show_in(
        &mut self,
        ui: &mut Ui<'_, I>,
        theme: &Theme,
        outer: Rect,
        sheet: Sheet,
        over: Option<&Over<'_, I>>,
    ) -> (f32, f32)
    where
        I: Debug,
    {
        let (rect, _) = divide(outer);
        let margin = theme.space.s;
        let width = (rect.width() - 2.0 * (margin + sheet.inset)).max(1.0);
        let view = View {
            rect,
            left: (rect.left + sheet.inset + margin).round(),
            width: width.floor(),
        };
        self.text = theme.text;
        let mut showing = Showing {
            transcript: self,
            theme,
            view,
            sheet,
            over,
        };
        show_rows(&mut showing, ui, outer, &look(theme, view.width));
        let own = showing.own();
        if let Some(over) = over {
            let page = ui.inside(over.region).map(|(id, _)| id);
            let page = page.take_while(|id| **id != self.names.whole);
            self.over.hold_to(self.list.name(), ui, page);
        }
        if self.is_touched && self.selected().is_some() {
            let ends = self.ends(view);
            show_grips(ui, theme, self.names.touch, rect, ends);
        }
        if ui.is_marked(&self.names.whole) {
            ring(ui, theme, own.inset(4.0, 4.0));
        }
        self.list.span()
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

    /// What comes into view of its rows: what an accessibility tool asks for, a link or a title before a row.
    fn wanted(&self, ui: &Ui<'_, I>) -> Option<Target<Shaped>> {
        let wanted = ui.wanted(self.list.name())?;
        let is_it = |it: &Held| node_id(&self.name_of(it)) == wanted;
        if let Some(held) = self.held.iter().position(is_it) {
            return Some(self.target_of(held));
        }
        let mut rows = self.list.rows().iter();
        let is_it = |key| row_id(self.list.name(), &self.conversation, key) == wanted;
        rows.position(|row| is_it(&row.key)).map(Target::Row)
    }

    /// Where a link is, or a title that folds, by its place among them.
    fn target_of(&self, held: usize) -> Target<Shaped> {
        let held = &self.held[held];
        let at = held.at();
        let row = self.starts[at.message] + at.block;
        let Held::Link(link, _) = held else {
            return Target::Row(row);
        };
        let (text, range) = (at.text, at.offset..link.end);
        let find = move |shaped: &Shaped| {
            let rects = shaped.rects(text, &range).into_iter();
            rects.reduce(Rect::join).map(|it| (it.top, it.bottom))
        };
        Target::In(row, Box::new(find))
    }

    fn describe(&mut self, tool: Listener<'_, '_, I>, theme: &Theme, view: View) {
        let messages = self.conversation.messages();
        let groups = Groups {
            starts: &self.starts,
            node: &|message| {
                if messages[message].speaker == Speaker::Nobody {
                    return Node::new(Role::Section);
                }
                let mut node = Node::new(Role::Article);
                let label = match messages[message].speaker {
                    Speaker::Person => "You",
                    Speaker::Answer => "Answer",
                    Speaker::Refusal => "Refusal",
                    Speaker::Step => "Step",
                    Speaker::Nobody => "",
                };
                let title = messages[message].title();
                node.label = Some(title.map_or_else(|| label.to_owned(), Title::words).into());
                node
            },
            part: Role::Section,
            run: &|row| {
                let after = self.starts.partition_point(|start| *start <= row);
                let message = after.saturating_sub(1);
                let block = row - self.starts[message];
                match messages[message].blocks()[block].kind {
                    native_markdown::Kind::Table { .. } => Role::RowGroup,
                    _ => Role::Section,
                }
            },
            moving: 64,
        };
        let (name, names) = (self.list.name(), &self.names);
        let id = |key: &(usize, usize)| row_id(name, &self.conversation, key);
        self.list
            .describe(tool, view.left, &groups, id, |key, shaped, nodes| {
                let (message, block) = *key;
                let own = messages[message].key;
                let link = |source| {
                    node_id(&(names.link)(LinkKey {
                        message: own,
                        source,
                    }))
                };
                let is_open = messages[message].is_open().filter(|_| block == 0);
                // The same whether it is in view or not, so the box of what a person wrote is told as the widest it gets.
                let content = &messages[message].blocks()[block];
                let place = At {
                    message,
                    block,
                    text: 0,
                    offset: 0,
                };
                let speaker = messages[message].speaker;
                let beside = beside(theme, speaker, view.width);
                let describing = Describing {
                    id: id(key),
                    shift: shaped.map_or(0.0, |it| it.inset - beside.0),
                    fold: is_open.map(|_| node_id(&(names.fold)(own))),
                    is_open: is_open == Some(true),
                    link: &link,
                    block: content,
                    rows: self.conversation.rows(place).unwrap_or(0),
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
        let rects_in = |at: At, end: Option<usize>| {
            let row = self.starts[at.message] + at.block;
            if !self.list.shown().contains(&row) {
                return Vec::new();
            }
            let origin = self.origin(view, row);
            let shaped = &self.list.rows()[row].laid;
            let rects = match end {
                Some(end) => shaped.rects(at.text, &(at.offset..end)),
                None => vec![Rect::new(0.0, 0.0, shaped.reach, shaped.height)],
            };
            let rects = rects.into_iter();
            rects.map(|rect| rect.moved(origin.x, origin.y)).collect()
        };
        match held {
            Held::Link(link, _) => {
                let parts = [(link.at, link.end)].into_iter();
                let parts = parts.chain(link.rest.iter().copied());
                parts
                    .flat_map(|(at, end)| rects_in(at, Some(end)))
                    .collect()
            }
            Held::Fold(_) => rects_in(held.at(), None),
        }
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
                // Nothing is between the letters on either side of a cut within a line.
                let is_cut = block.goes_on(text) == Some("");
                Some((part, at < range.1.start() && !is_cut))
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
            if let (Held::Link(_, lead), Some(around)) =
                (held, rects.iter().copied().reduce(Rect::join))
                && !is_dragging
                && (ui.pointer_on(&id).is_some() || ui.is_marked(&id))
            {
                tell_where(ui, theme, view, &id, around, &lead.shown());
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
                (boxed(theme).1, rows[next].laid.boxed)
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
        self.paint_code(backend, theme, view);
    }

    /// The box behind code that is cut: one for all of its pieces, of which no more is painted than shows, and a row's
    /// height beyond.
    fn paint_code(&self, backend: &mut dyn Backend, theme: &Theme, view: View) {
        let rows = self.list.rows();
        let shown = self.list.shown();
        let beyond = 2.0 * theme.radius.m + theme.space.m;
        let mut next = shown.start;
        while next < shown.end {
            let (message, number) = rows[next].key;
            let block = &self.conversation.messages()[message].blocks()[number];
            let is_code = matches!(block.kind, native_markdown::Kind::Code { .. });
            if !is_code || block.piece == Piece::default() {
                next += 1;
                continue;
            }
            let own = At {
                message,
                block: number,
                text: 0,
                offset: 0,
            };
            let pieces = self.conversation.pieces(own).unwrap_or(number..number + 1);
            let from = self.starts[message] + pieces.start;
            let to = self.starts[message] + pieces.end - 1;
            let (left, right) = rows[next].laid.sides();
            let left_at = self.origin(view, next).x;
            let bottom = self.list.top(to) + rows[to].height;
            let whole = Rect::new(
                left_at + left,
                self.list.top(from).max(view.rect.top - beyond),
                left_at + right,
                bottom.min(view.rect.bottom + beyond),
            );
            let is_on_raised = block.quotes > 0;
            let color = if is_on_raised {
                theme.bg.base
            } else {
                theme.bg.raised
            };
            backend.fill(whole, theme.radius.m, color);
            next = to + 1;
        }
    }
}

/// What a tool knows a block by: the same as long as its message is there.
fn row_id(
    name: &'static str,
    conversation: &Conversation,
    (message, block): &(usize, usize),
) -> NodeId {
    node_id(&(name, conversation.messages()[*message].key, *block))
}

/// A transcript in one place, as its list asks for it.
struct Showing<'a, I> {
    transcript: &'a mut Transcript<I>,
    theme: &'a Theme,
    view: View,
    sheet: Sheet,
    over: Option<&'a Over<'a, I>>,
}

impl<I: Clone + PartialEq + Hash> Showing<'_, I> {
    /// As much of the view as is the transcript's own, and not of what scrolls with it.
    fn own(&self) -> Rect {
        let (rect, sheet) = (self.view.rect, &self.sheet);
        if self.over.is_none() && sheet.under <= 0.0 {
            return rect;
        }
        let (top, bottom) = self.transcript.list.span();
        let top = top.clamp(rect.top, rect.bottom);
        Rect {
            top,
            bottom: bottom.clamp(top, rect.bottom),
            ..rect.inset(sheet.inset, 0.0)
        }
    }
}

impl<I: Clone + PartialEq + Hash> Rows<I> for Showing<'_, I> {
    type Key = (usize, usize);
    type Laid = Shaped;

    fn parts(&mut self) -> Laying<'_, (usize, usize), Shaped, impl LayRow<(usize, usize), Shaped>> {
        let own = &mut *self.transcript;
        let lay = lay(&own.conversation, &own.widths, self.theme, self.view.width);
        (&mut own.list, lay)
    }

    fn follow(&mut self, ui: &mut Ui<'_, I>) {
        self.transcript.follow_pointer(ui, self.view);
        self.transcript.drag(ui, self.view);
    }

    fn wanted(&mut self, ui: &mut Ui<'_, I>) -> Option<Wanted<Target<Shaped>>> {
        self.transcript.wanted(ui).map(Wanted::Asked)
    }

    fn find(&mut self, id: &I) -> Option<Target<Shaped>> {
        let own = self.transcript.held(id)?;
        Some(self.transcript.target_of(own))
    }

    fn went(&mut self, ui: &Ui<'_, I>, seen: &Seen) -> Option<Went> {
        let shows = seen.rows < seen.view.end;
        let over = self.over?;
        self.transcript.over.follow(ui, (seen, shows), over.pieces)
    }

    fn lead(&self) -> (f32, f32) {
        (self.over.map_or(0.0, |it| it.height), self.sheet.under)
    }

    fn waits(&self) -> Vec<Waiting> {
        self.sheet.waits.clone()
    }

    fn around(&self) -> Around {
        self.sheet.around
    }

    fn came(&self) -> Option<Target<Shaped>> {
        let (top, bottom) = self.sheet.came?;
        Some(Target::Part(top.into(), bottom.into()))
    }

    fn paint(&mut self, ui: &mut Ui<'_, I>, _: Rect) {
        let place = self.own();
        let own = &mut *self.transcript;
        if std::mem::take(&mut own.has_folded) && own.list.is_at_end() {
            // Its end shows again, or still, and what arrives there is followed as before.
            own.list.follow();
        }
        ui.place_drag(&own.names.whole, place);
        own.paint(ui, self.theme, self.view);
    }

    fn describe(&mut self, tool: Listener<'_, '_, I>) {
        self.transcript.describe(tool, self.theme, self.view);
    }
}

/// Lays a block out, as a list asks for it.
fn lay<'a>(
    conversation: &'a Conversation,
    widths: &'a RefCell<Widths>,
    theme: &'a Theme,
    width: f32,
) -> impl LayRow<(usize, usize), Shaped> + 'a {
    move |backend: &mut dyn Backend, (message, block): &(usize, usize), shaped: &mut Shaped| {
        let said = &conversation.messages()[*message];
        let block = &said.blocks()[*block];
        let earlier = std::mem::take(shaped);
        let shape = |backend: &mut dyn Backend, block: &Block, earlier: Shaped| {
            let room = room(theme, said.speaker, width);
            let who = (said.speaker, said.is_open() == Some(true));
            let widths = &mut widths.borrow_mut();
            Shaped::new(backend, theme, who, block, room, (earlier, widths))
        };
        *shaped = shape(backend, block, earlier);
        if said.speaker == Speaker::Person {
            // At the right, in a box as wide as the widest of its blocks, its title at the right of that.
            let own = shaped.reach;
            let wide = if said.blocks().len() > TOGETHER {
                room(theme, said.speaker, width)
            } else {
                let all = said.blocks().iter();
                all.map(|it| shape(backend, it, Shaped::default()).reach)
                    .fold(own, f32::max)
            };
            let side = boxed(theme).0;
            shaped.boxed = width - wide - 2.0 * side;
            shaped.inset = width - side - if is_title(block) { own } else { wide };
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
            Held::Link(link, lead) => {
                let open = (self.wrap)(Command::Open(Lead::clone(lead)));
                Control::new(link.words.as_str(), Kind::Link(open))
            }
            Held::Fold(message) => {
                let messages = self.transcript.conversation.messages();
                let message = &messages[*message];
                let title = message.title().map(Title::words);
                let fold = (self.wrap)(Command::Fold(message.key));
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
