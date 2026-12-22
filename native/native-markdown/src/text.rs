//! Styled text that knows its place in the source.

use crate::{Citations, Cited};
use std::ops::Range;
use std::sync::Arc;

/// How letters are marked.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Look {
    /// Strong, shown bold.
    pub strong: bool,
    /// Emphasis, shown leaning.
    pub emphasis: bool,
    /// Struck through.
    pub strike: bool,
    /// Code among other text.
    pub code: bool,
    /// The link they belong to.
    pub link: Option<Link>,
}

/// A link, told from others by where it stands.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Link {
    /// What it leads to.
    pub target: Arc<str>,
    /// What the app says it leads to, where it is one of its citations.
    pub about: Option<Arc<str>>,
    /// Where it starts in the source.
    pub source: usize,
}

/// A place in a document between two letters, which stays the same as the document grows. Places
/// compare in reading order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Place {
    source: usize,
    inside: usize,
}

impl Place {
    pub(crate) fn source(self) -> usize {
        self.source
    }
}

/// A stretch of text that comes from one stretch of the source.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Run {
    text: usize,
    source: usize,
    /// Whether each byte of the text is the source's own, as it isn't for a bullet or an entity.
    exact: bool,
}

/// Text in one or more looks.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Text {
    text: String,
    spans: Vec<(Range<usize>, Look)>,
    runs: Vec<Run>,
}

impl Text {
    /// Nothing yet, at a place in the source.
    pub(crate) fn at(source: usize) -> Self {
        Self {
            text: String::new(),
            spans: Vec::new(),
            runs: vec![Run {
                text: 0,
                source,
                exact: true,
            }],
        }
    }

    /// Where it starts in the source.
    pub(crate) fn start(&self) -> usize {
        self.runs[0].source
    }

    /// Adds letters that stand at `source`.
    pub(crate) fn push(&mut self, text: &str, source: usize, exact: bool, look: &Look) {
        let start = self.text.len();
        self.text.push_str(text);
        let run = Run {
            text: start,
            source,
            exact,
        };
        match self.runs.last_mut() {
            Some(last) if last.text == start => *last = run,
            Some(last) if last.exact && exact && last.source + (start - last.text) == source => {}
            _ => self.runs.push(run),
        }
        self.mark(start..self.text.len(), look);
    }

    pub(crate) fn mark(&mut self, range: Range<usize>, look: &Look) {
        if range.is_empty() || *look == Look::default() {
            return;
        }
        match self.spans.last_mut() {
            Some((last, same)) if last.end == range.start && same == look => last.end = range.end,
            _ => self.spans.push((range, look.clone())),
        }
    }

    /// Makes a link of each handle it cites in brackets, as `[h1]` or `[h1, h2]`, whose place is known. Its letters stay
    /// as they are, and so do code and what is a link already.
    pub(crate) fn cite(&mut self, citations: &Citations) {
        if citations.is_empty() {
            return;
        }
        let mut found: Vec<(Range<usize>, Cited)> = Vec::new();
        for (open, _) in self.text.match_indices('[') {
            let inside = &self.text[open + 1..];
            // Up to the next bracket of either kind, so that no stretch is read twice.
            let Some(end) = inside.find(['[', ']']) else {
                break;
            };
            let mut at = open + 1;
            for handle in inside[..end].split(',') {
                let own = handle.trim();
                let start = at + (handle.len() - handle.trim_start().len());
                if let Some(cited) = citations.cited(own) {
                    found.push((start..start + own.len(), cited.clone()));
                }
                at += handle.len() + 1;
            }
        }
        for (range, Cited { target, about }) in found {
            let run = self.run_at(range.start);
            let into = if run.exact { range.start - run.text } else { 0 };
            let source = run.source + into;
            let link = Link {
                target,
                about,
                source,
            };
            self.lead(range, &link);
        }
    }

