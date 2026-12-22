//! Where the lines of a text break, by the Unicode line breaking algorithm (UAX #14) and CSS's rules for a line that is
//! too long. egui shapes the letters, and is given lines that are finished.
//!
//! egui has a rule of its own, which counts a space at a line's end against the width, and knows few scripts. It isn't
//! asked: a text is laid out with each paragraph on one line, which says how wide its letters are, and then with a line
//! break at each place chosen here. In what comes of it those breaks are unmarked, so that the galley is what egui would
//! have made of the text itself, with a glyph for each of its characters: a caret, a selection, and a hit in it are
//! egui's own.

use crate::bridge;
use eframe::egui::epaint::text::{ByteIndex, FontsView, LayoutJob, LayoutSection, PlacedRow};
use eframe::egui::{Context, Galley, Stroke};
use icu_segmenter::LineSegmenter;
use icu_segmenter::options::LineBreakOptions;
use std::collections::HashMap;
use std::ops::Range;
use std::sync::Arc;
use unicode_segmentation::UnicodeSegmentation;

/// How far a line may be wider than its room: egui rounds what it measures to this.
const SLACK: f32 = 1.0 / 32.0;

/// What hangs beyond a line's end, and so needs no room there.
fn hangs(letter: char) -> bool {
    matches!(letter, ' ' | '\t' | '\u{3000}')
}

/// How long a text is without the spaces at its end.
fn seen(text: &str) -> usize {
    text.trim_end_matches(hangs).len()
}

/// The ends of the parts of a paragraph that no line breaks within, each with the spaces after it.
fn parts(paragraph: &str) -> impl Iterator<Item = usize> {
    // Thai, Lao, Khmer and Burmese, which need a dictionary of 2 MB or more to be told into words, break anywhere.
    let segmenter = LineSegmenter::new_for_non_complex_scripts(LineBreakOptions::default());
    segmenter.segment_str(paragraph).filter(|end| *end > 0)
}

/// How far across each letter of a paragraph is that egui laid on one line.
struct Across(Vec<(usize, f32)>);

impl Across {
    fn new(paragraph: &str, row: &PlacedRow) -> Self {
        let mut letters = paragraph.char_indices().peekable();
        let mut all = Vec::with_capacity(row.glyphs.len() + 1);
        for glyph in &row.glyphs {
            // A glyph that stands for no letter of its own belongs to the one before.
            if let Some((at, _)) = letters.next_if(|(_, letter)| *letter == glyph.chr) {
                all.push((at, glyph.pos.x));
            }
        }
        all.push((paragraph.len(), row.size.x));
        Self(all)
    }

    fn at(&self, at: usize) -> f32 {
        let found = self.0.partition_point(|(own, _)| *own < at);
        self.0.get(found).or(self.0.last()).map_or(0.0, |it| it.1)
    }

    fn width(&self, range: Range<usize>) -> f32 {
        self.at(range.end) - self.at(range.start)
    }
}

/// The paragraphs of a text that is laid out with each on one line: where each starts, itself, and its line.
fn paragraphs(whole: &Galley) -> impl Iterator<Item = (usize, &str, &PlacedRow)> {
    let mut from = 0;
    whole
        .text()
        .split('\n')
        .zip(&whole.rows)
        .map(move |(text, row)| {
            let start = from;
            from += text.len() + 1;
            (start, text, row)
        })
}

/// The ends of a paragraph's lines but the last.
fn ends(paragraph: &str, across: &Across, room: f32) -> Vec<usize> {
    let mut ends = Vec::new();
    // Where the line starts, and the part that is tried in it.
    let (mut start, mut from) = (0, 0);
    for to in parts(paragraph) {
        loop {
            let seen = from + seen(&paragraph[from..to]);
            if seen == from || across.width(start..seen) <= room {
                break;
            }
            if start < from {
                start = from;
                ends.push(start);
                continue;
            }
            // It is wider than a line by itself, and breaks between any two letters.
            let letters = paragraph[from..seen].grapheme_indices(true);
            let mut letters = letters.map(|(at, letter)| (from + at, from + at + letter.len()));
            let first = letters.next();
            let over = letters.find(|(_, end)| across.width(start..*end) > room);
            let Some((at, _)) = over.filter(|_| first.is_some()) else {
                break;
            };
            (start, from) = (at, at);
            ends.push(at);
        }
        from = to;
    }
    ends
}

/// A text whose lines were broken.
struct Kept {
    /// What it was broken from, held so that no other is where it is.
    whole: Arc<Galley>,
    galley: Arc<Galley>,
    width: f32,
    is_used: bool,
}

/// The texts whose lines were broken for the last frame and this one, by where egui keeps each and by its room. egui
/// keeps the letters itself, and knows nothing of what is made of them here.
#[derive(Default)]
pub struct Broken(HashMap<(usize, u32), Kept>);

impl Broken {
    /// Forgets every text that the last frame didn't ask for.
    pub fn start_frame(&mut self) {
        self.0.retain(|_, it| std::mem::take(&mut it.is_used));
    }
}

fn key(whole: &Arc<Galley>, room: f32) -> (usize, u32) {
    (Arc::as_ptr(whole).addr(), room.to_bits())
}

