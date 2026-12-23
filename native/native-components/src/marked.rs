//! A text with parts of it marked, as HTML's `mark` does: where a search's words stand in it.

use native_toolkit::{Color, Job, Laid, Line, Rect, Style};
use std::ops::Range;

/// A text, and which parts of it are marked, in bytes. A tool is told the text alone.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Marked {
    text: String,
    marks: Vec<Range<usize>>,
}

impl Marked {
    /// This text with these parts marked, in order, none within another.
    pub fn new(text: impl Into<String>, marks: Vec<Range<usize>>) -> Self {
        let text = text.into();
        Self { text, marks }
    }

    /// The text.
    pub fn text(&self) -> &str {
        &self.text
    }

    /// The text to lay out, what is marked in the color `ink`, since a quiet one is too faint on what lies behind it.
    pub(crate) fn job(&self, style: &Style, ink: Color) -> Job {
        let mut job = Job::new("", style.clone());
        let mut from = 0;
        for mark in &self.marks {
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
    pub(crate) fn boxes(&self, laid: &Laid) -> Vec<Rect> {
        let on_each = self.marks.iter().flat_map(|mark| {
            // A text with no marks has no need of its lines, which take work to find.
            let lines = laid.lines().iter();
            lines.filter_map(move |line| {
                let (left, right) = spread(line, mark)?;
                Some(Rect::new(left, line.top, right, line.bottom))
            })
        });
        on_each.collect()
    }
}

impl From<String> for Marked {
    fn from(text: String) -> Self {
        Self::new(text, Vec::new())
    }
}

/// From where to where the letters of `range` that are on this line go, if any are.
pub(crate) fn spread(line: &Line, range: &Range<usize>) -> Option<(f32, f32)> {
    let (first, last) = (line.stops.first()?, line.stops.last()?);
    let (from, to) = (range.start.max(first.0), range.end.min(last.0));
    let across = |offset: usize| {
        let after = line.stops.partition_point(|stop| stop.0 < offset);
        line.stops.get(after).unwrap_or(last).1
    };
    (from < to).then(|| (across(from), across(to)))
}
