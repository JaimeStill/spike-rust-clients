//! A block as an accessibility tool reads it.

use super::shaped::Shaped;
use native_markdown::{Block, Kind, Text};
use native_toolkit::controls::aria::{Action, Bounds, Node, NodeId, Role};
use native_toolkit::{Rect, node_id};
use std::ops::Range;

/// A block to describe.
pub struct Describing<'a> {
    /// The block's node.
    pub id: NodeId,
    /// The node of the link that stands at a place in the source.
    pub link: &'a dyn Fn(usize) -> NodeId,
    /// How far right of the block's node its texts stand.
    pub shift: f32,
    pub block: &'a Block,
    /// The node of the button that opens and folds the message, where this is a title that does, and whether it is open.
    pub fold: Option<NodeId>,
    pub is_open: bool,
    /// What it is laid out as, where it's in view.
    pub shaped: Option<&'a Shaped>,
    /// Gets the nodes inside it.
    pub nodes: &'a mut Vec<(NodeId, Node)>,
}

impl Describing<'_> {
    pub fn block(mut self) -> Node {
        let block = self.block;
        let marked = usize::from(block.marker.is_some());
        match &block.kind {
            Kind::Heading(level, text) => {
                let mut node = Node::new(Role::Heading);
                node.level = Some(usize::from(*level));
                node.label = Some(text.as_str().to_owned());
                node.children = self.links(marked, text);
                node
            }
            Kind::Table { rows, .. } => self.table(marked, rows),
            Kind::Rule => Node::new(Role::Separator),
            Kind::Title(title) => {
                if let Some(id) = self.fold {
                    let mut own = Node::new(Role::Button);
                    own.label = Some(title.words());
                    own.expanded = Some(self.is_open);
                    own.actions = vec![Action::Click, Action::Focus];
                    if let Some(shaped) = self.shaped {
                        let whole = Rect::new(0.0, 0.0, shaped.reach, shaped.height);
                        own.bounds = Some(Bounds::from(whole.moved(self.shift, 0.0)));
                    }
                    self.nodes.push((id, own));
                    let mut node = Node::new(Role::Generic);
                    node.children = vec![id];
                    return node;
                }
                let mut node = Node::new(Role::Paragraph);
                node.children = vec![self.text(0, &title.words())];
                node
            }
            Kind::Image { words, .. } => {
                let mut node = Node::new(Role::Image);
                node.label = Some(words.as_str().to_owned());
                node.children = self.links(marked, words);
                node
            }
            Kind::Code { lines, .. } => {
                let lines: Vec<&str> = lines.iter().map(Text::as_str).collect();
                let mut node = Node::new(Role::Code);
                node.children = vec![self.text(0, &lines.join("\n"))];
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
                node.children = self.pieces(marked, text);
                node
            }
        }
    }

    fn text(&mut self, number: usize, text: &str) -> NodeId {
        let id = node_id(&(self.id.0, "part", number));
        let mut node = Node::new(Role::Text);
        node.value = Some(text.to_owned());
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
                children.push(self.text(children.len(), &std::mem::take(&mut before)));
            }
            children.push(self.link(index, text, range, target, source));
        }
        before += &text.as_str()[at..];
        if !before.is_empty() {
            children.push(self.text(children.len(), &before));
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
        let id = (self.link)(source);
        let mut node = Node::new(Role::Link);
        node.label = Some(text.as_str()[range.clone()].to_owned());
        node.url = Some(target.to_owned());
        node.actions = vec![Action::Click, Action::Focus];
        if let Some(shaped) = self.shaped {
            let rects = shaped.rects(index, &range);
            if let Some(whole) = rects.into_iter().reduce(Rect::join) {
                node.bounds = Some(Bounds::from(whole.moved(self.shift, 0.0)));
            }
        }
        self.nodes.push((id, node));
        id
    }

    fn table(&mut self, marked: usize, rows: &[Vec<Text>]) -> Node {
        let columns = rows.first().map_or(0, Vec::len);
        let mut table = Node::new(Role::Table);
        table.row_count = Some(rows.len());
        table.column_count = Some(columns);
        for (index, cells) in rows.iter().enumerate() {
            let mut row = Node::new(Role::Row);
            row.row = Some(index + 1);
            for (column, text) in cells.iter().enumerate() {
                let number = marked + index * columns + column;
                let mut cell = Node::new(if index == 0 {
                    Role::ColumnHeader
                } else {
                    Role::Cell
                });
                cell.label = Some(text.as_str().to_owned());
                cell.row = Some(index + 1);
                cell.column = Some(column + 1);
                cell.children = self.links(number, text);
                if let Some(area) = self.shaped.and_then(|shaped| shaped.area(number)) {
                    cell.bounds = Some(Bounds::from(area.moved(self.shift, 0.0)));
                }
                let id = node_id(&(self.id.0, "cell", number));
                self.nodes.push((id, cell));
                row.children.push(id);
            }
            let id = node_id(&(self.id.0, "row", index));
            self.nodes.push((id, row));
            table.children.push(id);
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
