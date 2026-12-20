//! Messages one after another, and the places in them.

use crate::{Document, Place, Text, separator};
use std::ops::Range;
use std::sync::Arc;

/// Who a message is from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Speaker {
    /// The person. Their text stays as they typed it.
    Person,
    /// The answer, in Markdown.
    Answer,
    /// The reason there is no answer.
    Refusal,
}

/// Something said.
pub struct Message {
    /// Who said it.
    pub speaker: Speaker,
    document: Document,
}

impl Message {
    /// Its blocks so far.
    pub fn blocks(&self) -> &[crate::Block] {
        self.document.blocks()
    }
}

/// Messages, oldest first. The last may still be growing, and so may any other.
#[derive(Default)]
pub struct Conversation {
    messages: Vec<Message>,
}

/// A place between two letters that holds while messages grow. Spots compare in reading order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Spot {
    message: usize,
    place: Place,
}

/// A place as it stands now. Ats compare in reading order, and one is good until a message grows.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct At {
    /// The message, counted from 0.
    pub message: usize,
    /// The block in it.
    pub block: usize,
    /// The text in the block, as [`crate::Block::texts`] counts.
    pub text: usize,
    /// The byte in the text.
    pub offset: usize,
}

impl At {
    /// The start of the same text.
    pub fn start(self) -> Self {
        Self { offset: 0, ..self }
    }
}

/// A link as it stands now.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reference {
    /// Where its words start.
    pub at: At,
    /// Where they end, in the same text.
    pub end: usize,
    /// Its words.
    pub words: String,
    /// What it leads to.
    pub target: Arc<str>,
    /// Where it stands in its message's source, which tells it from the message's other links and
    /// stays the same as the message grows.
    pub source: usize,
}

impl Conversation {
    /// Starts a message, and returns its number.
    pub fn add(&mut self, speaker: Speaker) -> usize {
        self.messages.push(Message {
            speaker,
            document: Document::default(),
        });
        self.messages.len() - 1
    }

    /// Adds text to a message. Returns the first of its blocks that changed.
    ///
    /// # Panics
    ///
    /// If there is no such message.
    pub fn push(&mut self, message: usize, text: &str) -> usize {
        let message = &mut self.messages[message];
        if message.speaker == Speaker::Answer {
            return message.document.push(text);
        }
        let whole = message.document.source().to_owned() + text;
        message.document = Document::plain(&whole);
        0
    }

    /// Every message.
    pub fn messages(&self) -> &[Message] {
        &self.messages
    }

    /// The links in a message, from a block on.
    pub fn links(&self, message: usize, from: usize) -> Vec<Reference> {
        let mut links: Vec<Reference> = Vec::new();
        let blocks = self.messages[message].blocks().iter().enumerate();
        for (block, content) in blocks.skip(from) {
            for (index, text) in content.texts().enumerate() {
                for (range, look) in text.spans() {
                    let Some(link) = &look.link else {
                        continue;
                    };
                    let words = &text.as_str()[range.clone()];
                    match links.last_mut() {
                        Some(last) if last.source == link.source => {
                            last.words.push_str(words);
                            last.end = range.end;
                        }
                        _ => links.push(Reference {
                            at: At {
                                message,
                                block,
                                text: index,
                                offset: range.start,
                            },
                            end: range.end,
                            words: words.to_owned(),
                            target: link.target.clone(),
                            source: link.source,
                        }),
                    }
                }
            }
        }
        links
    }

    /// The text a place is in.
    pub fn text(&self, at: At) -> Option<&Text> {
        let blocks = self.messages.get(at.message)?.blocks();
        blocks.get(at.block)?.texts().nth(at.text)
    }

    /// The spot at a place.
    pub fn spot(&self, at: At) -> Option<Spot> {
        Some(Spot {
            message: at.message,
            place: self.text(at)?.place(at.offset),
        })
    }

