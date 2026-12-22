//! A vector path, as SVG's path data and the canvas's `fill()` say one: moves, lines, cubic curves, and closes, filled
//! by a rule and stroked by a width.

use crate::{Color, Point};

/// One command of a path, in window units.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Segment {
    /// SVG's `M`: starts a new outline here.
    Move(Point),
    /// `L`: a straight line to here.
    Line(Point),
    /// `C`: a cubic curve, by its two control points, to its end.
    Cubic(Point, Point, Point),
    /// `Z`: back to where the outline started.
    Close,
}

/// Which places are inside a path whose outlines cross or nest, as SVG's `fill-rule` says it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum FillRule {
    /// `nonzero`: inside where the outlines wind around it, either way, unequal times.
    #[default]
    NonZero,
    /// `evenodd`: inside where a ray from it crosses an odd number of outlines, so a nested one is a hole.
    EvenOdd,
}

/// A line along a path, half its width to each side: SVG's `stroke` and `stroke-width`, with round joins, and with
/// SVG's own `butt` ends, which stop where an open outline does.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stroke {
    /// How wide, in window units.
    pub width: f32,
    /// The color.
    pub color: Color,
}

/// How a path is painted: a fill by a rule, a stroke along it, or both, the stroke over the fill.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Paint {
    /// The fill's color, where it is filled.
    pub fill: Option<Color>,
    /// Which places the fill covers.
    pub rule: FillRule,
    /// The line along it, where it has one.
    pub stroke: Option<Stroke>,
}

impl Paint {
    /// A fill in one color, by a rule.
    pub const fn fill(color: Color, rule: FillRule) -> Self {
        Self {
            fill: Some(color),
            rule,
            stroke: None,
        }
    }

    /// A line along it, and no fill.
    pub const fn stroke(width: f32, color: Color) -> Self {
        Self {
            fill: None,
            rule: FillRule::NonZero,
            stroke: Some(Stroke { width, color }),
        }
    }
}

/// A path: outlines made of segments, each starting with a move.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Path {
    segments: Vec<Segment>,
}

/// One outline of a path, its curves cut into lines.
#[derive(Clone, Debug, PartialEq)]
pub struct Outline {
    /// The places its lines go through, two at least.
    pub points: Vec<Point>,
    /// Whether it was closed, so that a stroke goes back to where it started. A fill does so either way.
    pub is_closed: bool,
}

impl Outline {
    /// Its lines, each from one place to the next, and the one back to the start where it is closed.
    pub fn lines(&self) -> impl Iterator<Item = (Point, Point)> {
        let back = self.points.last().zip(self.points.first());
        let back = back.filter(|_| self.is_closed);
        let ends = self.points.iter().zip(self.points.iter().skip(1));
        ends.chain(back).map(|(from, to)| (*from, *to))
    }
}

impl Path {
    /// An empty path.
    pub const fn new() -> Self {
        Self {
            segments: Vec::new(),
        }
    }

    /// The path of these segments, as a table of icons states them. Each outline starts with a move.
    pub fn of(segments: &[Segment]) -> Self {
        Self {
            segments: segments.to_vec(),
        }
    }

    /// Starts an outline at a place.
    #[must_use]
    pub fn move_to(mut self, at: Point) -> Self {
        self.segments.push(Segment::Move(at));
        self
    }

    /// A line to a place. An outline not started with a move starts at the first place it names.
    #[must_use]
    pub fn line_to(mut self, at: Point) -> Self {
        self.starts(at);
        self.segments.push(Segment::Line(at));
        self
    }

    /// A cubic curve to `to`, by two control points.
    #[must_use]
    pub fn cubic_to(mut self, one: Point, two: Point, to: Point) -> Self {
        self.starts(one);
        self.segments.push(Segment::Cubic(one, two, to));
        self
    }

    /// Closes the outline.
    #[must_use]
    pub fn close(mut self) -> Self {
        if !self.segments.is_empty() {
            self.segments.push(Segment::Close);
        }
        self
    }

