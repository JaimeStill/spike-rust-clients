//! Reads a whole document at once, away from the thread that draws: a step at a time, so that it can be stopped, and
//! never past what it may hold.
//!
//! It gives the same blocks as [`Document::set`], which reads a text as it arrives. A step reads some lines and keeps the
//! blocks that nothing after them can change, by the same rule, and the next starts at the first that may. Where no block
//! ends in a step, the next is twice as long.

use crate::builder::Rooted;
use crate::document::{Document, Form, open_block, whole};
use crate::parser::{self, Definition};
use crate::text::{Look, Text};
use crate::{Block, Kind, cut};
use std::fmt;
use std::ops::Range;

/// How much of a text a step reads: some milliseconds.
const STEP: usize = 256 << 10;
/// What the parser holds for each mark that may mean something, while it reads a step. It makes a node of each and one of
/// the letters after it, of 48 bytes, in a list that doubles.
const MARK: usize = 192;
/// What a block costs beside its text: its row in a list, and what a tool is told of it.
const ROW: usize = 1 << 10;
/// What a cell costs beside its text, for a tool is told of each.
const CELL: usize = 512;

/// Why a document wasn't read to its end. Nothing of it is kept.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unread {
    /// Nobody wants it any more.
    Stopped,
    /// It would hold more than it may.
    TooMuch,
}

impl fmt::Display for Unread {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Stopped => "it was stopped",
            Self::TooMuch => "it takes more memory than a document may",
        })
    }
}

impl std::error::Error for Unread {}

impl Document {
    /// Reads a text that is all there, in which nothing is cited. It asks before each step whether it `is_wanted`, and
    /// within one while what the parser found is taken over: finding a step's blocks is one call of the parser, which can't be
    /// asked, and the longest wait of a stop, 0.16 s where 31 MiB are one block (2026-12-22, the development laptop). It ends once it holds more than `most` bytes, by [`Self::weight`], or a step would.
    pub fn read_all(
        form: Form,
        source: String,
        most: usize,
        is_wanted: impl Fn() -> bool,
    ) -> Result<Self, Unread> {
        let mut read = Reading {
            form,
            source: &source,
            definitions: Vec::new(),
            most,
            is_wanted: &is_wanted,
        };
        // A label can be defined after the links that use it, so all are found first, where there may be one.
        if form.is_marked() && source.contains("]:") {
            let mut definitions = Vec::new();
            read.steps(|_, found| {
                definitions.extend(found);
                Ok(())
            })?;
            read.definitions = definitions;
        }
        let mut blocks: Vec<Block> = Vec::new();
        let mut pieces: Vec<Range<usize>> = Vec::new();
        let mut weight = source.len();
        read.steps(|found, _| {
            for (_, mut block) in found {
                if !form.is_marked()
                    && let Some(last) = blocks.last()
                {
                    // It is all one block, of which the step before read the pieces before these.
                    block.piece.number = last.piece.number + 1;
                    block.piece.before = last.piece.after;
                    block.close = true;
                }
                weight += weigh(&block);
                if block.piece.ends() && !block.piece.starts() {
                    pieces.push(blocks.len() - block.piece.number..blocks.len() + 1);
                }
                blocks.push(block);
            }
            (weight <= most).then_some(()).ok_or(Unread::TooMuch)
        })?;
        let definitions = read.definitions;
        Ok(Self::of((form, source), blocks, pieces, definitions))
    }

    /// About how many bytes it takes: its source, and each block with what a list and a tool hold of it.
    pub fn weight(&self) -> usize {
        self.source().len() + self.blocks().iter().map(weigh).sum::<usize>()
    }
}

/// A text that is read a step at a time.
struct Reading<'a> {
    form: Form,
    source: &'a str,
    /// Where all links' labels lead, once that is known.
    definitions: Vec<Definition>,
    most: usize,
    is_wanted: &'a dyn Fn() -> bool,
}

impl Reading<'_> {
    /// Reads all of it, and gives each step's blocks that are settled, and the definitions found among them.
    fn steps(
        &self,
        mut take: impl FnMut(Vec<Rooted>, Vec<Definition>) -> Result<(), Unread>,
    ) -> Result<(), Unread> {
        let (mut start, mut long) = (0, STEP);
        while start < self.source.len() {
            if !(self.is_wanted)() {
                return Err(Unread::Stopped);
            }
            let end = self.source.floor_char_boundary(start.saturating_add(long));
            let line = self.source[end..].find('\n');
            let end = line.map_or(self.source.len(), |line| end + line + 1);
            let own = &self.source[start..end];
            if self.form.is_marked() && own.bytes().filter(is_mark).count() * MARK > self.most {
                return Err(Unread::TooMuch);
            }
            let (mut found, mut definitions) = self.step(own, start).ok_or(Unread::Stopped)?;
            if end < self.source.len() {
                let (from, count) = self.settled(&found, end).unwrap_or((start, 0));
                if from == start {
                    long *= 2;
                    continue;
                }
                found.truncate(count);
                definitions.retain(|it| it.source < from);
                start = from;
            } else {
                start = end;
            }
            take(found, definitions)?;
            long = STEP;
        }
        Ok(())
    }

    fn step(&self, own: &str, start: usize) -> Option<(Vec<Rooted>, Vec<Definition>)> {
        let (found, definitions) = if self.form.is_marked() {
            let has_lines = self.form == Form::Lines;
            parser::parse(self.is_wanted, own, start, &self.definitions, has_lines)?
        } else {
            let mut text = Text::at(start);
            text.push(own, start, true, &Look::default());
            (whole(self.form, text), Vec::new())
        };
        Some((cut::cut(found), definitions))
    }

    /// Where the first block starts that what comes after `end` may change, and how many are before it.
    fn settled(&self, found: &[Rooted], end: usize) -> Option<(usize, usize)> {
        if self.form.is_marked() {
            return open_block(&self.source[..end], found);
        }
        // The last piece may take more, and starts where the one before it ends.
        let (_, last) = found.last()?;
        let count = found.len() - 1;
        (count > 0).then(|| (last.texts().next().map_or(last.source, Text::start), count))
    }
}

/// Whether a byte may mean something in Markdown, and not a letter alone.
fn is_mark(byte: &u8) -> bool {
    byte.is_ascii_punctuation() && !matches!(byte, b',' | b';' | b'%' | b'/' | b'?' | b'@')
        || *byte == b'\n'
}

/// About how many bytes a block takes, with its row and what a tool is told of it.
fn weigh(block: &Block) -> usize {
    let is_table = matches!(block.kind, Kind::Table { .. });
    let own = size_of::<Text>() + if is_table { CELL } else { 0 };
    let texts = block.texts().map(|text| own + text.weight());
    ROW + size_of::<Block>() + texts.sum::<usize>()
}
