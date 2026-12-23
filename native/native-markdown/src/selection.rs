//! What is selected, by a pointer that is pressed in one place and let go in another.

use crate::{At, Conversation, Joint, Kind, Spot};
use unicode_segmentation::UnicodeSegmentation;

/// What a selection grows by.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Grain {
    /// Letters, as for a single press.
    Letter,
    /// Words, as for a second press.
    Word,
    /// A paragraph, a cell, or the whole of a code block, as for a third press.
    Passage,
}

/// Where the ends of a selection stood in a message, and the letters before each, for [`Selection::after`]. An end
/// that was elsewhere is `Some(None)`, and one that couldn't be found `None`.
#[derive(Debug)]
pub struct Stood([Option<Option<(At, String)>>; 4]);

/// A selection in a [`Conversation`]. It stays on the same letters while messages grow.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Selection {
    grain: Grain,
    /// What was pressed: its start and its end.
    anchor: (Spot, Spot),
    focus: (Spot, Spot),
    still: bool,
}

impl Selection {
    /// Starts at the gap between letters `near` the pointer, or at the word or passage whose letter is
    /// `under` it.
    pub fn new(conversation: &Conversation, near: At, under: At, grain: Grain) -> Option<Self> {
        let found = around(conversation, near, under, grain)?;
        Some(Self {
            grain,
            anchor: found,
            focus: found,
            still: grain == Grain::Letter,
        })
    }

    /// Everything.
    pub fn all(conversation: &Conversation) -> Option<Self> {
        let (start, end) = conversation.ends()?;
        let (start, end) = (conversation.spot(start)?, conversation.spot(end)?);
        Some(Self {
            grain: Grain::Letter,
            anchor: (start, start),
            focus: (end, end),
            still: false,
        })
    }

    /// Takes its moving end to the pointer.
    pub fn extend(&mut self, conversation: &Conversation, near: At, under: At) {
        if let Some(found) = around(conversation, near, under, self.grain) {
            self.still &= found == self.focus;
            self.focus = found;
        }
    }

    /// The selected letters, from right before the first to right after the last, as they stand now.
    pub fn range(&self, conversation: &Conversation) -> Option<(At, At)> {
        let start = conversation.find(self.anchor.0.min(self.focus.0))?;
        let end = conversation.find(self.anchor.1.max(self.focus.1))?;
        conversation.tight((start, end))
    }

    /// Where it starts now, also where nothing is selected.
    pub fn place(&self, conversation: &Conversation) -> Option<At> {
        conversation.find(self.anchor.0.min(self.focus.0))
    }

    /// The same selection where this many messages went from `at` on, and as many others came there. Nothing, where an
    /// end of it was in one that went.
    pub fn moved(&self, at: usize, gone: usize, came: usize) -> Option<Self> {
        let moved = |(start, end): (Spot, Spot)| {
            Some((start.moved(at, gone, came)?, end.moved(at, gone, came)?))
        };
        Some(Self {
            anchor: moved(self.anchor)?,
            focus: moved(self.focus)?,
            ..*self
        })
    }

    fn spots(&self) -> [Spot; 4] {
        [self.anchor.0, self.anchor.1, self.focus.0, self.focus.1]
    }

    /// Notes what stands before each of its ends that is in a message, before that is replaced.
    pub fn stand(&self, conversation: &Conversation, message: usize) -> Stood {
        Stood(self.spots().map(|spot| {
            if spot.message() != message {
                return Some(None);
            }
            let at = conversation.find(spot)?;
            let before = conversation.text(at)?.as_str()[..at.offset].to_owned();
            Some(Some((at, before)))
        }))
    }

    /// The same selection after a message was replaced: each end that was in it stays where the same letters stand
    /// before it, in the same text of the same block. Nothing, where they don't: a selection never moves to letters
    /// that a person didn't select.
    pub fn after(&self, stood: Stood, conversation: &Conversation) -> Option<Self> {
        let mut spots = self.spots();
        for (spot, stood) in spots.iter_mut().zip(stood.0) {
            if let Some((at, before)) = stood? {
                if !conversation.text(at)?.as_str().starts_with(&before) {
                    return None;
                }
                *spot = conversation.spot(at)?;
            }
        }
        let [start, end, from, to] = spots;
        Some(Self {
            anchor: (start, end),
            focus: (from, to),
            ..*self
        })
    }