    /// Its segments, each outline starting with a move.
    pub fn segments(&self) -> &[Segment] {
        &self.segments
    }

    /// The same path scaled by `scale` about the origin and then moved by `by`, as an icon drawn in a 16-unit box is
    /// placed at a size.
    #[must_use]
    pub fn placed(&self, scale: f32, by: Point) -> Self {
        let at = |p: Point| Point::new(p.x * scale + by.x, p.y * scale + by.y);
        let segments = self.segments.iter().map(|segment| match *segment {
            Segment::Move(p) => Segment::Move(at(p)),
            Segment::Line(p) => Segment::Line(at(p)),
            Segment::Cubic(one, two, to) => Segment::Cubic(at(one), at(two), at(to)),
            Segment::Close => Segment::Close,
        });
        Self {
            segments: segments.collect(),
        }
    }

    /// Its outlines, each curve cut into straight lines no farther than `tolerance` from it. An outline of fewer than
    /// two places is left out: it covers nothing, filled or stroked.
    pub fn outlines(&self, tolerance: f32) -> Vec<Outline> {
        let mut all = Vec::new();
        let mut now: Vec<Point> = Vec::new();
        let mut end = |now: &mut Vec<Point>, is_closed| {
            let points = std::mem::take(now);
            if points.len() >= 2 {
                all.push(Outline { points, is_closed });
            }
        };
        for segment in &self.segments {
            match *segment {
                Segment::Move(at) => {
                    end(&mut now, false);
                    now.push(at);
                }
                Segment::Line(at) => now.push(at),
                Segment::Cubic(one, two, to) => {
                    let from = now.last().copied().unwrap_or(one);
                    flatten(from, one, two, to, tolerance, &mut now);
                }
                Segment::Close => {
                    let start = now.first().copied();
                    end(&mut now, true);
                    // A segment after a close goes on from where the outline started, as SVG's does.
                    now.extend(start);
                }
            }
        }
        end(&mut now, false);
        all
    }

    /// The smallest box around every place it names, control points included, or `None` for an empty path.
    pub fn bounds(&self) -> Option<crate::Rect> {
        let mut points = self.segments.iter().flat_map(|segment| match *segment {
            Segment::Move(p) | Segment::Line(p) => vec![p],
            Segment::Cubic(one, two, to) => vec![one, two, to],
            Segment::Close => Vec::new(),
        });
        let first = points.next()?;
        let mut rect = crate::Rect::new(first.x, first.y, first.x, first.y);
        for p in points {
            rect = crate::Rect::new(
                rect.left.min(p.x),
                rect.top.min(p.y),
                rect.right.max(p.x),
                rect.bottom.max(p.y),
            );
        }
        Some(rect)
    }
}

/// Cuts a cubic curve into lines, by as many even steps as keep each within `tolerance` of the curve: the bound on
/// a cubic's distance from its chord, from its control points' second differences.
fn flatten(from: Point, one: Point, two: Point, to: Point, tolerance: f32, into: &mut Vec<Point>) {
    let second = |a: Point, b: Point, c: Point| {
        let (x, y) = (a.x - 2.0 * b.x + c.x, a.y - 2.0 * b.y + c.y);
        (x * x + y * y).sqrt()
    };
    let most = second(from, one, two).max(second(one, two, to));
    let steps = ((0.75 * most / tolerance.max(0.01)).sqrt().ceil() as usize).clamp(1, 64);
    for step in 1..=steps {
        let t = step as f32 / steps as f32;
        let u = 1.0 - t;
        let (a, b, c, d) = (u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t);
        into.push(Point::new(
            a * from.x + b * one.x + c * two.x + d * to.x,
            a * from.y + b * one.y + c * two.y + d * to.y,
        ));
    }
}

impl Path {
    fn starts(&mut self, at: Point) {
        if self.segments.is_empty() {
            self.segments.push(Segment::Move(at));
        }
    }
}
