//! The space around the blocks of a conversation, and how high they may be.

use crate::Theme;
use native_markdown::{Block, Conversation, Kind, Speaker};

/// Between what the person wrote and the edges of its box: `space.xs`, at a list's scale of 1.
const PADDING: f32 = 0.75 * Theme::SPACE;
/// Between a quote and the top and bottom of its box: `space.2xs`.
const QUOTED: f32 = 0.5 * Theme::SPACE;
/// Between two messages: `space.m`.
const APART: f32 = 1.5 * Theme::SPACE;
/// Above the first block and below the last: `space.xs`.
const EDGE: f32 = 0.75 * Theme::SPACE;

/// How high a block may be in text of a size, until it's measured.
pub fn estimate(block: &Block, width: f32, text: f32) -> f32 {
    let line = text * 1.45;
    let letters = (width / (text * 0.5)).max(1.0);
    let lines = |text: &str| (text.len() as f32 / letters).ceil().max(1.0);
    let height = match &block.kind {
        Kind::Heading(_, text) | Kind::Paragraph(text) => line * lines(text.as_str()),
        Kind::Code { lines: code, .. } => line * code.len() as f32 + 24.0,
        Kind::Table { rows, .. } => (line + 14.0) * rows.len() as f32,
        Kind::Image { .. } => line + 24.0,
        Kind::Rule => 9.0,
    };
    height.ceil()
}

/// How far a message sets its blocks in.
pub fn inset(theme: &Theme, speaker: Speaker) -> f32 {
    if speaker == Speaker::Person {
        theme.space.xs
    } else {
        0.0
    }
}

/// The space above and below a block that belongs to it, for text of the usual size.
pub fn around(conversation: &Conversation, message: usize, block: usize) -> (f32, f32) {
    let messages = conversation.messages();
    let said = &messages[message];
    let blocks = said.blocks();
    let is_quoted = |index: Option<usize>| {
        let block = index.and_then(|index| blocks.get(index));
        block.is_some_and(|block| block.quotes > 0)
    };
    let (before, after) = (block.checked_sub(1), block + 1);
    let own = is_quoted(Some(block));
    let padding = |is_edge| if is_edge { QUOTED } else { 0.0 };
    let mut above = padding(own && !is_quoted(before));
    let mut below = padding(own && !is_quoted(Some(after)));
    let person = if said.speaker == Speaker::Person {
        PADDING
    } else {
        0.0
    };
    above += match before {
        Some(_) => space_above(&blocks[block]),
        None => person + if message == 0 { EDGE } else { APART },
    };
    if after == blocks.len() {
        below += person;
        let is_last = message + 1 == messages.len();
        below += if is_last { EDGE } else { 0.0 };
    }
    (above, below)
}

/// The space between a block and the one above it.
fn space_above(block: &Block) -> f32 {
    match &block.kind {
        Kind::Heading(1..=2, _) => 22.0,
        Kind::Heading(..) => 16.0,
        _ if block.close => 4.0,
        _ => 12.0,
    }
}
