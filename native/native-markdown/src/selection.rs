//! What is selected, by a pointer that is pressed in one place and let go in another.

use crate::{At, Conversation, Kind, Spot};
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
        Grain::Word => {
            let letters = conversation.text(under)?.as_str();
            let mut words = letters.split_word_bound_indices();
            let found = words.rfind(|(start, _)| *start <= under.offset);
            let (start, word) = found.unwrap_or_default();
            let end = start + word.len();
            (
                At {
                    offset: start,
                    ..under
                },
                At {
                    offset: end,
                    ..under
                },
            )
        }
        Grain::Passage => {
            let block = &conversation.messages().get(under.message)?.blocks()[under.block];
            let (first, last) = match &block.kind {
                Kind::Code { lines, .. } => {
                    let marked = usize::from(block.marker.is_some());
                    (marked, marked + lines.len().saturating_sub(1))
                }
                _ => (under.text, under.text),
            };
            let last = At {
                text: last,
                ..under
            };
            let end = conversation.text(last)?.as_str().len();
            let first = At {
                text: first,
                offset: 0,
                ..under
            };
            (
                first,
                At {
                    offset: end,
                    ..last
                },
            )
        }
    };
    Some((conversation.spot(start)?, conversation.spot(end)?))
}