    /// Where a spot stands now.
    pub fn find(&self, spot: Spot) -> Option<At> {
        let blocks = self.messages.get(spot.message)?.blocks();
        let after = blocks.partition_point(|block| block.source <= spot.place.source());
        let has_text = |block: &usize| blocks[*block].texts().next().is_some();
        let before = (0..after).rev().find(has_text);
        let block = before.or_else(|| (after..blocks.len()).find(has_text))?;
        let (text, found) = blocks[block]
            .texts()
            .enumerate()
            .take_while(|(index, text)| *index == 0 || text.place(0) <= spot.place)
            .last()?;
        Some(At {
            message: spot.message,
            block,
            text,
            offset: found.offset(spot.place),
        })
    }

    /// The start of the first text after the one a place is in.
    fn next(&self, at: At) -> Option<At> {
        let mut text = at.text + 1;
        let mut first = at.block;
        for (message, said) in self.messages.iter().enumerate().skip(at.message) {
            let blocks = said.blocks().iter().enumerate();
            for (block, content) in blocks.skip(first) {
                if content.texts().nth(text).is_some() {
                    return Some(At {
                        message,
                        block,
                        text,
                        offset: 0,
                    });
                }
                text = 0;
            }
            (first, text) = (0, 0);
        }
        None
    }

    /// The end of the last text before the one a place is in.
    fn previous(&self, at: At) -> Option<At> {
        if at.text > 0 {
            let text = At {
                text: at.text - 1,
                ..at
            };
            return self.end_of(text);
        }
        for message in (0..=at.message).rev() {
            let blocks = self.messages[message].blocks();
            let before = if message == at.message {
                at.block
            } else {
                blocks.len()
            };
            for block in (0..before).rev() {
                if let Some(last) = blocks[block].texts().count().checked_sub(1) {
                    return self.end_of(At {
                        message,
                        block,
                        text: last,
                        offset: 0,
                    });
                }
            }
        }
        None
    }

    fn end_of(&self, at: At) -> Option<At> {
        let offset = self.text(at)?.as_str().len();
        Some(At { offset, ..at })
    }

    /// The start of the first text, and the end of the last.
    pub fn ends(&self) -> Option<(At, At)> {
        let start = At {
            message: 0,
            block: 0,
            text: 0,
            offset: 0,
        };
        let first = self.text(start).map(|_| start);
        let past = At {
            message: self.messages.len().checked_sub(1)?,
            block: self.messages.last()?.blocks().len(),
            ..start
        };
        Some((first.or_else(|| self.next(start))?, self.previous(past)?))
    }

    /// The same stretch without an end in which nothing is selected, so that it starts right before
    /// its first letter and ends right after its last. Nothing, where no letter is selected.
    pub fn tight(&self, (mut start, mut end): (At, At)) -> Option<(At, At)> {
        while start < end && start.offset == self.text(start)?.as_str().len() {
            start = self.next(start)?;
        }
        while start < end && end.offset == 0 {
            end = self.previous(end)?;
        }
        (start < end).then_some((start, end))
    }

    /// The part of one text that lies in a stretch.
    pub fn part(&self, (start, end): (At, At), text: At) -> Option<Range<usize>> {
        let text = text.start();
        if text < start.start() || text > end.start() {
            return None;
        }
        let from = if text == start.start() {
            start.offset
        } else {
            0
        };
        let to = if text == end.start() {
            end.offset
        } else {
            self.text(text)?.as_str().len()
        };
        Some(from..to)
    }

    /// The letters of a stretch as plain text. Lines, cells, and blocks stay apart, and a line that
    /// was only broken to fit doesn't.
    pub fn copy(&self, (start, end): (At, At)) -> String {
        let mut copied = String::new();
        let mut at = start.start();
        loop {
            if let (Some(text), Some(part)) = (self.text(at), self.part((start, end), at)) {
                copied += &text.as_str()[part];
            }
            let Some(next) = self.next(at).filter(|next| *next <= end) else {
                return copied;
            };
            copied += &if next.message == at.message {
                separator(&self.messages[next.message].blocks()[next.block], next.text)
            } else {
                "\n\n".to_owned()
            };
            at = next;
        }
    }
}