    /// Makes letters a link, where none of them is code or in a link.
    fn lead(&mut self, range: Range<usize>, link: &Link) {
        let from = self
            .spans
            .partition_point(|(own, _)| own.end <= range.start);
        let to = self.spans.partition_point(|(own, _)| own.start < range.end);
        let within = &self.spans[from..to];
        if within
            .iter()
            .any(|(_, look)| look.code || look.link.is_some())
        {
            return;
        }
        let mut spans = Vec::new();
        let mut at = range.start;
        let linked = |look: &Look| Look {
            link: Some(link.clone()),
            ..look.clone()
        };
        for (own, look) in within {
            if own.start < range.start {
                spans.push((own.start..range.start, look.clone()));
            }
            let (start, end) = (own.start.max(range.start), own.end.min(range.end));
            if at < start {
                spans.push((at..start, linked(&Look::default())));
            }
            spans.push((start..end, linked(look)));
            at = end;
            if own.end > range.end {
                spans.push((range.end..own.end, look.clone()));
            }
        }
        if at < range.end {
            // Before what goes on past the end, which there is only where nothing was left over.
            spans.push((at..range.end, linked(&Look::default())));
        }
        self.spans.splice(from..to, spans);
    }

    /// Leaves out the line break that it ends with, if it does.
    pub(crate) fn end_line(&mut self) {
        if self.text.ends_with('\n') {
            self.text.pop();
            let end = self.text.len();
            self.runs.retain(|run| run.text == 0 || run.text < end);
            self.spans.retain_mut(|(range, _)| {
                range.end = range.end.min(end);
                range.start < range.end
            });
        }
    }

    /// Splits it at its line breaks, which are left out.
    pub(crate) fn into_lines(self) -> Vec<Self> {
        let mut lines = Vec::new();
        let mut start = 0;
        let body = self.text.strip_suffix('\n').unwrap_or(&self.text);
        for line in body.split('\n') {
            let end = start + line.len();
            let first = self.run_at(start);
            let mut runs = vec![Run {
                text: 0,
                source: first.source + if first.exact { start - first.text } else { 0 },
                exact: first.exact,
            }];
            runs.extend(
                self.runs
                    .iter()
                    .filter(|run| run.text > start && run.text < end)
                    .map(|run| Run {
                        text: run.text - start,
                        ..*run
                    }),
            );
            lines.push(Self {
                text: line.to_owned(),
                spans: Vec::new(),
                runs,
            });
            start = end + 1;
        }
        lines
    }

    /// The run that holds the letter after an offset.
    fn run_at(&self, offset: usize) -> Run {
        let after = self.runs.partition_point(|run| run.text <= offset);
        self.runs[after.saturating_sub(1)]
    }

    /// The letters.
    pub fn as_str(&self) -> &str {
        &self.text
    }

    /// The ranges that look other than plain, in order.
    pub fn spans(&self) -> &[(Range<usize>, Look)] {
        &self.spans
    }

    /// The place at an offset into the letters.
    pub fn place(&self, offset: usize) -> Place {
        // A place at the edge of two runs belongs to the first: what follows may yet change.
        let run = self.run_at(offset.saturating_sub(1));
        let delta = offset - run.text.min(offset);
        if run.exact {
            Place {
                source: run.source + delta,
                inside: 0,
            }
        } else {
            Place {
                source: run.source,
                inside: delta,
            }
        }
    }

    /// The offset of a place, or the nearest where the place isn't in this text.
    pub fn offset(&self, place: Place) -> usize {
        let after = self.runs.partition_point(|run| run.source <= place.source);
        let Some(index) = after.checked_sub(1) else {
            return 0;
        };
        let run = self.runs[index];
        let end = self
            .runs
            .get(after)
            .map_or(self.text.len(), |next| next.text);
        let delta = if run.exact {
            place.source - run.source
        } else {
            place.inside
        };
        let mut offset = (run.text + delta).min(end);
        while !self.text.is_char_boundary(offset) {
            offset -= 1;
        }
        offset
    }
}
