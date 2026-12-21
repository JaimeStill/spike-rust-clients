//! Text laid out by egui.

use crate::fonts::Families;
use eframe::egui::epaint::text::{LayoutJob, TextFormat, TextWrapping};
use eframe::egui::{Color32, FontId, Galley, Stroke};
use native_toolkit::{Color, Job, Laid, Line, Shaped, Style};
use std::any::Any;
use std::sync::Arc;
use unicode_segmentation::UnicodeSegmentation;

/// What is kept of a text.
pub struct Text(pub Arc<Galley>);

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

/// The job as egui takes it.
pub fn job(job: &Job, families: &Families) -> LayoutJob {
    let mut own = LayoutJob {
        wrap: TextWrapping {
            max_width: job.width,
            ..TextWrapping::default()
        },
        ..LayoutJob::default()
    };
    for (range, style) in &job.styles {
        own.append(&job.text[range.clone()], 0.0, format(style, families));
    }
    own
}

pub fn laid(job: Job, galley: Arc<Galley>) -> Laid {
    let (size, count) = (galley.size(), galley.rows.len());
    Laid::new(job, (size.x, size.y), count, Box::new(Text(galley)))
}

impl Shaped for Text {
    /// egui lays out characters; a letter can be several.
    fn lines(&self, text: &str) -> Vec<Line> {
        let mut starts = text.grapheme_indices(true).map(|(at, _)| at).peekable();
        let mut letters = text.char_indices().peekable();
        let mut lines: Vec<Line> = Vec::with_capacity(self.0.rows.len());
        for placed in &self.0.rows {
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
            if placed.ends_with_newline {
                letters.next();
                starts.next();
            }
            let y = placed.rect().y_range();
            lines.push(Line {
                top: y.min,
                bottom: y.max,
                stops,
                hard: placed.ends_with_newline,
            });
        }
        if let Some(stop) = lines.last_mut().and_then(|line| line.stops.last_mut()) {
            stop.0 = text.len();
        }
        lines
    }

    fn longest_word(&self) -> f32 {
        let glyphs = self.0.rows.iter().flat_map(|row| &row.row.glyphs);
        let (mut start, mut longest) = (None, 0.0_f32);
        for glyph in glyphs {
            if glyph.chr.is_whitespace() {
                start = None;
            } else {
                let start = *start.get_or_insert(glyph.pos.x);
                longest = longest.max(glyph.pos.x + glyph.advance_width - start);
            }
        }
        longest.ceil() + 1.0
    }

    fn any(&self) -> &dyn Any {
        self
    }
}
