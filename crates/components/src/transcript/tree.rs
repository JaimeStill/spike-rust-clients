//! The conversation as accessibility tools read it.
//!
//! egui tells AccessKit of every widget anew in each pass, which thousands of blocks are too many for.
//! So these nodes go around egui: a pass adds only those that changed to what egui sends.

use super::rows::{Rows, Told};
use super::shaped::Shaped;
use crate::window;
use eframe::egui::accesskit::{Action, Affine, Node, NodeId, Rect as Bounds, Role};
use eframe::egui::{Context, FullOutput, Id, Plugin, Rect, Ui, Vec2};
use native_markdown::{Block, Conversation, Kind, Speaker, Text};
use std::collections::{BTreeMap, HashMap};
use std::ops::Range;
use std::time::{Duration, Instant};

/// How many blocks out of view a pass tells the new places of.
const MOVING: usize = 64;
/// How often the places of messages are told while they change.
const SETTLING: Duration = Duration::from_millis(500);

/// What a transcript has told of itself.
pub struct Tree {
    id: Id,
    /// The pass it was last told in, and how often a tool had asked for everything by then.
    last: Option<(u64, u64)>,
    messages: Vec<Option<(usize, f64, f64)>>,
    messages_told: Option<Instant>,
    /// Where each block's node leads, for a tool that asks for a block to be shown.
    content: Option<(Vec2, usize)>,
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
            messages_told: None,
            content: None,
        }
    }

    /// Notes that a message's blocks changed.
    pub fn changed(&mut self, message: usize) {
        if let Some(told) = self.messages.get_mut(message) {
            *told = None;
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
        let content = self.id.with("content").accesskit_id();
        let listening = ctx.accesskit_node_builder(self.id, |node| {
            node.set_role(Role::Log);
            node.set_label("Conversation");
            node.push_child(content);
        });
        if listening.is_none() {
            self.last = None;
            return;
        }
        let (pass, asked) = (ctx.cumulative_pass_nr(), window::times_tree_requested(ctx));
        // A tool that has just come knows nothing, and neither does one for which the transcript was
        // gone.
        let knows = |(last, before): (u64, u64)| last + 1 >= pass && before == asked;
        if !self.last.is_some_and(knows) {
            for row in rows.all_mut() {
                row.told = None;
            }
            self.messages.clear();
            self.content = None;
        }
        self.last = Some((pass, asked));

        let mut nodes = Vec::new();
        let messages = place.conversation.messages();
        self.messages.resize(messages.len(), None);
        if self.content != Some((place.origin, messages.len())) {
            self.content = Some((place.origin, messages.len()));
            let mut node = Node::new(Role::GenericContainer);
            let at = (f64::from(place.origin.x), f64::from(place.origin.y));
            node.set_transform(Affine::translate(at));
            let ids = (0..messages.len()).map(|message| self.message(message));
            node.set_children(ids.collect::<Vec<_>>());
            nodes.push((content, node));
        }
        let moved = self.tell_blocks(rows, place, &mut nodes);
        let soon = self.tell_messages(rows, place, &mut nodes);
        if moved {
            ctx.request_repaint();
        } else if soon {
            ctx.request_repaint_after(SETTLING);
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
        let mut others = MOVING;
        for index in 0..rows.all().len() {
            let row = &rows.all()[index];
            let seen = shown.contains(&index);
            let told = row.told;
            let same = told.is_some_and(|told| {
                told.top.to_bits() == row.top.to_bits()
                    && told.height.to_bits() == row.height.to_bits()
                    && (told.parts || !seen)
            });
            if same {
                continue;
            }
            if told.is_some() && !seen {
                if others == 0 {
                    return true;
                }
                others -= 1;
            }
            let said = &place.conversation.messages()[row.message];
            let shaped = rows.shaped(index);
            let describing = Describing {
                id: self.block(row.message, row.block),
                transcript: self.id,
                message: row.message,
                block: &said.blocks()[row.block],
                shaped,
                nodes,
            };
            let mut node = describing.block();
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
                parts: shaped.is_some(),
            };
            nodes.push((id, node));
            rows.all_mut()[index].told = Some(now);
        }
        false
    }

    /// Returns whether some have moved and weren't told of.
    fn tell_messages(
        &mut self,
        rows: &Rows,
        place: &Place<'_>,
        nodes: &mut Vec<(NodeId, Node)>,
    ) -> bool {
        let lately = self
            .messages_told
            .is_some_and(|told| told.elapsed() < SETTLING);
        let mut left = false;
        let mut moved = false;
        for (index, said) in place.conversation.messages().iter().enumerate() {
            let range = rows.of(index);
            let own = &rows.all()[range];
            let (top, bottom) = match (own.first(), own.last()) {
                (Some(first), Some(last)) => (first.top, last.top + f64::from(last.height)),
                _ => (0.0, 0.0),
            };
            let now = Some((own.len(), top, bottom));
            let told = self.messages[index];
            if told == now {
                continue;
            }
            if told.is_some_and(|told| told.0 == own.len()) {
                if lately {
                    left = true;
                    continue;
                }
                moved = true;
            }
            self.messages[index] = now;
            let mut node = Node::new(Role::Article);
            node.set_label(match said.speaker {
                Speaker::Person => "You",
                Speaker::Answer => "Answer",
                Speaker::Refusal => "Refusal",
            });
            node.set_bounds(Bounds::new(0.0, top, f64::from(place.width), bottom));
            let blocks = (0..own.len()).map(|block| self.block(index, block).accesskit_id());
            node.set_children(blocks.collect::<Vec<_>>());
            nodes.push((self.message(index), node));
        }
        if moved {
            self.messages_told = Some(Instant::now());
        }
        left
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