    /// The passage that was clicked, where it was a plain click and selected nothing.
    pub fn clicked(&self, conversation: &Conversation) -> Option<Self> {
        let at = conversation.find(self.anchor.0).filter(|_| self.still)?;
        Self::new(conversation, at, at, Grain::Passage)
    }
}

fn around(conversation: &Conversation, near: At, under: At, grain: Grain) -> Option<(Spot, Spot)> {
    let (start, end) = match grain {
        Grain::Letter => (near, near),
        Grain::Word => word(conversation, under)?,
        Grain::Passage => passage(conversation, under)?,
    };
    Some((conversation.spot(start)?, conversation.spot(end)?))
}

/// The word that a letter is in, also where the block is cut within it.
fn word(conversation: &Conversation, under: At) -> Option<(At, At)> {
    let letters = conversation.text(under)?.as_str();
    let mut words = letters.split_word_bound_indices();
    let found = words.rfind(|(start, _)| *start <= under.offset);
    let (from, word) = found.unwrap_or_default();
    let (mut start, mut end) = (under.start(), under.start());
    (start.offset, end.offset) = (from, from + word.len());
    while let Some((at, before)) = beside(conversation, start, false) {
        let before = before.split_word_bounds().next_back()?;
        let letters = &conversation.text(start)?.as_str()[..first(conversation, start)?];
        if start.offset > 0 || !is_one(before, letters) {
            break;
        }
        start = At {
            offset: at.offset - before.len(),
            ..at
        };
    }
    while let Some((at, after)) = beside(conversation, end, true) {
        let letters = conversation.text(end)?.as_str();
        let after = after.split_word_bounds().next()?;
        let last = letters.split_word_bounds().next_back()?;
        if end.offset < letters.len() || !is_one(last, after) {
            break;
        }
        end = At {
            offset: after.len(),
            ..at
        };
    }
    Some((start, end))
}

/// How long the first word is of the text a place is in.
fn first(conversation: &Conversation, at: At) -> Option<usize> {
    let letters = conversation.text(at)?.as_str();
    letters.split_word_bounds().next().map(str::len)
}

/// Whether two stretches of letters are one word where nothing stands between them.
fn is_one(one: &str, other: &str) -> bool {
    let both = one.to_owned() + other;
    both.split_word_bounds().next().map(str::len) == Some(both.len())
}

/// The text that goes on from the one a place is in, or that this goes on from, where a cut falls within a line: its
/// letters, and its start or its end.
fn beside(conversation: &Conversation, at: At, is_after: bool) -> Option<(At, &str)> {
    let blocks = conversation.messages().get(at.message)?.blocks();
    let own = &blocks[at.block];
    let (joint, is_edge, block) = if is_after {
        let last = at.text + 1 == own.count();
        (own.piece.after, last, at.block + 1)
    } else {
        // What goes on has no marker, so its first text is what goes on.
        (own.piece.before, at.text == 0, at.block.checked_sub(1)?)
    };
    if joint != Joint::Within || !is_edge {
        return None;
    }
    let text = if is_after {
        0
    } else {
        blocks[block].count() - 1
    };
    let there = At {
        block,
        text,
        offset: 0,
        ..at
    };
    let letters = conversation.text(there)?.as_str();
    let offset = if is_after { 0 } else { letters.len() };
    Some((At { offset, ..there }, letters))
}

/// All of the paragraph, the cell, the line of a file, or the code that a letter is in, however it is cut.
fn passage(conversation: &Conversation, under: At) -> Option<(At, At)> {
    let blocks = conversation.messages().get(under.message)?.blocks();
    let own = &blocks[under.block];
    let (mut start, mut end) = (under.start(), under.start());
    if let Kind::Code { .. } = own.kind {
        let pieces = conversation.pieces(under)?;
        let head = &blocks[pieces.start];
        (start.block, start.text) = (pieces.start, usize::from(head.marker.is_some()));
        end.block = pieces.end - 1;
        end.text = blocks[end.block].count().checked_sub(1)?;
    } else {
        while let Some((at, _)) = beside(conversation, start, false) {
            start = at.start();
        }
        while let Some((at, _)) = beside(conversation, end, true) {
            end = at;
        }
    }
    end.offset = conversation.text(end)?.as_str().len();
    Some((start, end))
}
