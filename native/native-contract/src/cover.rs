//! How much of each pixel a path covers, by the contract's own count, which no backend's rasterizer has a part in:
//! each row of pixels is crossed by a few lines, and what of each line is inside is added up.

use super::screen::Area;
use native_surface::{Color, FillRule, Outline, Paint, Path, Point, Rect};

/// How far a curve's lines may be from it.
const TOLERANCE: f32 = 0.05;
/// How many lines cross each row of pixels.
const LINES: usize = 8;
/// How far off one pixel may be, of all of it: a row's lines miss up to an eighth of what a level edge covers.
const NEAR: f32 = 0.2;
/// How far off all that is covered may be: this part of it, and this many pixels.
const TOTAL: (f32, f32) = (0.03, 0.5);
/// The most pixels' worth of a path that may come out unasked: what a line and the pixels beside it disagree on.
pub(super) const STRAY: f32 = 1.0;

/// One of the two things a path is painted by: its fill, or the line along it.
pub(super) struct Part {
    pub color: Color,
    /// Which places a fill covers, or how wide the line is.
    shape: Shape,
}

enum Shape {
    Fill(FillRule),
    Line(f32),
}

/// What a path is painted by, in its order.
pub(super) fn parts(paint: &Paint) -> impl Iterator<Item = Part> {
    let fill = paint.fill.map(|color| Part {
        color,
        shape: Shape::Fill(paint.rule),
    });
    let line = paint.stroke.map(|line| Part {
        color: line.color,
        shape: Shape::Line(line.width),
    });
    fill.into_iter().chain(line)
}

/// A stretch of a line across, and how much of its color is there.
type Span = (f32, f32, f32);

impl Part {
    /// Whether an area covers each pixel as this part of a path does, where it shows, in its color.
    pub fn is_painted(&self, area: &Area, path: &Path, shown: &Rect) -> bool {
        let Some(place) = self.place(path) else {
            return area.triangles.is_empty();
        };
        let place = around(area).map_or(place, |it| it.join(place));
        let asked = self.covered(path, &place, shown);
        let drawn = covered(area, self.color, &place, shown);
        let (all, out) = (asked.iter().sum::<f32>(), drawn.iter().sum::<f32>());
        area.triangles.iter().all(|(_, ink)| self.is_like(*ink))
            && asked.iter().zip(&drawn).all(|(a, b)| (a - b).abs() <= NEAR)
            && (all - out).abs() <= all * TOTAL.0 + TOTAL.1
    }

    /// How many pixels' worth of a path shows.
    pub fn shows(&self, path: &Path, shown: &Rect) -> f32 {
        let place = self.place(path);
        place.map_or(0.0, |it| self.covered(path, &it, shown).iter().sum())
    }

    /// The box that nothing of it reaches out of.
    fn place(&self, path: &Path) -> Option<Rect> {
        let reach = match self.shape {
            Shape::Fill(_) => 0.0,
            Shape::Line(width) => width / 2.0,
        };
        path.bounds().map(|it| it.inset(-reach, -reach))
    }

    fn covered(&self, path: &Path, place: &Rect, shown: &Rect) -> Vec<f32> {
        let outlines = path.outlines(TOLERANCE);
        pixels(place, shown, |y| match self.shape {
            Shape::Fill(rule) => inside(&outlines, rule, y),
            Shape::Line(width) => united(along(&outlines, width / 2.0, y)),
        })
    }

    /// Whether what covers a pixel in part is this color, let through: the fainter, the less is left of what it was.
    fn is_like(&self, ink: Color) -> bool {
        let part =
            |one: u8, other: u8| f32::from(one.abs_diff(other)) * f32::from(ink.parts()[3]) / 255.0;
        let mut both = self.color.parts().into_iter().zip(ink.parts()).take(3);
        both.all(|(one, other)| part(one, other) <= 2.0)
    }
}

