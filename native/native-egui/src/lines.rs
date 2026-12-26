//! Where the lines of a text break, by the Unicode line breaking algorithm (UAX #14) and CSS's rules for a line that is
//! too long. egui shapes the letters, and is given lines that are finished.
//!
//! egui has a rule of its own, which counts a space at a line's end against the width, and knows few scripts. It isn't
//! asked: a text is laid out with each paragraph on one line, which says how wide its letters are, and then with a line
//! break at each place chosen here. In what comes of it those breaks are unmarked, so that the galley is what egui would
//! have made of the text itself: a caret, a selection, and a hit in it are egui's own.
//!
//! Every galley from here has one glyph for each character of a row, in order, which egui counts on too. That is the one
//! way to tell which character a glyph stands for ([`rows`], [`letters`]): all glyphs that were shaped of a letter of
//! several characters name its first.

use crate::bridge;
use eframe::egui::epaint::text::{
    ByteIndex, FontsView, Glyph, LayoutJob, LayoutSection, PlacedRow,
};
use eframe::egui::{Context, Galley, Stroke};
use icu_segmenter::LineSegmenter;
use icu_segmenter::options::LineBreakOptions;
use native_surface::TextAlign;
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
        let all = letters(paragraph, row).map(|(at, _, glyph)| (at, glyph.pos.x));
        Self(all.chain([(paragraph.len(), row.size.x)]).collect())
    }

    fn at(&self, at: usize) -> f32 {
        let found = self.0.partition_point(|(own, _)| *own < at);
        self.0.get(found).or(self.0.last()).map_or(0.0, |it| it.1)
    }

    fn width(&self, range: Range<usize>) -> f32 {
        self.at(range.end) - self.at(range.start)
    }
}

/// The rows of a galley: where in the text each starts, its own text without a line break, and itself.
pub fn rows(galley: &Galley) -> impl Iterator<Item = (usize, &str, &PlacedRow)> {
    let mut from = 0;
    galley.rows.iter().map(move |row| {
        let start = from;
        let rest = &galley.text()[start..];
        let mut ends = rest.char_indices().map(|(at, _)| at);
        let own = &rest[..ends.nth(row.glyphs.len()).unwrap_or(rest.len())];
        from = (start + own.len() + usize::from(row.ends_with_newline)).min(galley.text().len());
        (start, own, row)
    })
}

/// The characters of a row's own text, each with where it is in it and its glyph.
pub fn letters<'a>(
    own: &'a str,
    row: &'a PlacedRow,
) -> impl Iterator<Item = (usize, char, &'a Glyph)> {
    let letters = own.char_indices().zip(&row.glyphs);
    letters.map(|((at, letter), glyph)| (at, letter, glyph))
}

/// Lays a text out with each of its paragraphs on one line.
pub fn whole(ctx: &Context, job: LayoutJob) -> Arc<Galley> {
    ctx.fonts_mut(|fonts| laid(fonts, job))
}

/// The job with a section of its own from each place where a font would draw two characters as another: an arrow for `->`,
/// a sign for the x of `10x20`. What a person wrote shows as they typed it. CSS turns such letters off
/// (`font-variant-ligatures: no-contextual`), which egui can't yet; it shapes each section alone.
fn apart(mut job: LayoutJob) -> LayoutJob {
    let is_apart = |pair: &[u8]| {
        let is_sign = pair[0].is_ascii_punctuation() && pair[1].is_ascii_punctuation();
        is_sign || pair[0].is_ascii_digit() && pair[1] == b'x'
    };
    let bytes = job.text.as_bytes();
    if !bytes.windows(2).any(is_apart) {
        return job;
    }
    let mut sections = Vec::with_capacity(job.sections.len());
    for section in &job.sections {
        let (mut from, end) = (section.byte_range.start.0, section.byte_range.end.0);
        let pairs = bytes[from..end].windows(2).enumerate();
        let first = from;
        let places = pairs.filter(|(_, pair)| is_apart(pair));
        for at in places.map(|(at, _)| first + at + 1).chain([end]) {
            sections.push(LayoutSection {
                byte_range: ByteIndex(from)..ByteIndex(at),
                ..section.clone()
            });
            from = at;
        }
    }
    job.sections = sections;
    job
}

