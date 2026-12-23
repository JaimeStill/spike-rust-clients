//! Messages one after another, and the places in them.

use crate::{Change, Citations, Document, Form, Kind, Place, Text, Title, separator};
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
    /// What the work took on the way, such as a call of a tool.
    Step,
    /// Nobody: a text that is read by itself, such as a file's.
    Nobody,
}

impl Speaker {
    /// How its text is read, where nothing else says it.
    fn form(self) -> Form {
        if self == Self::Answer {
            Form::Markdown
        } else {
            Form::Plain
        }
    }
}

/// All that a message says.
#[derive(Clone, Debug)]
pub struct Content<'a> {
    /// Who says it.
    pub speaker: Speaker,
    /// What stands above it.
    pub title: Option<&'a Title>,
    /// Its text, and how it is read.
    pub text: (Form, &'a str),
    /// Where the handles it cites lead.
    pub citations: &'a Citations,
}

/// Something said.
pub struct Message {
    /// What names it, wherever it stands: what a person opened, selected, or is at goes with it.
    pub key: u64,
    /// Who said it.
    pub speaker: Speaker,
    document: Arc<Document>,
    /// Whether a person opened it, where its title folds it.
    is_open: bool,
}

impl Message {
    /// The blocks that show: its title alone, where that folds it.
    pub fn blocks(&self) -> &[crate::Block] {
        let all = self.document.blocks();
        if self.is_open() == Some(false) {
            &all[..1]
        } else {
            all
        }
    }

    /// The part of a change that shows.
    fn shown(&self, change: Change) -> Change {
        let shown = self.blocks().len();
        let is_folded = self.is_open() == Some(false);
        Change {
            from: change.from.min(shown),
            kept: if is_folded { 0 } else { change.kept },
        }
    }

    /// What stands above it.
    pub fn title(&self) -> Option<&Title> {
        match &self.document.blocks().first()?.kind {
            crate::Kind::Title(title) => Some(title),
            _ => None,
        }
    }

