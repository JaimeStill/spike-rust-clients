//! A document that grows, or becomes another.

use crate::builder::Rooted;
use crate::parser::{self, Definition};
use crate::text::{Look, Text};
use crate::{Block, Citations, Kind, Title};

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
    /// As the lines of a file that is a document by itself, in parts of a few, so that no more of a long one has to be
    /// laid out than shows.
    File,
}

/// How many lines of a file are together in one block.
const TOGETHER: usize = 32;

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
#[derive(Default)]
pub struct Document {
    form: Form,
    source: String,
    /// Its title, where it has one, and then what the source makes.
    blocks: Vec<Block>,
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
            source: 0,
        });
        if self.blocks[..had].iter().eq(&now) {
            return false;
        }
        let has = usize::from(now.is_some());
        self.blocks.splice(..had, now);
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
            Form::Plain => self.whole(Kind::Paragraph),
            Form::Code => self.whole(|text| Kind::Code {
                language: String::new(),
                lines: text.into_lines(),
            }),
            Form::File => self.parts(),
            Form::Markdown | Form::Lines => {
                let has_lines = self.form == Form::Lines;
                let known = self.defined_before(start);
                let (found, later) = parser::parse(&self.source[start..], start, known, has_lines);
                let mut definitions = known.to_vec();
                definitions.extend(later);
                if definitions == self.definitions {
                    found
                } else {
                    kept = self.lead();
                    self.open = (0, kept);
                    let (found, all) = parser::parse(&self.source, 0, &[], has_lines);
                    self.definitions = all;
                    found
                }
            }
        };
        for (_, block) in &mut found {
            block.cite(&self.citations);
        }
        if matches!(self.form, Form::Markdown | Form::Lines) {
            self.settle(&found, kept);
        }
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
        let new = found.into_iter().skip(same).map(|(_, block)| block);
        self.blocks.extend(new);
        Change { from, kept }
    }

    /// The whole source as one block, or none where there is nothing.
    fn whole(&self, kind: impl FnOnce(Text) -> Kind) -> Vec<Rooted> {
        if self.source.is_empty() {
            return Vec::new();
        }
        let mut text = Text::at(0);
        text.push(&self.source, 0, true, &Look::default());
        let block = Block {
            kind: kind(text),
            marker: None,
            depth: 0,
            quotes: 0,
            close: false,
            source: 0,
        };
        vec![(0, block)]
    }

    /// The whole source as blocks of a few lines, close under each other.
    fn parts(&self) -> Vec<Rooted> {
        let mut parts = Vec::new();
        let mut lines = Vec::new();
        for (_, whole) in self.whole(Kind::Paragraph) {
            if let Kind::Paragraph(text) = whole.kind {
                lines = text.into_lines();
            }
        }
        let mut lines = lines.into_iter();
        loop {
            let some: Vec<Text> = lines.by_ref().take(TOGETHER).collect();
            let Some(source) = some.first().map(|line| line.place(0).source()) else {
                return parts;
            };
            let block = Block {
                kind: Kind::Lines(some),
                marker: None,
                depth: 0,
                quotes: 0,
                close: source > 0,
                source,
            };
            parts.push((source, block));
        }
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

    /// The blocks so far, its title first.
    pub fn blocks(&self) -> &[Block] {
        &self.blocks
    }

    /// What has arrived.
    pub fn source(&self) -> &str {
        &self.source
    }
}
