//! Painting laid out glyphs, and the rectangles behind them.

use crate::Ink;
use imaging::record::Glyph;
use imaging::{PaintSink, Painter};
use kurbo::{Affine, Point, Rect, Vec2};
use parley::{Affinity, Cursor, GlyphRun, Layout, PositionedLayoutItem, Selection};
use peniko::{Color, Fill};
use std::ops::Range;

/// Paints a layout with its top left corner at `origin`, but for the glyphs that start at `blanks`.
pub fn paint<S: PaintSink + ?Sized>(
    layout: &Layout<Ink>,
    painter: &mut Painter<'_, S>,
    origin: Point,
    color: &dyn Fn(Ink) -> Color,
    blanks: &[Rect],
) {
    for line in layout.lines() {
        for item in line.items() {
            if let PositionedLayoutItem::GlyphRun(run) = item {
                paint_run(&run, painter, origin.to_vec2(), color, blanks);
            }
        }
    }
}

fn paint_run<S: PaintSink + ?Sized>(
    glyphs: &GlyphRun<'_, Ink>,
    painter: &mut Painter<'_, S>,
    origin: Vec2,
    color: &dyn Fn(Ink) -> Color,
    blanks: &[Rect],
) {
    let is_blank = |x: f32, y: f32| {
        blanks.iter().any(|blank| {
            let (x, y) = (f64::from(x), f64::from(y));
            (blank.x0 - x).abs() < 0.5 && (blank.y0..blank.y1).contains(&y)
        })
    };
    let (run, style) = (glyphs.run(), glyphs.style());
    let color = color(style.brush);
    let start = f64::from(glyphs.offset());
    let mut rule = |offset: f32, thickness: f32| {
        let top = f64::from((glyphs.baseline() - offset).round());
        let end = start + f64::from(glyphs.advance());
        let height = f64::from(thickness.round().max(1.0));
        painter.fill_rect(Rect::new(start, top, end, top + height) + origin, color);
    };
    let metrics = run.font_metrics();
    if style.underline.is_some() {
        rule(metrics.underline_offset, metrics.underline_size);
    }
    if style.strikethrough.is_some() {
        rule(metrics.strikethrough_offset, metrics.strikethrough_size);
    }
    let lean = run
        .synthesis()
        .skew()
        .map(|angle| Affine::skew(f64::from(angle.to_radians().tan()), 0.0));
    let coordinates: Vec<i16> = run
        .normalized_coords()
        .iter()
        .map(|coordinate| coordinate.to_bits())
        .collect();
    painter
        .glyphs(run.font(), color)
        .transform(Affine::translate(origin))
        .glyph_transform(lean)
        .font_size(run.font_size())
        .normalized_coords(&coordinates)
        .draw(
            &peniko::Style::Fill(Fill::NonZero),
            glyphs
                .positioned_glyphs()
                .filter(|glyph| !is_blank(glyph.x, glyph.y))
                .map(|glyph| Glyph {
                    id: glyph.id,
                    x: glyph.x,
                    y: glyph.y,
                }),
        );
}

/// The rectangles behind a range of the text, one or more to a line.
pub fn highlight(layout: &Layout<Ink>, range: Range<usize>) -> Vec<Rect> {
    selection_rects(
        layout,
        &Selection::new(
            Cursor::from_byte_index(layout, range.start, Affinity::Downstream),
            Cursor::from_byte_index(layout, range.end, Affinity::Upstream),
        ),
    )
}

pub fn selection_rects(layout: &Layout<Ink>, selection: &Selection) -> Vec<Rect> {
    let mut rects = Vec::new();
    selection.geometry_with(layout, |found, _| {
        rects.push(Rect::new(found.x0, found.y0, found.x1, found.y1));
    });
    rects
}
