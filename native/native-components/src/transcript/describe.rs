//! A block as an accessibility tool reads it.

use super::lead::{Led, leads};
use super::rows::joins;
use super::shaped::Shaped;
use native_interface::aria::{Action, Bounds, Node, NodeId, Role};
use native_interface::node_id;
use native_markdown::{Block, Kind, Text};
use native_surface::Rect;

/// A block to describe.
pub struct Describing<'a> {
    /// The block's node.
    pub id: NodeId,
    /// The node of the link that stands at a place in the source.
    pub link: &'a dyn Fn(usize) -> NodeId,
    /// How far right of the block's node its texts stand.
    pub shift: f32,
    pub block: &'a Block,
    /// How many rows a table has, in all of its pieces.
    pub rows: usize,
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
        let is_joined = joins(block);
        let marked = usize::from(block.marker.is_some());
        match &block.kind {
            Kind::Heading(level, text) => {
                let mut node = Node::new(Role::Heading);
                node.level = Some(usize::from(*level));
                node.label = Some(text.as_str().to_owned().into());
                node.children = self.links(marked, text);
                node
            }
            Kind::Table { rows, above, .. } => self.table(marked, rows, *above),
            Kind::Rule => Node::new(Role::Separator),
            Kind::Title(title) => {
                if let Some(id) = self.fold {
                    let mut own = Node::new(Role::Button);
                    own.label = Some(title.words().into());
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
                node.label = Some(words.as_str().to_owned().into());
                node.children = self.links(marked, words);
                node
            }
            Kind::Code { lines, .. } | Kind::Lines(lines) => {
                let lines: Vec<&str> = lines.iter().map(Text::as_str).collect();
                let mut node = Node::new(if is_joined { Role::Generic } else { Role::Code });
                let break_after = self.break_after();
                node.children = vec![self.text(0, &(lines.join("\n") + break_after))];
                node
            }
            Kind::Paragraph(text) => {
                let mut node = Node::new(if is_joined {
                    Role::Generic
                } else if marked > 0 {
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

    /// What stands between its last text and the piece of the same block that is told after it, in the same node.
    fn break_after(&self) -> &'static str {
        let is_apart = matches!(self.block.kind, Kind::Lines(_));
        let last = self.block.count().checked_sub(1).filter(|_| !is_apart);
        last.and_then(|last| self.block.goes_on(last)).unwrap_or("")
    }

    fn text(&mut self, number: usize, text: &str) -> NodeId {
        let id = node_id(&(self.id.0, "part", number));
        let mut node = Node::new(Role::Text);
        node.value = Some(text.to_owned().into());
        self.nodes.push((id, node));
        id
    }

    /// The text around its links, and the links.
    fn pieces(&mut self, index: usize, text: &Text) -> Vec<NodeId> {
        let marker = self.block.marker.as_ref().filter(|_| index > 0);
        let mut before = marker.map_or_else(String::new, |marker| marker.as_str().to_owned() + " ");
        let mut children = Vec::new();
        let mut at = 0;
        for link in leads(text) {
            before += &text.as_str()[at..link.range.start];
            at = link.range.end;
            if link.is_rest {
                // The piece before this one told of it, with all of its words.
                continue;
            }
            if !before.is_empty() {
                children.push(self.text(children.len(), &std::mem::take(&mut before)));
            }
            children.push(self.link(index, link));
        }
        before += &text.as_str()[at..];
        before += self.break_after();
        if !before.is_empty() {
            children.push(self.text(children.len(), &before));
        }
        children
    }

    fn links(&mut self, index: usize, text: &Text) -> Vec<NodeId> {
        leads(text)
            .into_iter()
            .map(|link| self.link(index, link))
            .collect()
    }

    fn link(&mut self, index: usize, link: Led) -> NodeId {
        let Led {
            range,
            lead,
            source,
            words,
            ..
        } = link;
        let id = (self.link)(source);
        let mut node = Node::new(Role::Link);
        node.label = Some(words.into());
        node.description = lead.about().map(str::to_owned);
        node.url = Some(lead.url().to_owned());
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

    /// A table, whose first piece says how many rows there are in all, and whose others are the rest of its rows.
    fn table(&mut self, marked: usize, rows: &[Vec<Text>], above: usize) -> Node {
        let columns = rows.first().map_or(0, Vec::len);
        let is_joined = joins(self.block);
        let mut table = Node::new(if is_joined {
            Role::RowGroup
        } else {
            Role::Table
        });
        if !is_joined {
            table.row_count = Some(self.rows);
            table.column_count = Some(columns);
        }
        for (index, cells) in rows.iter().enumerate() {
            let mut row = Node::new(Role::Row);
            row.row = Some(above + index + 1);
            for (column, text) in cells.iter().enumerate() {
                let number = marked + index * columns + column;
                let mut cell = Node::new(if above + index == 0 {
                    Role::ColumnHeader
                } else {
                    Role::Cell
                });
                cell.label = Some(text.as_str().to_owned().into());
                cell.row = Some(above + index + 1);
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
