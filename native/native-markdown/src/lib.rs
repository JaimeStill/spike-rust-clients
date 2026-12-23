//! Markdown as blocks of styled text, parsed while it arrives.
//!
//! Every type here is our own. Each [`Text`] knows where its letters stand in the source, so that a
//! [`Place`] in it still names the same letter after more has arrived and the text was parsed anew.

mod builder;
mod citation;
mod conversation;
mod cut;
mod document;
mod parser;
mod reading;
mod selection;
mod text;
mod title;

pub use citation::{Citations, Cited};
pub use conversation::{At, Content, Conversation, Message, Reference, Speaker, Spot};
pub use document::{Change, Document, Form};
pub use reading::Unread;
pub use selection::{Grain, Selection, Stood};
use std::sync::Arc;
pub use text::{Cut, Link, Look, Place, Text};
pub use title::{Title, Tone};

/// A heading, a paragraph, or another piece of a document that stands on lines of its own. Lists and
/// quotes aren't nested: each block says how deep in them it is.
#[derive(Clone, Debug, PartialEq)]
pub struct Block {
    /// What it is.
    pub kind: Kind,
    /// The number or bullet before it, on the first block of a list's item.
    pub marker: Option<Text>,
    /// How many lists it is in.
    pub depth: usize,
    /// How many quotes it is in.
    pub quotes: usize,
    /// Whether it belongs close under the block before it.
    pub close: bool,
    /// Which piece of a block that is cut for its length it is.
    pub piece: Piece,
    /// Where it starts in the source.
    pub(crate) source: usize,
}

/// How one of the pieces that a long block is cut into goes on from another: see [`Block::piece`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Joint {
    /// It doesn't: what stands beside it is another block.
    #[default]
    Apart,
    /// On the next line or row.
    Line,
    /// Within the line, with no letter between them.
    Within,
}

impl Joint {
    fn between(self) -> Option<&'static str> {
        match self {
            Self::Apart => None,
            Self::Line => Some("\n"),
            Self::Within => Some(""),
        }
    }
}

/// Where a piece stands in the block that it is cut from. A block that isn't cut is its own only piece.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Piece {
    /// How many come before it.
    pub number: usize,
    /// How it goes on from the one before it.
    pub before: Joint,
    /// How the one after it goes on from it.
    pub after: Joint,
}

impl Piece {
    /// Whether the block starts in it.
    pub fn starts(&self) -> bool {
        self.before == Joint::Apart
    }

    /// Whether the block ends in it.
    pub fn ends(&self) -> bool {
        self.after == Joint::Apart
    }
}

/// What a block is, and its text.
#[derive(Clone, Debug, PartialEq)]
pub enum Kind {
    /// What a message is called, above it. It is no text of the conversation's: it is neither selected nor copied.
    Title(Title),
    /// A heading of a level from 1 to 6.
    Heading(u8, Text),
    /// Running text.
    Paragraph(Text),
    /// Code, a text to each line.
    Code {
        /// The language it claims to be in, or nothing.
        language: String,
        /// Its lines, without their line breaks.
        lines: Vec<Text>,
    },
    /// Some of the lines of a file, a text to each: see [`Form::File`].
    Lines(Vec<Text>),
    /// A table, or a piece of one.
    Table {
        /// How each column is aligned.
        columns: Vec<Align>,
        /// The cells of each row.
        rows: Vec<Vec<Text>>,
        /// How many rows of the table are in the pieces before it. Its first row, where there are none, is the head.
        above: usize,
        /// Of a table that is cut, the cells of each column that its width follows from, the head's first, so that it is
        /// the same in every piece.
        longest: Option<Longest>,
    },
    /// An image that stands alone. One among words shows as its words.
    Image {
        /// Where the image is.
        target: Arc<str>,
        /// What it shows, in words.
        words: Text,
    },
    /// A line across.
    Rule,
}

/// Some cells of each column.
pub type Longest = Arc<[Vec<Text>]>;

/// Where a table's column puts its text.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Align {
    /// At the left.
    #[default]
    Left,
    /// In the middle.
    Center,
    /// At the right.
    Right,
}

