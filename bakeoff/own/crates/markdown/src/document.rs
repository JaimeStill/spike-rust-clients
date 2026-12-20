//! A document that grows.

use crate::highlight::{Cache, Highlighter};
use crate::text::{Look, Text};
use crate::{Block, Kind, parser};

/// Markdown that arrives a piece at a time, and the blocks it makes so far.
#[derive(Default)]
pub struct Document {
    source: String,
    blocks: Vec<Block>,
    /// Where the last outermost block with a whole line starts, in the source and among the blocks.
    /// Nothing that arrives later changes what comes before it, unless the document defines
    /// references.
    open: (usize, usize),
    references: bool,
    cache: Cache,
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
            }],
            ..Self::default()
        }
    }

    /// Adds Markdown at the end. Returns the index of the first block that may have changed, and
    /// the blocks that stood from there on.
    pub fn push(&mut self, highlighter: &Highlighter, more: &str) -> (usize, Vec<Block>) {
        self.source.push_str(more);
        // A reference's definition changes links anywhere, so such a document is read whole.
        self.references |= self.source[self.open.0..].contains("]:");
        if self.references {
            self.open = (0, 0);
        }
        let (start, kept) = self.open;
        let found = parser::parse(&self.source[start..], start, highlighter, &mut self.cache);
        let old = self.blocks.split_off(kept);
        // Until its first line is whole, a new block may yet prove to be more of the one before: a
        // table's next row starts as a lone bar.
        let settled = self.source.rfind('\n').unwrap_or(0);
        let last = found.iter().rev().find(|(root, _)| *root <= settled);
        if let Some(root) = last.map(|(root, _)| *root) {
            let before = found.iter().take_while(|(other, _)| *other != root).count();
            let line = self.source[..root].rfind('\n').map_or(0, |index| index + 1);
            self.open = (line, kept + before);
        }
        self.blocks
            .extend(found.into_iter().map(|(_, block)| block));
        (kept, old)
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
