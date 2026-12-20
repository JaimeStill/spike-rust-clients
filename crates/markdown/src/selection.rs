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

    /// Whether it's a plain click, which selected nothing.
    pub fn is_click(&self) -> bool {
        self.still
    }

    /// Where it starts now, also where nothing is selected.
    pub fn place(&self, conversation: &Conversation) -> Option<At> {
        conversation.find(self.anchor.0.min(self.focus.0))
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
