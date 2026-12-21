//! A document that grows.

use crate::builder::Rooted;
use crate::parser::{self, Definition};
use crate::text::{Look, Text};
use crate::{Block, Kind};

/// Markdown that arrives a piece at a time, and the blocks it makes so far.
#[derive(Default)]
pub struct Document {
    source: String,
    blocks: Vec<Block>,
    /// Where the last outermost block with a whole line starts, in the source and among the blocks.
    /// Nothing that arrives later changes what comes before it, other than a definition.
    open: (usize, usize),
    /// Where links' labels lead. A new one changes links anywhere.
    definitions: Vec<Definition>,
}

impl Document {
    /// Text that isn't Markdown, as one paragraph.
    pub fn plain(text: &str) -> Self {
        let mut paragraph = Text::at(0);
        paragraph.push(text, 0, true, &Look::default());
        Self {
            source: text.to_owned(),
            blocks: vec![Block {
                kind: Kind::Paragraph(paragraph),
                marker: None,
                depth: 0,
                quotes: 0,
                close: false,
                source: 0,
            }],
            ..Self::default()
        }
    }

    /// Adds Markdown at the end. Returns the index of the first block that changed.
    ///
    /// Only the last outermost block is read again, however long the document is, unless what arrived
    /// defines where a link's label leads.
    pub fn push(&mut self, more: &str) -> usize {
        self.source.push_str(more);
        let (start, mut kept) = self.open;
        let (mut found, later) =
            parser::parse(&self.source[start..], start, self.defined_before(start));
        let mut definitions = self.defined_before(start).to_vec();
        definitions.extend(later);
        if definitions != self.definitions {
            kept = 0;
            self.open = (0, 0);
            (found, self.definitions) = parser::parse(&self.source, 0, &[]);
        }
        self.settle(&found, kept);
        let same = self.blocks[kept..]
            .iter()
            .zip(&found)
            .take_while(|(old, (_, new))| *old == new)
            .count();
        self.blocks.truncate(kept + same);
        let new = found.into_iter().skip(same).map(|(_, block)| block);
        self.blocks.extend(new);
        kept + same
    }

    /// The definitions that stand before a place in the source.
    fn defined_before(&self, source: usize) -> &[Definition] {
        let before = |definition: &Definition| definition.source < source;
        &self.definitions[..self.definitions.partition_point(before)]
    }

    /// Notes which of the blocks just found, after those kept, may still change.
    fn settle(&mut self, found: &[Rooted], kept: usize) {
        // Until its first line is whole, a new block may yet prove to be more of the one before: a
        // table's next row starts as a lone bar. And what stands right above a block, with no blank
        // line between, can decide how the block reads.
        let whole = self.source.rfind('\n').unwrap_or(0);
        for (index, (root, _)) in found.iter().enumerate().rev() {
            let line = self.source[..*root].rfind('\n').map_or(0, |end| end + 1);
            let first = index == 0 || found[index - 1].0 != *root;
            let above = self.source[..line].lines().next_back();
            if first && *root <= whole && above.is_none_or(|above| above.trim().is_empty()) {
                self.open = (line, kept + index);
                return;
            }
        }
    }

    /// The blocks so far.
    pub fn blocks(&self) -> &[Block] {
        &self.blocks
    }

    /// What has arrived.
    pub fn source(&self) -> &str {
        &self.source
    }
}
