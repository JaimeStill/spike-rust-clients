//! The messages of a conversation: where each letter is, and what is selected.

use super::shaped::{Shaped, separator, space_above};
use super::{Link, Speaker};
use crate::Kit;
use own_markdown::{Document, Highlighter, Place, Text};
use own_tree::widget::{Point, Rect};
use std::ops::Range;

/// Around what the person wrote, inside its card.
pub const CARD: f64 = 12.0;
const BETWEEN: f64 = 24.0;

/// A place between two letters that holds while messages grow. Spots compare in reading order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Spot {
    message: usize,
    place: Place,
}

/// A place as it stands now: the message, its block, the block's text, and the offset in it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Found {
    pub message: usize,
    pub block: usize,
    pub text: usize,
    pub offset: usize,
}

/// Something said, laid out.
pub struct Message {
    pub speaker: Speaker,
    pub document: Document,
    pub blocks: Vec<Shaped>,
    /// Where each block starts, from the message's top.
    pub tops: Vec<f64>,
    pub top: f64,
    pub height: f64,
}

/// A link as it stands now.
pub struct Reference {
    pub link: Link,
    pub block: usize,
    /// Its rectangles, from the message's top left corner.
    pub rects: Vec<Rect>,
}

/// All of them, in a column of one width.
pub struct Messages {
    kit: Kit,
    highlighter: Highlighter,
    pub all: Vec<Message>,
    pub width: f64,
}

impl Message {
    fn inset(&self) -> f64 {
        if self.speaker == Speaker::Person {
            CARD
        } else {
            0.0
        }
    }

    /// Where a block's top left corner is, from the message's.
    pub fn origin(&self, block: usize) -> Point {
        Point::new(self.inset(), self.tops[block])
    }

    fn wrap(&mut self, width: f64, from: usize) {
        let inset = self.inset();
        self.tops.truncate(from);
        let mut y = match from.checked_sub(1) {
            Some(last) => self.tops[last] + self.blocks[last].height,
            None => inset,
        };
        for (index, block) in self.document.blocks().iter().enumerate().skip(from) {
            self.blocks[index].wrap(block, width - 2.0 * inset);
            if index > 0 {
                y += space_above(block);
            }
            self.tops.push(y);
            y += self.blocks[index].height;
        }
        self.height = y + inset;
    }

    /// The links from a block on.
    pub fn links(&self, from: usize) -> Vec<Reference> {
        let mut links: Vec<Reference> = Vec::new();
        for (index, block) in self.document.blocks().iter().enumerate().skip(from) {
            for (laid, text) in self.blocks[index].texts.iter().zip(block.texts()) {
                let offset = self.origin(index).to_vec2() + laid.origin.to_vec2();
                for (range, look) in text.spans() {
                    let Some(link) = &look.link else {
                        continue;
                    };
                    let rects = laid.paragraph.highlight(range.clone());
                    let rects = rects.into_iter().map(|rect| rect + offset);
                    let words = &text.as_str()[range.clone()];
                    match links.last_mut() {
                        Some(last) if last.link.source == link.source => {
                            last.link.text.push_str(words);
                            last.rects.extend(rects);
                        }
                        _ => links.push(Reference {
                            link: Link {
                                text: words.to_owned(),
                                target: link.target.to_string(),
                                source: link.source,
                            },
                            block: index,
                            rects: rects.collect(),
                        }),
                    }
                }
            }
        }
        links
    }
}

impl Messages {
    pub fn new(kit: &Kit) -> Self {
        Self {
            kit: kit.clone(),
            highlighter: Highlighter::default(),
            all: Vec::new(),
            width: 0.0,
        }
    }

    /// Starts a message.
    pub fn add(&mut self, speaker: Speaker) {
        self.all.push(Message {
            speaker,
            document: Document::default(),
            blocks: Vec::new(),
            tops: Vec::new(),
            top: self.height() + if self.all.is_empty() { 0.0 } else { BETWEEN },
            height: 0.0,
        });
    }

