//! The conversation as accessibility tools read it.
//!
//! egui tells AccessKit of every widget anew in each pass, which thousands of blocks are too many for.
//! So these nodes go around egui: a pass adds only those that changed to what egui sends.

use super::rows::{Row, Rows, Told};
use super::shaped::Shaped;
use crate::window;
use eframe::egui::accesskit::{Action, Affine, Node, NodeId, Rect as Bounds, Role};
use eframe::egui::{Context, FullOutput, Id, Plugin, Rect, Ui, Vec2};
use native_markdown::{Block, Conversation, Kind, Speaker, Text};
use std::collections::{BTreeMap, HashMap};
use std::ops::Range;

/// How many blocks a pass tells the new places of, beside those in view, which come first.
const MOVING: usize = 4;
/// How many blocks stand in one node. AccessKit compares every child of a node that changed with every
/// other, which takes milliseconds for the thousands of blocks a message can have.
const TOGETHER: usize = 32;
/// How many messages, and parts of them, a pass tells the new places of.
const SPANS: usize = 1;

/// What a transcript has told of itself.
pub struct Tree {
    id: Id,
    /// The frame it was last told in, and how often a tool had asked for everything by then.
    last: Option<(u64, u64)>,
    /// What was told of each message: how many parts it has, and where it and each part are.
    messages: Vec<Vec<Span>>,
    /// Where each block's node leads, for a tool that asks for a block to be shown.
    content: Option<(Vec2, usize)>,
    /// Whether this frame leaves new places for the next, since laying out took its time. Only a change of
    /// look does so twice in a row, which ends by itself.
    waiting: bool,
    /// What [`Rows::look`] was then.
    look: u64,
}

/// How many nodes stand in one, and where it starts and ends.
#[derive(Clone, Copy, PartialEq)]
struct Span {
    count: usize,
    top: f64,
    bottom: f64,
}

/// The id of a link's node, which is also that of its widget.
pub fn link_id(transcript: Id, message: usize, source: usize) -> Id {
    transcript.with(("link", message, source))
}

/// Where everything is.
pub struct Place<'a> {
    pub conversation: &'a Conversation,
    pub width: f32,
    /// The top left corner of all the messages, on the screen.
    pub origin: Vec2,
    /// The link that is a widget of egui's in this pass, since it had the keyboard when it began.
    pub widget: Option<Id>,
    /// The link that has the keyboard.
    pub focused: Option<Id>,
}

impl Tree {
    pub fn new(id: Id) -> Self {
        Self {
            id,
            last: None,
            messages: Vec::new(),
            content: None,
            waiting: false,
            look: 0,
        }
    }

    fn block(&self, message: usize, block: usize) -> Id {
        self.id.with(("block", message, block))
    }

    /// The block whose node this is.
    pub fn find(&self, rows: &Rows, node: NodeId) -> Option<usize> {
        rows.all()
            .iter()
            .position(|row| self.block(row.message, row.block).accesskit_id() == node)
    }

    /// Tells what changed, where an accessibility tool is listening.
    pub fn tell(&mut self, ctx: &Context, rows: &mut Rows, place: &Place<'_>) {
        let frame = ctx.cumulative_frame_nr();
        let content = self.id.with("content").accesskit_id();
        let listening = ctx.accesskit_node_builder(self.id, |node| {
            node.set_role(Role::Log);
            node.set_label("Conversation");
            node.push_child(content);
        });
        if listening.is_none() {
            // What an earlier pass of this frame added isn't sent.
            self.last = self.last.filter(|(last, _)| *last != frame);
            return;
        }
        let asked = window::times_tree_requested(ctx);
        // A tool that has just come knows nothing, and neither does one for which the transcript was
        // gone for a frame. A pass that egui throws away doesn't count: no tool hears of it.
        let knows = |(last, before): (u64, u64)| last + 1 >= frame && before == asked;
        if !self.last.is_some_and(knows) {
            for row in rows.all_mut() {
                row.told = None;
            }
            self.messages.clear();
            self.content = None;
        }
        self.last = Some((frame, asked));

        let mut nodes = Vec::new();
        let messages = place.conversation.messages();
        self.messages.resize(messages.len(), Vec::new());
        if self.content != Some((place.origin, messages.len())) {
            self.content = Some((place.origin, messages.len()));
            let mut node = Node::new(Role::Section);
            let at = (f64::from(place.origin.x), f64::from(place.origin.y));
            node.set_transform(Affine::translate(at));
            let ids = (0..messages.len()).map(|message| self.message(message));
            node.set_children(ids.collect::<Vec<_>>());
            nodes.push((content, node));
        }
        let changed = std::mem::replace(&mut self.look, rows.look()) != rows.look();
        self.waiting = changed || rows.busy() && !self.waiting;
        let left = self.tell_blocks(rows, place, &mut nodes);
        if self.tell_messages(rows, place, &mut nodes) || left {
            ctx.request_repaint();
        }
        let focused = place.focused.map(|id| id.accesskit_id());
        let widget = place.widget.map(|id| id.accesskit_id());
        ctx.plugin_or_default::<Telling>()
            .lock()
            .add(self.id, nodes, widget, focused);
    }

