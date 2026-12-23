//! A document that grows, or becomes another.

use crate::builder::Rooted;
use crate::parser::{self, Definition};
use crate::text::{Look, Text};
use crate::{Block, Citations, Kind, Piece, Title, cut};
use std::ops::Range;

/// How a document's text is read.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Form {
    /// As Markdown.
    #[default]
    Markdown,
    /// As Markdown in which a line that ends, ends, as a person who types a message means it.
    Lines,
    /// As it is, in one paragraph.
    Plain,
    /// As code.
    Code,
    /// As the lines of a file that is a document by itself.
    File,
}

impl Form {
    /// Whether marks in the text mean something, as Markdown's do.
    pub(crate) fn is_marked(self) -> bool {
        matches!(self, Self::Markdown | Self::Lines)
    }
}

/// Which blocks a change touched: those from `from` on, but for the last `kept`, which show the same letters as as many
/// did at the end before. Where they stand in the source may be another place now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Change {
    /// The first that changed, or how many there are where none did.
    pub from: usize,
    /// How many at the end show what they did.
    pub kept: usize,
}

/// Text that arrives a piece at a time, and the blocks it makes so far.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Document {
    form: Form,
    source: String,
    /// Its title, where it has one, and then what the source makes.
    blocks: Vec<Block>,
    /// The blocks that are pieces of one, for each that is cut, in order.
    cut: Vec<Range<usize>>,
    /// Where the last outermost block with a whole line starts, in the source and among the blocks.
    /// Nothing that arrives later changes what comes before it, other than a definition.
    open: (usize, usize),
    /// Where links' labels lead. A new one changes links anywhere.
    definitions: Vec<Definition>,
    /// Where the handles it cites lead.
    citations: Citations,
}

impl Document {
    /// Text that isn't Markdown, as one paragraph.
    pub fn plain(text: &str) -> Self {
        let mut document = Self {
            form: Form::Plain,
            ..Self::default()
        };
        document.push(text);
        document
    }

    /// Adds text at the end. Returns which blocks changed.
    ///
    /// Only the last outermost block is read again, however long the document is, unless what arrived
    /// defines where a link's label leads.
    pub fn push(&mut self, more: &str) -> Change {
        self.source.push_str(more);
        self.read()
    }

    /// Whether a text only adds to what there is.
    pub fn is_grown_by(&self, form: Form, text: &str) -> bool {
        self.form == form && text.starts_with(&self.source)
    }

    /// Makes this its text, read like this, with where the handles it cites lead. Returns which
    /// blocks changed. Text that only adds to what there is costs what is new.
    pub fn set(&mut self, form: Form, text: &str, citations: &Citations) -> Change {
        let is_grown = self.is_grown_by(form, text);
        if is_grown && self.citations == *citations {
            let more = &text[self.source.len()..];
            return if more.is_empty() {
                Change {
                    from: self.blocks.len(),
                    kept: 0,
                }
            } else {
                self.push(more)
            };
        }
        self.form = form;
        self.citations.clone_from(citations);
        text.clone_into(&mut self.source);
        self.definitions.clear();
        self.open = (0, self.lead());
        self.read()
    }

    /// Gives it this title, or none. Returns whether that changed anything.
    pub fn entitle(&mut self, title: Option<&Title>) -> bool {
        let had = self.lead();
        let now = title.map(|title| Block {
            kind: Kind::Title(title.clone()),
            marker: None,
            depth: 0,
            quotes: 0,
            close: false,
            piece: Piece::default(),
            source: 0,
        });
        if self.blocks[..had].iter().eq(&now) {
            return false;
        }
        let has = usize::from(now.is_some());
        self.blocks.splice(..had, now);
        for cut in &mut self.cut {
            *cut = cut.start - had + has..cut.end - had + has;
        }
        self.open.1 = self.open.1 - had + has;
        true
    }

    /// How many blocks stand before what the source makes.
    fn lead(&self) -> usize {
        let is_title = |block: &Block| matches!(block.kind, Kind::Title(_));
        usize::from(self.blocks.first().is_some_and(is_title))
    }