    /// Adds text to a message: Markdown where the answer is, and as it stands elsewhere. Returns the
    /// first block that changed.
    pub fn push(&mut self, message: usize, text: &str) -> usize {
        let entry = &mut self.all[message];
        let (from, old) = match entry.speaker {
            Speaker::Answer => entry.document.push(&self.highlighter, text),
            Speaker::Person | Speaker::Refusal => {
                let text = entry.document.source().to_owned() + text;
                entry.document = Document::plain(&text);
                (0, Vec::new())
            }
        };
        let shaped = entry.blocks.split_off(from);
        let mut earlier = old.into_iter().zip(shaped);
        let mut fonts = self.kit.fonts();
        let refusal = entry.speaker == Speaker::Refusal;
        for block in &entry.document.blocks()[from..] {
            let shaped = Shaped::new(&mut fonts, block, refusal, earlier.next());
            entry.blocks.push(shaped);
        }
        drop(fonts);
        entry.wrap(self.width, from);
        self.stack(message);
        from
    }

    /// Breaks every line for a width.
    pub fn wrap(&mut self, width: f64) {
        if self.width != width {
            self.width = width;
            for message in &mut self.all {
                message.wrap(width, 0);
            }
            self.stack(0);
        }
    }

    /// Puts each message under the one before it.
    fn stack(&mut self, from: usize) {
        for index in from.max(1)..self.all.len() {
            let above = &self.all[index - 1];
            self.all[index].top = above.top + above.height + BETWEEN;
        }
    }

    pub fn height(&self) -> f64 {
        self.all.last().map_or(0.0, |last| last.top + last.height)
    }