/// A text with its lines broken to fit, and how wide it is without what hangs beyond its lines.
pub fn broken(ctx: &Context, whole: &Arc<Galley>, room: f32) -> (Arc<Galley>, f32) {
    if whole.size().x <= room {
        return (whole.clone(), whole.size().x);
    }
    let key = key(whole, room);
    let kept = bridge::with(ctx, |bridge| {
        let kept = bridge.broken.0.get_mut(&key);
        let kept = kept.filter(|it| Arc::ptr_eq(&it.whole, whole))?;
        kept.is_used = true;
        Some((kept.galley.clone(), kept.width))
    });
    kept.unwrap_or_else(|| {
        let (galley, width) = ctx.fonts_mut(|fonts| break_lines(fonts, whole, room));
        let kept = Kept {
            whole: whole.clone(),
            galley: galley.clone(),
            width,
            is_used: true,
        };
        bridge::with(ctx, |bridge| bridge.broken.0.insert(key, kept));
        (galley, width)
    })
}

fn break_lines(fonts: &mut FontsView<'_>, whole: &Arc<Galley>, room: f32) -> (Arc<Galley>, f32) {
    let room = room + SLACK;
    let mut widest = 0.0_f32;
    // Each break: where what is before it hangs from, and itself.
    let mut breaks: Vec<Range<usize>> = Vec::new();
    for (from, paragraph, row) in paragraphs(whole) {
        if row.size.x <= room {
            widest = widest.max(row.size.x);
            continue;
        }
        let across = Across::new(paragraph, row);
        let mut start = 0;
        for end in ends(paragraph, &across, room) {
            let seen = start + seen(&paragraph[start..end]);
            widest = widest.max(across.width(start..seen));
            breaks.push(from + seen..from + end);
            start = end;
        }
        // At the paragraph's end only the spaces that have no room hang.
        let seen = start + seen(&paragraph[start..]);
        let all = across.width(start..paragraph.len());
        widest = widest.max(across.width(start..seen).max(all.min(room - SLACK)));
    }
    if breaks.is_empty() {
        return (whole.clone(), widest);
    }
    let mut galley = Galley::clone(&fonts.layout_job(finished(&whole.job, &breaks)));
    galley.job = whole.job.clone();
    let mut hard = whole
        .text()
        .match_indices('\n')
        .map(|(at, _)| at)
        .peekable();
    let mut soft = breaks.iter().map(|it| it.end).peekable();
    for row in &mut galley.rows {
        let is_soft = match (soft.peek(), hard.peek()) {
            (Some(soft), Some(hard)) => soft <= hard,
            (soft, _) => soft.is_some(),
        };
        if is_soft {
            soft.next();
            row.ends_with_newline = false;
        } else {
            hard.next();
        }
    }
    (Arc::new(galley), widest)
}

/// The job with a line break added at each of these. No line is drawn under or through the spaces that hang.
fn finished(whole: &LayoutJob, breaks: &[Range<usize>]) -> LayoutJob {
    let mut own = LayoutJob::default();
    let mut breaks = breaks.iter().peekable();
    for section in &whole.sections {
        let range = section.byte_range.start.0..section.byte_range.end.0;
        let mut from = range.start;
        let mut add = |range: Range<usize>, is_hanging: bool, ends: bool| {
            if range.is_empty() && !ends {
                return;
            }
            let start = ByteIndex(own.text.len());
            own.text.push_str(&whole.text[range]);
            if ends {
                own.text.push('\n');
            }
            let mut format = section.format.clone();
            if is_hanging {
                format.underline = Stroke::NONE;
                format.strikethrough = Stroke::NONE;
            }
            own.sections.push(LayoutSection {
                byte_range: start..ByteIndex(own.text.len()),
                format,
                ..section.clone()
            });
        };
        while let Some(own) = breaks.peek().filter(|it| it.start < range.end) {
            let hang = own.start.max(from);
            let end = own.end.min(range.end);
            add(from..hang, false, false);
            add(hang..end, true, own.end <= range.end);
            from = end;
            if own.end > range.end {
                break;
            }
            breaks.next();
        }
        add(from..range.end, false, false);
    }
    own
}

/// The same for a field, where the caret stays inside: what hangs beyond a line's end stands at that end.
pub fn held(galley: &Arc<Galley>, room: f32) -> Arc<Galley> {
    if galley.size().x <= room {
        return galley.clone();
    }
    let mut own = Galley::clone(galley);
    for placed in own.rows.iter_mut().filter(|it| it.size.x > room) {
        let row = Arc::make_mut(&mut placed.row);
        row.size.x = room;
        for glyph in row.glyphs.iter_mut().rev() {
            if !hangs(glyph.chr) {
                break;
            }
            glyph.pos.x = glyph.pos.x.min(room);
            glyph.advance_width = glyph.advance_width.min(room - glyph.pos.x);
        }
    }
    own.rect.max.x = own.rect.min.x + room;
    Arc::new(own)
}

/// The width of the widest part that no line breaks within.
pub fn longest_word(whole: &Galley) -> f32 {
    let mut longest = 0.0_f32;
    for (_, paragraph, row) in paragraphs(whole) {
        let across = Across::new(paragraph, row);
        let mut from = 0;
        for to in parts(paragraph) {
            let seen = from + seen(&paragraph[from..to]);
            longest = longest.max(across.width(from..seen));
            from = to;
        }
    }
    longest
}