    /// Reads what may have changed, and returns which blocks did.
    fn read(&mut self) -> Change {
        let (start, mut kept) = self.open;
        let mut found = match self.form {
            Form::Plain | Form::Code | Form::File => self.whole(),
            Form::Markdown | Form::Lines => {
                let has_lines = self.form == Form::Lines;
                let known = self.defined_before(start);
                let (found, later) = parse(&self.source[start..], start, known, has_lines);
                let mut definitions = known.to_vec();
                definitions.extend(later);
                if definitions == self.definitions {
                    found
                } else {
                    kept = self.lead();
                    self.open = (0, kept);
                    let (found, all) = parse(&self.source, 0, &[], has_lines);
                    self.definitions = all;
                    found
                }
            }
        };
        for (_, block) in &mut found {
            block.cite(&self.citations);
        }
        let found = cut::cut(found);
        if self.form.is_marked()
            && let Some((line, index)) = open_block(&self.source, &found)
        {
            self.open = (line, kept + index);
        }
        let start_at = kept;
        let same = self.blocks[kept..]
            .iter()
            .zip(&found)
            .take_while(|(old, (_, new))| *old == new)
            .count();
        let from = kept + same;
        let ends = self.blocks[from..].iter().rev();
        let ends = ends.zip(found[same..].iter().rev());
        let kept = ends.take_while(|(old, (_, new))| old.reads_as(new)).count();
        self.blocks.truncate(from);
        self.cut
            .truncate(self.cut.partition_point(|cut| cut.start < start_at));
        let ends = found.iter().enumerate();
        let ends = ends.filter(|(_, (_, block))| block.piece.ends() && !block.piece.starts());
        self.cut.extend(ends.map(|(last, (_, block))| {
            let last = start_at + last;
            last - block.piece.number..last + 1
        }));
        let new = found.into_iter().skip(same).map(|(_, block)| block);
        self.blocks.extend(new);
        Change { from, kept }
    }

    /// The whole source as one block, or none where there is nothing.
    fn whole(&self) -> Vec<Rooted> {
        if self.source.is_empty() {
            return Vec::new();
        }
        let mut text = Text::at(0);
        text.push(&self.source, 0, true, &Look::default());
        whole(self.form, text)
    }

    /// One that was read elsewhere. More text would have it read again from its start.
    pub(crate) fn of(
        (form, source): (Form, String),
        blocks: Vec<Block>,
        cut: Vec<Range<usize>>,
        definitions: Vec<Definition>,
    ) -> Self {
        Self {
            form,
            source,
            blocks,
            cut,
            open: (0, 0),
            definitions,
            citations: Citations::default(),
        }
    }

    /// The definitions that stand before a place in the source.
    fn defined_before(&self, source: usize) -> &[Definition] {
        let before = |definition: &Definition| definition.source < source;
        &self.definitions[..self.definitions.partition_point(before)]
    }

    /// The blocks so far, its title first.
    pub fn blocks(&self) -> &[Block] {
        &self.blocks
    }

    /// The pieces of the block that one is a piece of: itself alone, where it isn't cut.
    pub(crate) fn pieces(&self, block: usize) -> Range<usize> {
        let after = self.cut.partition_point(|cut| cut.end <= block);
        let cut = self.cut.get(after).filter(|cut| cut.contains(&block));
        cut.cloned().unwrap_or(block..block + 1)
    }

    /// What has arrived.
    pub fn source(&self) -> &str {
        &self.source
    }
}

/// Reads what arrived, on the thread that waits for it.
fn parse(
    source: &str,
    base: usize,
    known: &[Definition],
    has_lines: bool,
) -> (Vec<Rooted>, Vec<Definition>) {
    parser::parse(&|| true, source, base, known, has_lines).unwrap_or_default()
}

/// A text that isn't marked, as the one block it is.
pub(crate) fn whole(form: Form, text: Text) -> Vec<Rooted> {
    let source = text.start();
    let kind = match form {
        Form::Code => Kind::Code {
            language: String::new(),
            lines: text.into_lines(),
        },
        Form::File => Kind::Lines(text.into_lines()),
        Form::Plain | Form::Markdown | Form::Lines => Kind::Paragraph(text),
    };
    let block = Block {
        kind,
        marker: None,
        depth: 0,
        quotes: 0,
        close: false,
        piece: Piece::default(),
        source,
    };
    vec![(source, block)]
}

/// Of the blocks just found at the end of a source, the first that what follows may still change: where its line starts,
/// and which it is. None, where that is one found before.
pub(crate) fn open_block(source: &str, found: &[Rooted]) -> Option<(usize, usize)> {
    // Until its first line is whole, a new block may yet prove to be more of the one before: a
    // table's next row starts as a lone bar. And what stands right above a block, with no blank
    // line between, can decide how the block reads.
    let whole = source.rfind('\n').unwrap_or(0);
    let mut last = found.iter().enumerate().rev();
    last.find_map(|(index, (root, _))| {
        let line = source[..*root].rfind('\n').map_or(0, |end| end + 1);
        let first = index == 0 || found[index - 1].0 != *root;
        let above = source[..line].lines().next_back();
        let is_open = first && *root <= whole && above.is_none_or(|above| above.trim().is_empty());
        is_open.then_some((line, index))
    })
}
