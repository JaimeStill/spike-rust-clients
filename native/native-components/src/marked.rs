//! A text with parts of it marked, as HTML's `mark` does: where a search's words stand in it.

use native_surface::{Color, Job, Laid, Rect, Style};
use std::ops::Range;
use unicode_segmentation::GraphemeCursor;

/// A text, and which parts of it are marked, in bytes. A tool is told the text alone.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Marked {
    text: String,
    marks: Vec<Range<usize>>,
    /// The parts that are told from the quieter words around them by their color alone, which no mark lies over.
    values: Vec<Range<usize>>,
}

impl Marked {
    /// This text with these parts marked, each of whole letters as a person sees them: one that ends between a letter and
    /// the accent that follows it has the accent too. They are kept in order and none over another: of two that meet, the
    /// one that starts first is.
    pub fn new(text: impl Into<String>, mut marks: Vec<Range<usize>>) -> Self {
        let text = text.into();
        for mark in &mut marks {
            *mark = whole(&text, mark);
        }
        marks.sort_by_key(|mark| mark.start);
        let mut end = 0;
        marks.retain(|mark| {
            let is_apart = mark.start >= end && !mark.is_empty();
            if is_apart {
                end = mark.end;
            }
            is_apart
        });
        Self {
            text,
            marks,
            values: Vec::new(),
        }
    }

    /// Adds this to its end, as what the words before it are about: it isn't as quiet as they are.
    #[must_use]
    pub fn with_value(mut self, value: &str) -> Self {
        let from = self.text.len();
        self.text.push_str(value);
        self.values.push(from..self.text.len());
        self
    }

    /// These, one after another, with what `between` says before each but the first, by its index.
    pub fn joined(parts: &[Self], between: impl Fn(usize) -> &'static str) -> Self {
        let mut all = Self::default();
        for (index, part) in parts.iter().enumerate() {
            if index > 0 {
                all.text.push_str(between(index));
            }
            let from = all.text.len();
            let moved = |it: &Range<usize>| it.start + from..it.end + from;
            all.marks.extend(part.marks.iter().map(moved));
            all.values.extend(part.values.iter().map(moved));
            all.text.push_str(&part.text);
        }
        all
    }

    /// The text.
    pub fn text(&self) -> &str {
        &self.text
    }

    /// The text to lay out, what is marked in the color `ink`, since a quiet one is too faint on what lies behind it, and so is a
    /// [value](Self::with_value).
    pub fn job(&self, style: &Style, ink: Color) -> Job {
        let mut job = Job::new("", style.clone());
        let mut from = 0;
        let mut parts: Vec<_> = self.marks.iter().chain(&self.values).collect();
        parts.sort_by_key(|it| it.start);
        for mark in parts {
            if mark.start < from {
                // It is within the one before.
                continue;
            }
            let before = self.text.get(from..mark.start).unwrap_or_default();
            job.push(before, style.clone());
            let color = Style {
                color: ink,
                ..style.clone()
            };
            job.push(self.text.get(mark.clone()).unwrap_or_default(), color);
            from = mark.end;
        }
        job.push(self.text.get(from..).unwrap_or_default(), style.clone());
        job
    }

    /// The boxes behind the marks, from the corner of the text as it was `laid` out: one for each line that a mark is on.
    pub fn boxes(&self, laid: &Laid) -> Vec<Rect> {
        let on_each = self.marks.iter().flat_map(|mark| {
            // A text with no marks has no need of its lines, which take work to find.
            let lines = laid.lines().iter();
            lines.filter_map(move |line| {
                let (left, right) = line.spread(mark)?;
                Some(Rect::new(left, line.top, right, line.bottom))
            })
        });
        on_each.collect()
    }
}

/// The same part of a text, from the start of its first letter to the end of its last: a letter is an extended grapheme
/// cluster (UAX #29), which is drawn as one.
fn whole(text: &str, part: &Range<usize>) -> Range<usize> {
    if part.is_empty() {
        return part.clone();
    }
    let end = text.ceil_char_boundary(part.end);
    // A cursor that has the whole text always answers.
    let after = |at| {
        let mut cursor = GraphemeCursor::new(at, text.len(), true);
        cursor.next_boundary(text, 0).ok().flatten()
    };
    let end = if letter_at(text, end) == end {
        end
    } else {
        after(end).unwrap_or(text.len())
    };
    letter_at(text, part.start)..end
}

/// Where the letter starts that this offset is in, or the offset itself where that is between two.
fn letter_at(text: &str, offset: usize) -> usize {
    let at = text.floor_char_boundary(offset);
    // A cursor that has the whole text always answers.
    let mut cursor = GraphemeCursor::new(at, text.len(), true);
    if cursor.is_boundary(text, 0).unwrap_or(true) {
        return at;
    }
    cursor.prev_boundary(text, 0).ok().flatten().unwrap_or(0)
}

impl From<String> for Marked {
    fn from(text: String) -> Self {
        Self::new(text, Vec::new())
    }
}

impl From<&str> for Marked {
    fn from(text: &str) -> Self {
        Self::from(text.to_owned())
    }
}
