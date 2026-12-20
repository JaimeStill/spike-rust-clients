//! Markdown as blocks of styled text, parsed while it arrives.
//!
//! Every type here is our own. Each [`Text`] knows where its letters stand in the source, so that a
//! [`Place`] in it still names the same letter after more has arrived and the text was parsed anew.

mod builder;
mod document;
mod highlight;
mod parser;
mod text;

pub use document::Document;
pub use highlight::{Highlighter, Token};
pub use text::{Link, Look, Place, Text};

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
}

/// What a block is, and its text.
#[derive(Clone, Debug, PartialEq)]
pub enum Kind {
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
    /// A table. The first row is its head.
    Table {
        /// How each column is aligned.
        columns: Vec<Align>,
        /// The cells of each row.
        rows: Vec<Vec<Text>>,
    },
    /// A line across.
    Rule,
}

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
            Kind::Heading(_, text) | Kind::Paragraph(text) => (Some(text), &[], &[]),
            Kind::Code { lines, .. } => (None, lines, &[]),
            Kind::Table { rows, .. } => (None, &[], rows),
            Kind::Rule => (None, &[], &[]),
        };
        let texts = one.into_iter().chain(many).chain(rows.iter().flatten());
        self.marker.iter().chain(texts)
    }
}
