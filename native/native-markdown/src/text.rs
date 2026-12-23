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
    /// Where a cut falls in it.
    pub cut: Option<Cut>,
}

/// Part of a link that goes on in another piece of its block.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Cut {
    /// All of the link's words: what it is judged by, and called.
    pub words: Arc<str>,
    /// Whether it starts in a piece before this one.
    pub is_rest: bool,
}

impl Link {
    /// All of its words, of which these are in one text.
    pub fn words<'a>(&'a self, own: &'a str) -> &'a str {
        self.cut.as_ref().map_or(own, |cut| &cut.words)
    }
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
                cut: None,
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
        let mut start = 0;
        let body = self.text.strip_suffix('\n').unwrap_or(&self.text);
        let lines = body.split('\n').map(|line| {
            let from = start;
            start += line.len() + 1;
            self.slice(from..from + line.len())
        });
        lines.collect()
    }

    /// Some of its letters, each still in its place in the source. What the source writes otherwise is one letter, or a
    /// marker, so no slice starts within it.
    pub(crate) fn slice(&self, range: Range<usize>) -> Self {
        let Range { start, end } = range;
        let first = self.run_at(start);
        let into = start - first.text;
        let mut runs = vec![Run {
            text: 0,
            source: first.source + if first.exact { into } else { 0 },
            exact: first.exact,
        }];
        let from = self.runs.partition_point(|run| run.text <= start);
        let to = self.runs.partition_point(|run| run.text < end).max(from);
        runs.extend(self.runs[from..to].iter().map(|run| Run {
            text: run.text - start,
            ..*run
        }));
        let from = self.spans.partition_point(|(own, _)| own.end <= start);
        let to = self.spans.partition_point(|(own, _)| own.start < end);
        let spans = self.spans[from..to.max(from)].iter().map(|(own, look)| {
            let own = own.start.max(start) - start..own.end.min(end) - start;
            (own, look.clone())
        });
        Self {
            text: self.text[start..end].to_owned(),
            spans: spans.collect(),
            runs,
        }
    }

    /// Cuts it before each of these offsets, in order: a link that goes on past one is one link in both pieces, and in
    /// the later one a span of its own.
    pub(crate) fn cut_links(&mut self, at: &[usize]) {
        let mut spans: Vec<(Range<usize>, Look)> = Vec::with_capacity(self.spans.len());
        let mut old = std::mem::take(&mut self.spans).into_iter().peekable();
        while let Some((range, look)) = old.next() {
            let Some(link) = look.link.clone() else {
                spans.push((range, look));
                continue;
            };
            let start = range.start;
            let mut own = vec![(range, look)];
            let is_same = |(_, look): &(Range<usize>, Look)| {
                look.link
                    .as_ref()
                    .is_some_and(|it| it.source == link.source)
            };
            while let Some(more) = old.next_if(is_same) {
                own.push(more);
            }
            let end = own.last().map_or(start, |(range, _)| range.end);
            let within = |from: usize, end: usize| {
                let first = at.partition_point(|at| *at <= from);
                &at[first..at.partition_point(|at| *at < end).max(first)]
            };
            let Some(first) = within(start, end).first().copied() else {
                spans.extend(own);
                continue;
            };
            let words: Arc<str> = self.text[start..end].into();
            for (range, look) in own {
                let mut from = range.start;
                let cuts = within(range.start, range.end).iter().copied();
                for to in cuts.chain([range.end]) {
                    let cut = Cut {
                        words: words.clone(),
                        is_rest: from >= first,
                    };
                    let link = Link {
                        cut: Some(cut),
                        ..link.clone()
                    };
                    let link = Some(link);
                    spans.push((
                        from..to,
                        Look {
                            link,
                            ..look.clone()
                        },
                    ));
                    from = to;
                }
            }
        }
        self.spans = spans;
    }

    /// The run that holds the letter after an offset.
    fn run_at(&self, offset: usize) -> Run {
        let after = self.runs.partition_point(|run| run.text <= offset);
        self.runs[after.saturating_sub(1)]
    }

    /// About how many bytes it takes beside itself.
    pub(crate) fn weight(&self) -> usize {
        // Each list is an allocation of its own, which takes 16 bytes more, and 32 at least.
        let list = |bytes: usize| if bytes == 0 { 0 } else { (bytes + 16).max(32) };
        let runs = self.runs.capacity() * size_of::<Run>();
        let spans = self.spans.capacity() * size_of::<(Range<usize>, Look)>();
        list(self.text.capacity()) + list(runs) + list(spans)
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
