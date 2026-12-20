//! A run of text laid out to be read.

use crate::{Fonts, Ink, Style, draw};
use imaging::{PaintSink, Painter};
use kurbo::{Point, Rect, Size};
use parley::{Cursor, Layout, Selection};
use peniko::Color;
use std::ops::Range;

/// Text in one or more styles, shaped once, and broken into lines for a width.
pub struct Paragraph {
    layout: Layout<Ink>,
    length: usize,
    width: Option<f32>,
    widths: (f64, f64),
}

/// A line of laid out text.
#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    /// The text it holds, its line break included.
    pub range: Range<usize>,
    /// Where it is.
    pub rect: Rect,
    /// Where each cluster of letters is, in reading order.
    pub clusters: Vec<(Range<usize>, Rect)>,
}

impl Paragraph {
    /// Shapes text on one line, until [`Self::wrap`] breaks it. Spans override the base style, and
    /// must not overlap.
    pub fn new(
        fonts: &mut Fonts,
        text: &str,
        base: &Style,
        spans: &[(Range<usize>, Style)],
    ) -> Self {
        let mut layout = fonts.shape(text, base, spans);
        let widths = layout.calculate_content_widths();
        layout.break_all_lines(None);
        Self {
            layout,
            length: text.len(),
            width: None,
            widths: (f64::from(widths.min).ceil(), f64::from(widths.max).ceil()),
        }
    }

    /// Breaks the text into lines no wider than this. It isn't shaped again.
    pub fn wrap(&mut self, width: f64) {
        let width = width.max(1.0) as f32;
        if self.width != Some(width) {
            self.width = Some(width);
            self.layout.break_all_lines(Some(width));
        }
    }

    /// The size it takes up.
    pub fn size(&self) -> Size {
        Size::new(
            f64::from(self.layout.width()).ceil(),
            f64::from(self.layout.height()),
        )
    }

    /// The width of its longest word.
    pub fn narrowest(&self) -> f64 {
        self.widths.0
    }

    /// The width it has on one line.
    pub fn widest(&self) -> f64 {
        self.widths.1
    }

    /// The place between two letters nearest to a point.
    pub fn offset_at(&self, point: Point) -> usize {
        let y = point.y.clamp(0.0, (self.size().height - 1.0).max(0.0));
        Cursor::from_point(&self.layout, point.x as f32, y as f32).index()
    }

    /// The word at a point.
    pub fn word_at(&self, point: Point) -> Range<usize> {
        Selection::word_from_point(&self.layout, point.x as f32, point.y as f32).text_range()
    }

    /// The rectangles that show a range as selected.
    pub fn highlight(&self, range: Range<usize>) -> Vec<Rect> {
        draw::highlight(&self.layout, range)
    }

    /// Its lines, from the top.
    pub fn lines(&self) -> Vec<Line> {
        lines(&self.layout, self.length)
    }

    /// Paints it with its top left corner at `origin`.
    pub fn paint<S: PaintSink + ?Sized>(
        &self,
        painter: &mut Painter<'_, S>,
        origin: Point,
        color: &dyn Fn(Ink) -> Color,
    ) {
        draw::paint(&self.layout, painter, origin, color, &[]);
    }
}

/// The lines of a layout of `length` bytes. An empty text is shaped as a space, which isn't its own.
pub fn lines(layout: &Layout<Ink>, length: usize) -> Vec<Line> {
    layout
        .lines()
        .map(|line| {
            let metrics = line.metrics();
            let (top, bottom) = (
                f64::from(metrics.block_min_coord),
                f64::from(metrics.block_max_coord),
            );
            let left = f64::from(metrics.offset + metrics.inline_min_coord);
            let mut x = left;
            let mut clusters = Vec::new();
            for cluster in line
                .runs()
                .flat_map(|run| run.visual_clusters().collect::<Vec<_>>())
            {
                let end = x + f64::from(cluster.advance());
                let range = cluster.text_range();
                if range.end <= length {
                    clusters.push((range, Rect::new(x, top, end, bottom)));
                }
                x = end;
            }
            clusters.sort_by_key(|(range, _)| range.start);
            Line {
                range: line.text_range().start.min(length)..line.text_range().end.min(length),
                rect: Rect::new(left, top, x, bottom),
                clusters,
            }
        })
        .collect()
}