/// How many pixels' worth of an area shows, in whatever color.
pub(super) fn stray(area: &Area, shown: &Rect) -> f32 {
    let ink = Color::new(0, 0, 0);
    around(area).map_or(0.0, |place| covered(area, ink, &place, shown).iter().sum())
}

fn covered(area: &Area, ink: Color, place: &Rect, shown: &Rect) -> Vec<f32> {
    let whole = f32::from(ink.parts()[3].max(1));
    pixels(place, shown, |y| {
        let spans = area.triangles.iter().filter_map(|(corners, color)| {
            let (left, right) = across(corners, y)?;
            Some((left, right, f32::from(color.parts()[3]) / whole))
        });
        united(spans.collect())
    })
}

/// The box around an area.
pub(super) fn around(area: &Area) -> Option<Rect> {
    let places = area.triangles.iter().flat_map(|(corners, _)| corners);
    let boxes = places.map(|it| Rect::new(it.x, it.y, it.x, it.y));
    boxes.reduce(|all, it| all.join(it))
}

/// How much of each pixel of a place the spans on its lines cover, for those that show whole.
fn pixels(place: &Rect, shown: &Rect, mut spans: impl FnMut(f32) -> Vec<Span>) -> Vec<f32> {
    let left = place.left.floor().max(shown.left.ceil());
    let top = place.top.floor().max(shown.top.ceil());
    let count = |from: f32, to: f32| (to - from).max(0.0) as usize;
    let wide = count(left, place.right.ceil().min(shown.right.floor()));
    let high = count(top, place.bottom.ceil().min(shown.bottom.floor()));
    let mut all = vec![0.0; wide * high];
    if wide == 0 {
        return all;
    }
    for (row, pixels) in all.chunks_exact_mut(wide).enumerate() {
        for line in 0..LINES {
            let y = top + row as f32 + (line as f32 + 0.5) / LINES as f32;
            for (from, to, share) in spans(y) {
                let (from, to) = ((from - left).max(0.0), (to - left).min(wide as f32));
                let touched = pixels.iter_mut().enumerate();
                let touched = touched.take(count(0.0, to.ceil())).skip(from as usize);
                for (x, pixel) in touched {
                    let own = to.min(x as f32 + 1.0) - from.max(x as f32);
                    *pixel += own.max(0.0) * share / LINES as f32;
                }
            }
        }
    }
    all
}

/// Where a line across meets a line between two places, from one side of it to the other.
fn meets(a: Point, b: Point, y: f32) -> Option<f32> {
    ((a.y <= y) != (b.y <= y)).then(|| a.x + (y - a.y) / (b.y - a.y) * (b.x - a.x))
}

/// What of a line across is inside a shape without a dent.
fn across(corners: &[Point], y: f32) -> Option<(f32, f32)> {
    let ends = corners.iter().zip(corners.iter().cycle().skip(1));
    let met = ends.filter_map(|(a, b)| meets(*a, *b, y));
    met.fold(None, |all: Option<(f32, f32)>, x| {
        Some(all.map_or((x, x), |(from, to)| (from.min(x), to.max(x))))
    })
}

/// What of a line across a rule says is inside, by how often the outlines wind around it.
fn inside(outlines: &[Outline], rule: FillRule, y: f32) -> Vec<Span> {
    let ends = |it: &Outline| -> Vec<(Point, Point)> {
        let points = &it.points;
        let next = points.iter().cycle().skip(1);
        points.iter().zip(next).map(|(a, b)| (*a, *b)).collect()
    };
    let met = outlines.iter().flat_map(ends);
    let met = met.filter_map(|(a, b)| Some((meets(a, b, y)?, if b.y > a.y { 1 } else { -1 })));
    let mut met: Vec<(f32, i32)> = met.collect();
    met.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut winding = 0;
    let spans = met.windows(2).filter_map(|pair| {
        winding += pair[0].1;
        let is_inside = match rule {
            FillRule::NonZero => winding != 0,
            FillRule::EvenOdd => winding % 2 != 0,
        };
        is_inside.then_some((pair[0].0, pair[1].0, 1.0))
    });
    spans.collect()
}