impl Block {
    /// Every text in it, in reading order.
    pub fn texts(&self) -> impl Iterator<Item = &Text> {
        let (one, many, rows): (_, &[Text], &[Vec<Text>]) = match &self.kind {
            Kind::Heading(_, text) | Kind::Paragraph(text) | Kind::Image { words: text, .. } => {
                (Some(text), &[], &[])
            }
            Kind::Code { lines, .. } | Kind::Lines(lines) => (None, lines, &[]),
            Kind::Table { rows, .. } => (None, &[], rows),
            Kind::Title(_) | Kind::Rule => (None, &[], &[]),
        };
        let texts = one.into_iter().chain(many).chain(rows.iter().flatten());
        self.marker.iter().chain(texts)
    }

    /// How many texts are in it.
    pub fn count(&self) -> usize {
        let own = match &self.kind {
            Kind::Heading(..) | Kind::Paragraph(_) | Kind::Image { .. } => 1,
            Kind::Code { lines, .. } | Kind::Lines(lines) => lines.len(),
            Kind::Table { rows, .. } => rows.len() * rows.first().map_or(0, Vec::len),
            Kind::Title(_) | Kind::Rule => 0,
        };
        usize::from(self.marker.is_some()) + own
    }

    /// The text of this number, as [`Self::texts`] counts, without looking at those before it.
    pub fn text(&self, number: usize) -> Option<&Text> {
        let Some(number) = number.checked_sub(usize::from(self.marker.is_some())) else {
            return self.marker.as_ref();
        };
        match &self.kind {
            Kind::Heading(_, text) | Kind::Paragraph(text) | Kind::Image { words: text, .. } => {
                (number == 0).then_some(text)
            }
            Kind::Code { lines, .. } | Kind::Lines(lines) => lines.get(number),
            // A row has as many cells as the head: the parser fills it up, or leaves out the rest.
            Kind::Table { rows, .. } => {
                let columns = rows.first()?.len().max(1);
                rows.get(number / columns)?.get(number % columns)
            }
            Kind::Title(_) | Kind::Rule => None,
        }
    }

    /// What stands between a text and the one that goes on from it in the next piece: nothing or a line break, or `None`
    /// where the text doesn't go on there.
    pub fn goes_on(&self, number: usize) -> Option<&'static str> {
        if number + 1 != self.count() {
            return None;
        }
        self.piece.after.between()
    }

    /// Whether it shows the same letters as another, in the same way.
    pub(crate) fn reads_as(&self, other: &Self) -> bool {
        let is_same_kind =
            std::mem::discriminant(&self.kind) == std::mem::discriminant(&other.kind);
        let place = |it: &Self| (it.depth, it.quotes, it.marker.is_some(), it.piece);
        let letters = |it: &Self| {
            it.texts()
                .map(|text| text.as_str().to_owned())
                .collect::<Vec<_>>()
        };
        is_same_kind && place(self) == place(other) && letters(self) == letters(other)
    }

    /// Makes links of the handles it cites, but in code.
    pub(crate) fn cite(&mut self, citations: &Citations) {
        match &mut self.kind {
            Kind::Heading(_, text) | Kind::Paragraph(text) => text.cite(citations),
            Kind::Table { rows, .. } => {
                for text in rows.iter_mut().flatten() {
                    text.cite(citations);
                }
            }
            Kind::Title(_)
            | Kind::Code { .. }
            | Kind::Lines(_)
            | Kind::Image { .. }
            | Kind::Rule => {}
        }
    }
}

/// What stands between a text of a block and the one before it when both are copied. `index` counts as
/// [`Block::texts`] does, and for the first text the one before is in the block above.
pub(crate) fn separator(block: &Block, index: usize) -> String {
    let marked = usize::from(block.marker.is_some());
    if let (0, Some(between)) = (index, block.piece.before.between()) {
        return between.to_owned();
    }
    if index == 0 {
        let lines = if block.close { "\n" } else { "\n\n" };
        return lines.to_owned() + &"  ".repeat(block.depth.saturating_sub(marked));
    }
    if index == marked {
        return " ".to_owned();
    }
    let within_row = match &block.kind {
        Kind::Table { rows, .. } => {
            let columns = rows.first().map_or(1, Vec::len).max(1);
            !(index - marked).is_multiple_of(columns)
        }
        _ => false,
    };
    if within_row { "\t" } else { "\n" }.to_owned()
}
