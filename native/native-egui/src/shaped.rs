//! Text laid out by egui.

use crate::fonts::Families;
use eframe::egui::epaint::text::{LayoutJob, TextFormat, TextWrapping};
use eframe::egui::{Color32, FontId, Galley, Stroke};
use native_toolkit::{Color, Job, Laid, Line, Shaped, Style};
use std::any::Any;
use std::sync::Arc;
use unicode_segmentation::UnicodeSegmentation;

/// What is kept of a text.
pub struct Text {
    pub galley: Arc<Galley>,
    /// How wide each space is that hangs at the end of a line, where a line break stands for it in the galley.
    hung: Vec<f32>,
}

pub fn color(color: Color) -> Color32 {
    let [red, green, blue, alpha] = color.parts();
    Color32::from_rgba_unmultiplied(red, green, blue, alpha)
}

pub fn font(style: &Style, families: &Families) -> FontId {
    FontId::new(style.size, families.font(style).0)
}

fn format(style: &Style, families: &Families) -> TextFormat {
    let color = color(style.color);
    let line = |is_there| {
        if is_there {
            Stroke::new(1.0, color)
        } else {
            Stroke::NONE
        }
    };
    let (family, coords) = families.font(style);
    let mut format = TextFormat::simple(FontId::new(style.size, family), color);
    format.coords = coords;
    format.line_height = Some(style.line);
    format.italics = style.italic;
    format.underline = line(style.underline);
    format.strikethrough = line(style.strikethrough);
    format
}

/// The job as egui takes it, with `text` for its own, which is as long.
pub fn job(job: &Job, text: &str, families: &Families) -> LayoutJob {
    let mut own = LayoutJob {
        wrap: TextWrapping {
            max_width: job.width,
            ..TextWrapping::default()
        },
        ..LayoutJob::default()
    };
    for (range, style) in &job.styles {
        own.append(&text[range.clone()], 0.0, format(style, families));
    }
    own
}

/// A letter, or what else a font draws for one: where it is in the text, and how far it goes.
struct Letter {
    at: usize,
    letter: char,
    wide: f32,
}

/// Every letter of a text laid out, in its paragraphs.
fn paragraphs(text: &str, galley: &Galley) -> Vec<Vec<Letter>> {
    let mut letters = text.char_indices().peekable();
    let mut all = vec![Vec::new()];
    for placed in &galley.rows {
        let glyphs = &placed.row.glyphs;
        for (index, glyph) in glyphs.iter().enumerate() {
            let next = glyphs.get(index + 1);
            let wide = next.map_or(glyph.advance_width, |it| it.pos.x - glyph.pos.x);
            let own = letters.next_if(|(_, letter)| *letter == glyph.chr);
            let paragraph = all.last_mut();
            if let (Some((at, letter)), Some(paragraph)) = (own, paragraph) {
                paragraph.push(Letter { at, letter, wide });
            } else if let Some(before) = all.last_mut().and_then(|it| it.last_mut()) {
                // A glyph that stands for no letter of its own belongs to the one before.
                before.wide += wide;
            }
        }
        if placed.ends_with_newline {
            letters.next();
            all.push(Vec::new());
        }
    }
    all
}

/// Whether egui broke a line otherwise than CSS does, which lets a space at a line's end hang beyond it: egui counts it,
/// and so starts the next line with that space, or with a word that had room.
fn is_broken_early(galley: &Galley, width: f32) -> bool {
    galley.rows.windows(2).any(|rows| {
        let [row, next] = rows else {
            return false;
        };
        let (glyphs, after) = (&row.row.glyphs, &next.row.glyphs);
        let (Some(last), Some(first)) = (glyphs.last(), after.first()) else {
            return false;
        };
        if row.ends_with_newline {
            return false;
        }
        if first.chr == ' ' {
            return true;
        }
        let word = after.iter().take_while(|it| it.chr != ' ').last();
        let word = word.map_or(0.0, |it| it.pos.x + it.advance_width - first.pos.x);
        last.chr == ' ' && last.pos.x + last.advance_width + word <= width
    })
}

/// Where Chinese, Japanese and Korean begin, whose lines break between letters: egui's own way is kept for them.
const CJK: char = '\u{2e80}';

