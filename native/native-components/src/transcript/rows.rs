//! The space around the blocks of a conversation, and how high they may be.

use crate::Theme;
use native_markdown::{Block, Conversation, Joint, Kind, Speaker};

/// Between what the person wrote, with its title, and the top and bottom of its box: `space.2xs`, at a list's scale of 1.
const PADDING: f32 = 0.5 * Theme::SPACE;
/// Between a quote and the top and bottom of its box: `space.2xs`.
const QUOTED: f32 = 0.5 * Theme::SPACE;
/// Between two messages: `space.s`.
const APART: f32 = Theme::SPACE;
/// Between a title and what it stands over: `space.3xs`.
const UNDER: f32 = 0.25 * Theme::SPACE;
/// Above the first block and below the last: `space.xs`.
const EDGE: f32 = 0.75 * Theme::SPACE;

/// How high a block may be in text of a size, until it's measured.
pub fn estimate(block: &Block, width: f32, text: f32) -> f32 {
    let line = text * 1.45;
    let letters = (width / (text * 0.5)).max(1.0);
    let lines = |text: &str| (text.len() as f32 / letters).ceil().max(1.0);
    let height = match &block.kind {
        Kind::Title(title) => line * lines(&title.words()),
        Kind::Heading(_, text) | Kind::Paragraph(text) => line * lines(text.as_str()),
        Kind::Code { lines: code, .. } => {
            let ends = [block.piece.before, block.piece.after];
            let ends = ends.iter().filter(|it| **it == Joint::Apart).count();
            let own = code.iter().map(|it| line * lines(it.as_str()));
            own.sum::<f32>() + 12.0 * ends as f32
        }
        Kind::Lines(own) => own.iter().map(|it| line * lines(it.as_str())).sum(),
        Kind::Table { rows, .. } => (line + 14.0) * rows.len() as f32,
        Kind::Image { .. } => line + 24.0,
        Kind::Rule => 9.0,
    };
    height.ceil()
}

/// The widest that the box of what a person wrote gets, of the room there is.
const SHARE: f32 = 0.85;

/// The space between the box of what a person wrote and what is in it: at its sides, and at its top and bottom.
pub fn boxed(theme: &Theme) -> (f32, f32) {
    (theme.space.s, theme.space.xs2)
}

/// How wide a message's blocks may be, where there is room for this.
pub fn room(theme: &Theme, speaker: Speaker, width: f32) -> f32 {
    if speaker == Speaker::Person {
        (width * SHARE).floor() - 2.0 * boxed(theme).0
    } else {
        width
    }
}

/// The space at the left and the right of the widest that a block gets.
pub fn beside(theme: &Theme, speaker: Speaker, width: f32) -> (f32, f32) {
    if speaker == Speaker::Person {
        let pad = boxed(theme).0;
        (width - room(theme, speaker, width) - pad, pad)
    } else {
        (0.0, 0.0)
    }
}

/// Whether a tool reads a block as one with the block before it, of which it is the next piece. The lines of a file are
/// read a piece at a time, since there may be very many, but each line whole.
pub fn joins(block: &Block) -> bool {
    match (&block.kind, block.piece.before) {
        (_, Joint::Apart) | (Kind::Lines(_), Joint::Line) => false,
        (_, Joint::Line | Joint::Within) => true,
    }
}

/// Whether a block is a message's title.
pub fn is_title(block: &Block) -> bool {
    matches!(block.kind, Kind::Title(_))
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
        Some(before) if is_title(&blocks[before]) => UNDER,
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
        _ if block.piece.number > 0 => 0.0,
        Kind::Heading(1..=2, _) => 22.0,
        Kind::Heading(..) => 16.0,
        Kind::Lines(_) => 0.0,
        _ if block.close => 4.0,
        _ => 12.0,
    }
}