/// Lays a text out that egui breaks no line of, with one glyph for each character. egui adds what is missing, but where
/// a font draws a letter in more parts than it has characters, as some do one with three marks, it has a glyph for
/// each part. Those that are too many go: the ink is in the mesh already.
fn laid(fonts: &mut FontsView<'_>, job: LayoutJob) -> Arc<Galley> {
    let galley = fonts.layout_job(apart(job));
    let more = |own: &str, row: &PlacedRow| row.glyphs.len().saturating_sub(own.chars().count());
    let mut paragraphs = galley.text().split('\n').zip(&galley.rows);
    if paragraphs.all(|(own, row)| more(own, row) == 0) {
        return galley;
    }
    let mut even = Galley::clone(&galley);
    for (own, placed) in galley.text().split('\n').zip(&mut even.rows) {
        let mut more = more(own, placed);
        let letters = own.graphemes(true).flat_map(|own| own.chars().enumerate());
        let mut letters = letters.peekable();
        let row = Arc::make_mut(&mut placed.row);
        row.glyphs.retain(|glyph| {
            let next = letters.peek();
            let is_next = next.is_some_and(|(nth, letter)| *nth > 0 || *letter == glyph.chr);
            if more > 0 && !is_next {
                more -= 1;
                return false;
            }
            letters.next();
            true
        });
    }
    Arc::new(even)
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

/// What a text's lines were broken for: where egui keeps it, its room, and where its lines stand.
type Key = (usize, u32, TextAlign);

/// The texts whose lines were broken or moved for the last frame and this one. egui keeps the letters
/// itself, and knows nothing of what is made of them here.
#[derive(Default)]
pub struct Broken(HashMap<Key, Kept>);

impl Broken {
    /// Forgets every text that the last frame didn't ask for.
    pub fn start_frame(&mut self) {
        self.0.retain(|_, it| std::mem::take(&mut it.is_used));
    }
}

/// A text with its lines broken to fit, each where it is to stand, and how wide it is without what hangs beyond its lines.
pub fn broken(
    ctx: &Context,
    whole: &Arc<Galley>,
    room: f32,
    align: TextAlign,
) -> (Arc<Galley>, f32) {
    let is_moved = align == TextAlign::Center && whole.rows.len() > 1;
    if whole.size().x <= room && !is_moved {
        return (whole.clone(), whole.size().x);
    }
    let key = (Arc::as_ptr(whole).addr(), room.to_bits(), align);
    let kept = bridge::with(ctx, |bridge| {
        let kept = bridge.broken.0.get_mut(&key);
        let kept = kept.filter(|it| Arc::ptr_eq(&it.whole, whole))?;
        kept.is_used = true;
        Some((kept.galley.clone(), kept.width))
    });
    kept.unwrap_or_else(|| {
        let (mut galley, width) = ctx.fonts_mut(|fonts| break_lines(fonts, whole, room));
        if align == TextAlign::Center {
            galley = centered(&galley, width, ctx.pixels_per_point());
        }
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
    for (from, paragraph, row) in rows(whole) {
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
    let mut galley = Galley::clone(&laid(fonts, finished(&whole.job, &breaks)));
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

/// The text with each of its lines in the middle of a width, by whole pixels, since egui has drawn the letters for those.
fn centered(galley: &Arc<Galley>, width: f32, scale: f32) -> Arc<Galley> {
    let last = galley.rows.len().saturating_sub(1);
    let left = |(index, (_, own, row)): (usize, (usize, &str, &PlacedRow))| {
        let is_soft = index < last && !row.ends_with_newline;
        let own = if is_soft { &own[..seen(own)] } else { own };
        // What hangs begins where the line ends. Without any, the farthest letter does: a mark on one may end before it.
        let hung = row.glyphs.get(own.chars().count());
        let ends = letters(own, row).map(|(_, _, glyph)| glyph.pos.x + glyph.advance_width);
        let own = hung.map_or_else(|| ends.fold(0.0, f32::max), |glyph| glyph.pos.x);
        (((width - own) / 2.0).max(0.0) * scale).round() / scale
    };
    let lefts: Vec<f32> = rows(galley).enumerate().map(left).collect();
    let mut galley = Galley::clone(galley);
    for (row, left) in galley.rows.iter_mut().zip(lefts) {
        row.pos.x += left;
    }
    Arc::new(galley)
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
    for (_, paragraph, row) in rows(whole) {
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