/// The text with a line break in place of each space where CSS breaks a line to fit the width, where egui breaks one
/// otherwise, and how wide each of those spaces is. A word is broken only where it is wider than its line, by egui's own
/// rule.
pub fn broken(job: &Job, galley: &Galley) -> Option<(String, Vec<f32>)> {
    if !is_broken_early(galley, job.width) {
        return None;
    }
    let (mut text, mut hung) = (job.text.clone(), Vec::new());
    for letters in paragraphs(&job.text, galley) {
        if letters.iter().any(|it| it.letter >= CJK) {
            continue;
        }
        let (mut x, mut space) = (0.0, None);
        for run in letters.chunk_by(|one, other| (one.letter == ' ') == (other.letter == ' ')) {
            let wide: f32 = run.iter().map(|it| it.wide).sum();
            if run.iter().all(|it| it.letter == ' ') {
                // One that begins a paragraph is no place to break it.
                space = run.last().map(|it| (it.at, it.wide)).filter(|_| x > 0.0);
                x += wide;
                continue;
            }
            if x + wide > job.width
                && let Some((at, wide)) = space.take()
            {
                text.replace_range(at..=at, "\n");
                hung.push(wide);
                x = 0.0;
            }
            x = if x + wide > job.width {
                rest_of(run, job.width)
            } else {
                x + wide
            };
        }
    }
    Some((text, hung))
}

/// How wide the last line is of a word that is wider than a line: egui breaks it after its last hyphen that fits, or
/// else after its last other mark, or else anywhere.
fn rest_of(word: &[Letter], width: f32) -> f32 {
    let (mut start, mut x) = (0, 0.0);
    for (index, own) in word.iter().enumerate() {
        if x + own.wide > width && index > start {
            let line = &word[start..index];
            let last = line.iter().rposition(|it| it.letter == '-');
            let mark = || line.iter().rposition(|it| it.letter.is_ascii_punctuation());
            start += last.or_else(mark).map_or(line.len(), |it| it + 1);
            x = word[start..index].iter().map(|it| it.wide).sum();
        }
        x += own.wide;
    }
    x
}

pub fn laid(job: Job, galley: Arc<Galley>, hung: Vec<f32>) -> Laid {
    let (size, count) = (galley.size(), galley.rows.len());
    Laid::new(
        job,
        (size.x, size.y),
        count,
        Box::new(Text { galley, hung }),
    )
}

impl Shaped for Text {
    /// egui lays out characters; a letter can be several.
    fn lines(&self, text: &str) -> Vec<Line> {
        let mut starts = text.grapheme_indices(true).map(|(at, _)| at).peekable();
        let mut letters = text.char_indices().peekable();
        let mut hung = self.hung.iter();
        let mut lines: Vec<Line> = Vec::with_capacity(self.galley.rows.len());
        for placed in &self.galley.rows {
            let mut stops = Vec::with_capacity(placed.row.glyphs.len() + 1);
            let mut end = placed.pos.x;
            for glyph in &placed.row.glyphs {
                let x = placed.pos.x + glyph.pos.x;
                end = end.max(x + glyph.advance_width);
                // A glyph that stands for no character of its own belongs to the one before.
                let Some((at, _)) = letters.next_if(|(_, letter)| *letter == glyph.chr) else {
                    continue;
                };
                if starts.next_if_eq(&at).is_some() {
                    stops.push((at, x));
                }
            }
            let at = letters.peek().map_or(text.len(), |(at, _)| *at);
            stops.push((at, end));
            let mut hard = false;
            if placed.ends_with_newline {
                let ending = letters.next();
                starts.next();
                // A line that was broken to fit ends in the text's own space, which hangs beyond it.
                let space = ending.filter(|(_, letter)| *letter == ' ');
                hard = space.is_none();
                stops.extend(space.map(|(at, _)| (at + 1, end + hung.next().unwrap_or(&0.0))));
            }
            let y = placed.rect().y_range();
            lines.push(Line {
                top: y.min,
                bottom: y.max,
                stops,
                hard,
            });
        }
        if let Some(stop) = lines.last_mut().and_then(|line| line.stops.last_mut()) {
            stop.0 = text.len();
        }
        lines
    }

    fn longest_word(&self) -> f32 {
        let (mut start, mut longest) = (None, 0.0_f32);
        for placed in &self.galley.rows {
            for glyph in &placed.row.glyphs {
                if glyph.chr.is_whitespace() {
                    start = None;
                } else {
                    let start = *start.get_or_insert(glyph.pos.x);
                    longest = longest.max(glyph.pos.x + glyph.advance_width - start);
                }
            }
            if placed.ends_with_newline {
                start = None;
            }
        }
        longest.ceil() + 1.0
    }

    fn any(&self) -> &dyn Any {
        self
    }
}