    /// Whether it is open, where its title folds it.
    pub fn is_open(&self) -> Option<bool> {
        self.title()?.folds.then_some(self.is_open)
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

impl Spot {
    pub(crate) fn message(self) -> usize {
        self.message
    }

    /// The same place, where this many messages went from there on and as many others came. Nothing, where its own went.
    pub(crate) fn moved(self, at: usize, gone: usize, came: usize) -> Option<Self> {
        let message = if self.message < at {
            self.message
        } else {
            (self.message - at).checked_sub(gone)? + at + came
        };
        Some(Self { message, ..self })
    }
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
    /// Where the rest of them is, where its block is cut within it: the start of each part, and its end.
    pub rest: Vec<(At, usize)>,
    /// Its words, all of them.
    pub words: String,
    /// What it leads to.
    pub target: Arc<str>,
    /// What the app says it leads to, where it is one of its citations.
    pub about: Option<Arc<str>>,
    /// Where it stands in its message's source, which tells it from the message's other links and
    /// stays the same as the message grows.
    pub source: usize,
}

impl Conversation {
    /// Starts a message at the end, whose key is its number, and returns that.
    pub fn add(&mut self, speaker: Speaker) -> usize {
        let at = self.messages.len();
        self.insert(at, at as u64, speaker);
        at
    }

    /// Puts a message that says nothing yet before the one of this number, or at the end.
    ///
    /// # Panics
    ///
    /// If there are fewer messages than that.
    pub fn insert(&mut self, at: usize, key: u64, speaker: Speaker) {
        let message = Message {
            key,
            speaker,
            document: Arc::default(),
            is_open: false,
        };
        self.messages.insert(at, message);
    }

    /// Adds text to a message. Returns which of its blocks changed.
    ///
    /// # Panics
    ///
    /// If there is no such message.
    pub fn push(&mut self, message: usize, text: &str) -> Change {
        let message = &mut self.messages[message];
        let document = Arc::make_mut(&mut message.document);
        if document.source().is_empty() {
            document.set(message.speaker.form(), "", &Citations::default());
        }
        let change = document.push(text);
        message.shown(change)
    }

    /// Whether what a message is to say only adds to its text.
    pub fn is_grown_by(&self, message: usize, content: &Content<'_>) -> bool {
        let (form, text) = content.text;
        let message = self.messages.get(message);
        message.is_some_and(|it| it.document.is_grown_by(form, text))
    }

    /// Makes a message say this. Returns which of its blocks changed.
    /// Text that only adds to what it said costs what is new, and it stays open or folded as it was.
    ///
    /// # Panics
    ///
    /// If there is no such message.
    pub fn set(&mut self, message: usize, content: &Content<'_>) -> Change {
        let message = &mut self.messages[message];
        let before = message.document.blocks().len();
        let had_title = message.title().is_some();
        let document = Arc::make_mut(&mut message.document);
        let mut change = document.set(content.text.0, content.text.1, content.citations);
        let is_other = std::mem::replace(&mut message.speaker, content.speaker) != content.speaker;
        if Arc::make_mut(&mut message.document).entitle(content.title) || is_other {
            if change.from >= before {
                // Its text is what it was, beneath another title.
                change.kept = before - usize::from(had_title);
            }
            change.from = 0;
        }
        message.shown(change)
    }

    /// Makes a message say what was read elsewhere, as it is. Returns which of its blocks changed: those from the first that
    /// differs on.
    ///
    /// # Panics
    ///
    /// If there is no such message.
    pub fn show(&mut self, message: usize, document: Arc<Document>) -> Change {
        let message = &mut self.messages[message];
        let both = message.document.blocks().iter().zip(document.blocks());
        let from = both.take_while(|(old, new)| old == new).count();
        message.document = document;
        message.shown(Change { from, kept: 0 })
    }

    /// Opens a message that its title folds, or folds it. Returns whether it is one.
    pub fn fold(&mut self, message: usize) -> bool {
        let message = self.messages.get_mut(message);
        let Some(message) = message.filter(|it| it.is_open().is_some()) else {
            return false;
        };
        message.is_open = !message.is_open;
        true
    }

    /// Takes messages away.
    ///
    /// # Panics
    ///
    /// If there are none of these numbers.
    pub fn remove(&mut self, messages: Range<usize>) {
        self.messages.drain(messages);
    }

    /// The number of the message with this key.
    pub fn number_of(&self, key: u64) -> Option<usize> {
        self.messages.iter().position(|it| it.key == key)
    }

    /// Every message.
    pub fn messages(&self) -> &[Message] {
        &self.messages
    }

    /// The links in a message that start in a block or after it.
    pub fn links(&self, message: usize, from: usize) -> Vec<Reference> {
        let mut links: Vec<Reference> = Vec::new();
        let blocks = self.messages[message].blocks().iter().enumerate();
        for (block, content) in blocks.skip(from) {
            for (index, text) in content.texts().enumerate() {
                for (range, look) in text.spans() {
                    let Some(link) = &look.link else {
                        continue;
                    };
                    let at = At {
                        message,
                        block,
                        text: index,
                        offset: range.start,
                    };
                    let is_rest = link.cut.as_ref().is_some_and(|it| it.is_rest);
                    match links.last_mut() {
                        Some(last) if last.source == link.source => {
                            let (own, end) = match last.rest.last_mut() {
                                Some((at, end)) => (*at, end),
                                None => (last.at, &mut last.end),
                            };
                            if own.start() == at.start() {
                                *end = range.end;
                            } else {
                                last.rest.push((at, range.end));
                            }
                            if link.cut.is_none() {
                                last.words.push_str(&text.as_str()[range.clone()]);
                            }
                        }
                        // It is the last link of a block before.
                        _ if is_rest => {}
                        _ => links.push(Reference {
                            at,
                            end: range.end,
                            rest: Vec::new(),
                            words: link.words(&text.as_str()[range.clone()]).to_owned(),
                            target: link.target.clone(),
                            about: link.about.clone(),
                            source: link.source,
                        }),
                    }
                }
            }
        }
        links
    }

    /// The pieces of the block that a place is in, among the blocks of its message.
    pub fn pieces(&self, at: At) -> Option<Range<usize>> {
        let message = self.messages.get(at.message)?;
        (at.block < message.blocks().len()).then(|| message.document.pieces(at.block))
    }

    /// How many rows the table has that a place is in, in all of its pieces.
    pub fn rows(&self, at: At) -> Option<usize> {
        let last = self.pieces(at)?.end - 1;
        match &self.messages[at.message].blocks()[last].kind {
            Kind::Table { rows, above, .. } => Some(above + rows.len()),
            _ => None,
        }
    }

    /// The text a place is in.
    pub fn text(&self, at: At) -> Option<&Text> {
        let blocks = self.messages.get(at.message)?.blocks();
        blocks.get(at.block)?.text(at.text)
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
                if text < content.count() {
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
                if let Some(last) = blocks[block].count().checked_sub(1) {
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