    fn message(&self, message: usize) -> NodeId {
        self.id.with(("message", message)).accesskit_id()
    }

    /// Returns whether some have moved and weren't told of.
    fn tell_blocks(
        &self,
        rows: &mut Rows,
        place: &Place<'_>,
        nodes: &mut Vec<(NodeId, Node)>,
    ) -> bool {
        let shown = rows.shown.clone();
        let mut others = if self.waiting { 0 } else { MOVING };
        let mut left = false;
        let rest = (0..rows.all().len()).filter(|index| !shown.contains(index));
        for index in shown.clone().chain(rest) {
            let row = &rows.all()[index];
            let seen = shown.contains(&index);
            let told = row.told;
            // Whether what is in it stands where it did, which is told from the block's own corner.
            let within = told.is_some_and(|told| {
                told.height.to_bits() == row.height.to_bits()
                    && told.width.to_bits() == place.width.to_bits()
                    && (told.parts || !seen)
            });
            if within && told.is_some_and(|told| told.top.to_bits() == row.top.to_bits()) {
                continue;
            }
            if told.is_some() {
                if others == 0 && (!seen || self.waiting) {
                    left = true;
                    continue;
                }
                others = others.saturating_sub(1);
            }
            let said = &place.conversation.messages()[row.message];
            let shaped = rows.shaped(index);
            let before = nodes.len();
            let describing = Describing {
                id: self.block(row.message, row.block),
                transcript: self.id,
                message: row.message,
                block: &said.blocks()[row.block],
                shaped,
                nodes,
            };
            let mut node = describing.block();
            if within {
                nodes.truncate(before);
            }
            if said.speaker == Speaker::Refusal {
                node.set_role(Role::Alert);
            }
            let inset = rows.inset(said.speaker);
            node.set_transform(Affine::translate((f64::from(inset), row.top)));
            let size = (f64::from(place.width - 2.0 * inset), f64::from(row.height));
            node.set_bounds(Bounds::from_origin_size((0.0, 0.0), size));
            let id = self.block(row.message, row.block).accesskit_id();
            let now = Told {
                top: row.top,
                height: row.height,
                width: place.width,
                parts: shaped.is_some() || within && told.is_some_and(|told| told.parts),
            };
            nodes.push((id, node));
            rows.all_mut()[index].told = Some(now);
        }
        left
    }

    /// Returns whether some have moved and weren't told of.
    fn tell_messages(
        &mut self,
        rows: &Rows,
        place: &Place<'_>,
        nodes: &mut Vec<(NodeId, Node)>,
    ) -> bool {
        let mut left = false;
        let mut others = if self.waiting { 0 } else { SPANS };
        for (index, said) in place.conversation.messages().iter().enumerate() {
            let own = &rows.all()[rows.of(index)];
            let span = |count, rows: &[Row]| Span {
                count,
                top: rows.first().map_or(0.0, |row| row.top),
                bottom: rows
                    .last()
                    .map_or(0.0, |row| row.top + f64::from(row.height)),
            };
            let parts = own.chunks(TOGETHER);
            let whole = span(parts.len(), own);
            let parts = parts.map(|rows| span(rows.len(), rows));
            for (number, now) in std::iter::once(whole).chain(parts).enumerate() {
                let told = self.messages[index].get(number).copied();
                if told == Some(now) {
                    continue;
                }
                if told.is_some_and(|told| told.count == now.count) {
                    if others == 0 {
                        left = true;
                        continue;
                    }
                    others -= 1;
                }
                if told.is_some() {
                    self.messages[index][number] = now;
                } else {
                    self.messages[index].push(now);
                }
                let size = Bounds::new(0.0, now.top, f64::from(place.width), now.bottom);
                let node = match number.checked_sub(1) {
                    None => self.describe_message(index, said.speaker, now.count),
                    Some(part) => self.describe_part(index, part, now.count),
                };
                let (id, mut node) = node;
                node.set_bounds(size);
                nodes.push((id, node));
            }
            self.messages[index].truncate(whole.count + 1);
        }
        left
    }