/// What of a line across is within `half` of the outlines: beside each of their lines, and around each place where two
/// of them join. An open one's ends are cut off straight.
fn along(outlines: &[Outline], half: f32, y: f32) -> Vec<Span> {
    let mut spans = Vec::new();
    for outline in outlines {
        for (a, b) in outline.lines() {
            let (dx, dy) = (b.x - a.x, b.y - a.y);
            let long = dx.hypot(dy);
            if long > 0.0 {
                let (x, y0) = (-dy / long * half, dx / long * half);
                let sides = [
                    Point::new(a.x + x, a.y + y0),
                    Point::new(b.x + x, b.y + y0),
                    Point::new(b.x - x, b.y - y0),
                    Point::new(a.x - x, a.y - y0),
                ];
                spans.extend(across(&sides, y).map(|(from, to)| (from, to, 1.0)));
            }
        }
        let ends = usize::from(!outline.is_closed);
        let joins = outline.points.iter().skip(ends);
        for at in joins.take(outline.points.len() - 2 * ends) {
            let far = half * half - (y - at.y) * (y - at.y);
            if far > 0.0 {
                spans.push((at.x - far.sqrt(), at.x + far.sqrt(), 1.0));
            }
        }
    }
    spans
}

/// Spans of as much color, joined where they meet, so that what is covered twice counts once.
fn united(mut spans: Vec<Span>) -> Vec<Span> {
    spans.sort_by(|a, b| a.2.total_cmp(&b.2).then(a.0.total_cmp(&b.0)));
    let mut all: Vec<Span> = Vec::with_capacity(spans.len());
    for span in spans {
        match all.last_mut() {
            Some(last) if last.2.to_bits() == span.2.to_bits() && span.0 <= last.1 => {
                last.1 = last.1.max(span.1);
            }
            _ => all.push(span),
        }
    }
    all
}

#[cfg(test)]
mod tests {
    use super::parts;
    use native_surface::{Color, FillRule, Paint, Path, Point, Rect};
    use std::f32::consts::PI;

    fn circle(radius: f32, path: Path) -> Path {
        let p = |x: f32, y: f32| Point::new(20.3 + x * radius, 20.7 + y * radius);
        let k = 0.552_284_8;
        path.move_to(p(1.0, 0.0))
            .cubic_to(p(1.0, k), p(k, 1.0), p(0.0, 1.0))
            .cubic_to(p(-k, 1.0), p(-1.0, k), p(-1.0, 0.0))
            .cubic_to(p(-1.0, -k), p(-k, -1.0), p(0.0, -1.0))
            .cubic_to(p(k, -1.0), p(1.0, -k), p(1.0, 0.0))
            .close()
    }

    /// The count that backends are held to is held to areas known by hand, with no backend there.
    #[test]
    fn a_circle_and_a_ring_cover_what_their_radii_say() {
        let ink = Color::new(0, 0, 0);
        let disc = circle(8.0, Path::new());
        let ring = circle(6.5, disc.clone());
        let known = [
            (&disc, Paint::fill(ink, FillRule::NonZero), PI * 64.0),
            (
                &ring,
                Paint::fill(ink, FillRule::EvenOdd),
                PI * (64.0 - 42.25),
            ),
            (
                &disc,
                Paint::stroke(1.5, ink),
                PI * (8.75 * 8.75 - 7.25 * 7.25),
            ),
        ];
        let shown = Rect::new(0.0, 0.0, 40.0, 40.0);
        for (path, paint, area) in known {
            let found: f32 = parts(&paint).map(|it| it.shows(path, &shown)).sum();
            assert!((found - area).abs() < area * 0.01, "{found}, not {area}");
        }
    }
}