    /// The messages and blocks within a stretch down the column.
    pub fn visible(&self, top: f64, bottom: f64) -> impl Iterator<Item = (usize, usize)> + '_ {
        let first = self
            .all
            .partition_point(|message| message.top + message.height < top);
        let messages = self.all.iter().enumerate().skip(first);
        messages
            .take_while(move |(_, message)| message.top < bottom)
            .flat_map(move |(index, message)| {
                let y = top - message.top;
                let bottom = bottom - message.top;
                let first = message.tops.partition_point(|start| *start < y);
                let blocks = first.saturating_sub(1)..message.blocks.len();
                blocks
                    .take_while(move |block| message.tops[*block] < bottom)
                    .map(move |block| (index, block))
            })
    }

    /// Every text, in reading order.
    fn texts(
        &self,
        messages: Range<usize>,
    ) -> impl DoubleEndedIterator<Item = (usize, usize, usize)> + '_ {
        messages.flat_map(move |message| {
            let blocks = self.all[message].blocks.iter().enumerate();
            blocks.flat_map(move |(block, shaped)| {
                (0..shaped.texts.len()).map(move |text| (message, block, text))
            })
        })
    }

    fn text(&self, message: usize, block: usize, text: usize) -> Option<&Text> {
        self.all[message].document.blocks()[block].texts().nth(text)
    }

    fn spot(&self, found: Found) -> Option<Spot> {
        let text = self.text(found.message, found.block, found.text)?;
        Some(Spot {
            message: found.message,
            place: text.place(found.offset),
        })
    }

    /// The very start and the very end.
    pub fn ends(&self) -> Option<(Spot, Spot)> {
        let mut texts = self.texts(0..self.all.len());
        let (message, block, text) = texts.next()?;
        let first = Found {
            message,
            block,
            text,
            offset: 0,
        };
        let (message, block, text) = self.texts(0..self.all.len()).next_back()?;
        let last = Found {
            message,
            block,
            text,
            offset: self.text(message, block, text)?.as_str().len(),
        };
        Some((self.spot(first)?, self.spot(last)?))
    }

    /// The nearest place to a point of the column: a letter's edge, the word there, or the whole
    /// text, by the number of presses. Above and below everything, it is the start or the end.
    pub fn around(&self, point: Point, presses: u8) -> Option<(Spot, Spot)> {
        let (start, end) = self.ends()?;
        if point.y < 0.0 {
            return Some((start, start));
        }
        if point.y >= self.height() {
            return Some((end, end));
        }
        let away = |top: f64, height: f64, y: f64| (top - y).max(y - top - height).max(0.0);
        let (index, message) = self
            .all
            .iter()
            .enumerate()
            .filter(|(_, message)| message.blocks.iter().any(|block| !block.texts.is_empty()))
            .min_by(|(_, a), (_, b)| {
                let a = away(a.top, a.height, point.y);
                a.total_cmp(&away(b.top, b.height, point.y))
            })?;
        let y = point.y - message.top;
        let (block, shaped) = message
            .blocks
            .iter()
            .enumerate()
            .filter(|(_, block)| !block.texts.is_empty())
            .min_by(|(a, first), (b, second)| {
                let a = away(message.tops[*a], first.height, y);
                a.total_cmp(&away(message.tops[*b], second.height, y))
            })?;
        let local = Point::new(point.x, y) - message.origin(block).to_vec2();
        let text = shaped.text_at(local)?;
        let laid = &shaped.texts[text];
        let local = local - laid.origin.to_vec2();
        let range = match presses {
            0 | 1 => {
                let offset = laid.paragraph.offset_at(local);
                offset..offset
            }
            2 => laid.paragraph.word_at(local),
            _ => 0..self.text(index, block, text)?.as_str().len(),
        };
        let spot = |offset| {
            self.spot(Found {
                message: index,
                block,
                text,
                offset,
            })
        };
        Some((spot(range.start)?, spot(range.end)?))
    }

    /// Where a spot stands now.
    pub fn find(&self, spot: Spot) -> Option<Found> {
        let message = self.all.get(spot.message)?;
        let starts = |block: &Shaped| block.start.is_none_or(|start| start <= spot.place);
        let after = message.blocks.partition_point(starts);
        let block = (0..after)
            .rev()
            .find(|block| message.blocks[*block].start.is_some())
            .or_else(|| (after..message.blocks.len()).next())?;
        let texts = message.document.blocks()[block].texts().enumerate();
        let (text, found) = texts
            .take_while(|(index, text)| *index == 0 || text.place(0) <= spot.place)
            .last()?;
        Some(Found {
            message: spot.message,
            block,
            text,
            offset: found.offset(spot.place),
        })
    }

    /// The selected part of one text, for a selection between two places.
    pub fn part(
        &self,
        (start, end): (Found, Found),
        (message, block, text): (usize, usize, usize),
    ) -> Option<Range<usize>> {
        let at = (message, block, text);
        let key = |found: Found| (found.message, found.block, found.text);
        if at < key(start) || at > key(end) {
            return None;
        }
        let length = self.text(message, block, text)?.as_str().len();
        let from = if at == key(start) { start.offset } else { 0 };
        let to = if at == key(end) { end.offset } else { length };
        Some(from..to)
    }

    /// The selected letters as plain text.
    pub fn copy(&self, between: (Found, Found)) -> String {
        let mut copied = String::new();
        // What separates one text from the next counts only once there is more to copy, so that a
        // selection that ends where a text starts doesn't take in the gap before it.
        let mut gap = String::new();
        for at in self.texts(between.0.message..between.1.message + 1) {
            let Some(range) = self.part(between, at) else {
                continue;
            };
            let (message, block, text) = at;
            let blocks = self.all[message].document.blocks();
            if !copied.is_empty() {
                gap += &if (block, text) == (0, 0) {
                    "\n\n".to_owned()
                } else {
                    separator(&blocks[block], text)
                };
            }
            let Some(text) = blocks[block].texts().nth(text) else {
                continue;
            };
            if !range.is_empty() {
                copied += &std::mem::take(&mut gap);
                copied += &text.as_str()[range];
            }
        }
        copied
    }
}