    fn part(&self, message: usize, part: usize) -> NodeId {
        self.id.with(("part", message, part)).accesskit_id()
    }

    fn describe_message(&self, message: usize, speaker: Speaker, parts: usize) -> (NodeId, Node) {
        let mut node = Node::new(Role::Article);
        node.set_label(match speaker {
            Speaker::Person => "You",
            Speaker::Answer => "Answer",
            Speaker::Refusal => "Refusal",
        });
        let parts = (0..parts).map(|part| self.part(message, part));
        node.set_children(parts.collect::<Vec<_>>());
        (self.message(message), node)
    }

    fn describe_part(&self, message: usize, part: usize, blocks: usize) -> (NodeId, Node) {
        let mut node = Node::new(Role::Section);
        let first = part * TOGETHER;
        let blocks = first..first + blocks;
        let blocks = blocks.map(|block| self.block(message, block).accesskit_id());
        node.set_children(blocks.collect::<Vec<_>>());
        (self.part(message, part), node)
    }
}

struct Describing<'a> {
    id: Id,
    transcript: Id,
    message: usize,
    block: &'a Block,
    shaped: Option<&'a Shaped>,
    nodes: &'a mut Vec<(NodeId, Node)>,
}

impl Describing<'_> {
    fn block(mut self) -> Node {
        let block = self.block;
        let marked = usize::from(block.marker.is_some());
        match &block.kind {
            Kind::Heading(level, text) => {
                let mut node = Node::new(Role::Heading);
                node.set_level(usize::from(*level));
                node.set_label(text.as_str());
                node.set_children(self.links(marked, text));
                node
            }
            Kind::Table { rows, .. } => self.table(marked, rows),
            Kind::Rule => Node::new(Role::Splitter),
            Kind::Image { words, .. } => {
                let mut node = Node::new(Role::Image);
                node.set_label(words.as_str());
                node.set_children(self.links(marked, words));
                node
            }
            Kind::Code { lines, .. } => {
                let lines: Vec<&str> = lines.iter().map(Text::as_str).collect();
                let mut node = Node::new(Role::Code);
                node.set_children([self.label(0, &lines.join("\n"))]);
                node
            }
            Kind::Paragraph(text) => {
                let mut node = Node::new(if marked > 0 {
                    Role::ListItem
                } else if block.quotes > 0 {
                    Role::Blockquote
                } else {
                    Role::Paragraph
                });
                node.set_children(self.pieces(marked, text));
                node
            }
        }
    }

    fn label(&mut self, number: usize, text: &str) -> NodeId {
        let id = self.id.with(("part", number)).accesskit_id();
        let mut node = Node::new(Role::Label);
        node.set_value(text);
        self.nodes.push((id, node));
        id
    }

    /// The text around its links, and the links.
    fn pieces(&mut self, index: usize, text: &Text) -> Vec<NodeId> {
        let marker = self.block.marker.as_ref().filter(|_| index > 0);
        let mut before = marker.map_or_else(String::new, |marker| marker.as_str().to_owned() + " ");
        let mut children = Vec::new();
        let mut at = 0;
        for (range, target, source) in links(text) {
            before += &text.as_str()[at..range.start];
            at = range.end;
            if !before.is_empty() {
                children.push(self.label(children.len(), &std::mem::take(&mut before)));
            }
            children.push(self.link(index, text, range, target, source));
        }
        before += &text.as_str()[at..];
        if !before.is_empty() {
            children.push(self.label(children.len(), &before));
        }
        children
    }

    fn links(&mut self, index: usize, text: &Text) -> Vec<NodeId> {
        links(text)
            .into_iter()
            .map(|(range, target, source)| self.link(index, text, range, target, source))
            .collect()
    }

    fn link(
        &mut self,
        index: usize,
        text: &Text,
        range: Range<usize>,
        target: &str,
        source: usize,
    ) -> NodeId {
        let id = link_id(self.transcript, self.message, source).accesskit_id();
        let mut node = Node::new(Role::Link);
        node.set_label(&text.as_str()[range.clone()]);
        node.set_url(target);
        node.add_action(Action::Click);
        node.add_action(Action::Focus);
        if let Some(shaped) = self.shaped {
            let rects = shaped.rects(self.block, index, &range);
            if let Some(whole) = rects.into_iter().reduce(Rect::union) {
                node.set_bounds(bounds(whole));
            }
        }
        self.nodes.push((id, node));
        id
    }

    fn table(&mut self, marked: usize, rows: &[Vec<Text>]) -> Node {
        let columns = rows.first().map_or(0, Vec::len);
        let mut table = Node::new(Role::Table);
        table.set_row_count(rows.len());
        table.set_column_count(columns);
        for (index, cells) in rows.iter().enumerate() {
            let mut row = Node::new(Role::Row);
            row.set_row_index(index);
            for (column, text) in cells.iter().enumerate() {
                let number = marked + index * columns + column;
                let mut cell = Node::new(if index == 0 {
                    Role::ColumnHeader
                } else {
                    Role::Cell
                });
                cell.set_label(text.as_str());
                cell.set_row_index(index);
                cell.set_column_index(column);
                cell.set_children(self.links(number, text));
                if let Some(area) = self.shaped.and_then(|shaped| shaped.area(number)) {
                    cell.set_bounds(bounds(area));
                }
                let id = self.id.with(("cell", number)).accesskit_id();
                self.nodes.push((id, cell));
                row.push_child(id);
            }
            let id = self.id.with(("row", index)).accesskit_id();
            self.nodes.push((id, row));
            table.push_child(id);
        }
        table
    }
}

