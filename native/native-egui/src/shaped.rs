//! Text laid out by egui.

use crate::fonts::{self, Families};
use crate::lines;
use eframe::egui::epaint::text::{LayoutJob, TextFormat};
use eframe::egui::{Color32, Context, FontId, Galley, Stroke};
use native_surface::{Color, Job, Laid, Line, Shaped, Style};
use std::any::Any;
use std::sync::Arc;
use unicode_segmentation::UnicodeSegmentation;

/// What is kept of a text.
pub struct Text {
    pub galley: Arc<Galley>,
    /// The same with each paragraph on one line, by which its longest word is measured.
    whole: Arc<Galley>,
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

/// The job as egui takes it, with each paragraph on one line: egui breaks no line itself.
fn whole(job: &Job, families: &Families) -> LayoutJob {
    let mut own = LayoutJob::default();
    for (range, style) in &job.styles {
        own.append(&job.text[range.clone()], 0.0, format(style, families));
    }
    own
}

/// Lays a text out, with its lines broken to fit.
pub fn lay(ctx: &Context, job: Job) -> Laid {
    let whole = whole(&job, &fonts::families(ctx));
    let whole = lines::whole(ctx, whole);
    let (galley, width) = lines::broken(ctx, &whole, job.width, job.align);
    let size = (width, galley.size().y);
    let count = galley.rows.len();
    Laid::new(job, size, count, Box::new(Text { galley, whole }))
}

impl Shaped for Text {
    /// egui lays out characters; a letter can be several.
    fn lines(&self, text: &str) -> Vec<Line> {
        let mut starts = text.grapheme_indices(true).map(|(at, _)| at).peekable();
        let mut lines: Vec<Line> = Vec::with_capacity(self.galley.rows.len());
        for (from, own, placed) in lines::rows(&self.galley) {
            let mut stops = Vec::with_capacity(placed.row.glyphs.len() + 1);
            let mut end = placed.pos.x;
            for (at, _, glyph) in lines::letters(own, placed) {
                let x = placed.pos.x + glyph.pos.x;
                end = end.max(x + glyph.advance_width);
                let at = from + at;
                while starts.next_if(|start| *start < at).is_some() {}
                if starts.next_if_eq(&at).is_some() {
                    stops.push((at, x));
                }
            }
            stops.push((from + own.len(), end));
            let hard = placed.ends_with_newline;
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
        lines::longest_word(&self.whole)
    }

    fn any(&self) -> &dyn Any {
        self
    }
}