/// The links in a text: where each is, what it leads to, and where it stands in the source.
fn links(text: &Text) -> Vec<(Range<usize>, &str, usize)> {
    let mut links: Vec<(Range<usize>, &str, usize)> = Vec::new();
    for (range, look) in text.spans() {
        let Some(link) = &look.link else {
            continue;
        };
        match links.last_mut() {
            Some((whole, _, source)) if *source == link.source => whole.end = range.end,
            _ => links.push((range.clone(), &link.target, link.source)),
        }
    }
    links
}

fn bounds(rect: Rect) -> Bounds {
    Bounds::new(
        f64::from(rect.left()),
        f64::from(rect.top()),
        f64::from(rect.right()),
        f64::from(rect.bottom()),
    )
}

/// Adds the nodes of each transcript to what egui tells.
#[derive(Default)]
struct Telling {
    pending: HashMap<Id, Pending>,
}

/// What one transcript has to tell.
#[derive(Default)]
struct Pending {
    nodes: Vec<(NodeId, Node)>,
    /// The link that has a node of egui's too.
    widget: Option<NodeId>,
    /// The link that has the keyboard.
    focused: Option<NodeId>,
}

impl Telling {
    fn add(
        &mut self,
        transcript: Id,
        nodes: Vec<(NodeId, Node)>,
        widget: Option<NodeId>,
        focused: Option<NodeId>,
    ) {
        let pending = self.pending.entry(transcript).or_default();
        pending.nodes.extend(nodes);
        pending.widget = widget;
        pending.focused = focused;
    }
}

impl Plugin for Telling {
    fn debug_name(&self) -> &'static str {
        "transcripts"
    }

    fn on_begin_pass(&mut self, ui: &mut Ui) {
        // egui can throw a pass away and begin another, which must then tell what the first did.
        if ui.ctx().current_pass_index() == 0 {
            self.pending.clear();
        }
    }

    fn output_hook(&mut self, _ctx: &Context, output: &mut FullOutput) {
        let Some(update) = &mut output.platform_output.accesskit_update else {
            return;
        };
        for pending in self.pending.values() {
            if let Some(widget) = pending.widget {
                // It stands in its block already, and can't be in two places.
                update.nodes.retain_mut(|(id, node)| {
                    if node.children().contains(&widget) {
                        let mut children = node.children().to_vec();
                        children.retain(|child| *child != widget);
                        node.set_children(children);
                    }
                    *id != widget
                });
            }
            if let Some(focused) = pending.focused {
                update.focus = focused;
            } else if pending.widget == Some(update.focus)
                && let Some(tree) = &update.tree
            {
                update.focus = tree.root;
            }
            // Of a node told twice, the later stands.
            let told: BTreeMap<NodeId, Node> = pending.nodes.iter().cloned().collect();
            update.nodes.extend(told);
        }
    }
}
