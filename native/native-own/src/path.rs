//! A vector path, filled by scanlines and stroked by a quad along each line, as triangles a painter would be told.

use native_toolkit::contract::{Area, Ink};
use native_toolkit::{FillRule, Paint, Path, Point};

/// How far a curve's lines may be from it.
const TOLERANCE: f32 = 0.05;
/// How high each band of a fill is.
const BAND: f32 = 0.25;

/// The triangles of a path's fill, then of its stroke.
pub fn paint(path: &Path, paint: Paint) -> Vec<Ink> {
    let outlines = path.outlines(TOLERANCE);
    let mut all = Vec::new();
    if let Some(color) = paint.fill {
        all.push(Ink::Path(Area {
            triangles: fill(&outlines, paint.rule),
            color,
        }));
    }
    if let Some(stroke) = paint.stroke {
        all.push(Ink::Path(Area {
            triangles: stroke_of(&outlines, stroke.width),
            color: stroke.color,
        }));
    }
    all
}

/// Each band's spans that the rule says are inside, at the band's middle, as two triangles each.
fn fill(outlines: &[Vec<Point>], rule: FillRule) -> Vec<[Point; 3]> {
    let ys = outlines.iter().flatten().map(|it| it.y);
    let (top, bottom) = ys.fold((f32::MAX, f32::MIN), |(lo, hi), y| (lo.min(y), hi.max(y)));
    let mut triangles = Vec::new();
    let mut y = top;
    while y < bottom {
        let middle = y + BAND / 2.0;
        // Where each edge crosses the middle, and which way it winds.
        let mut crossings: Vec<(f32, i32)> = Vec::new();
        for outline in outlines {
            for (a, b) in outline.iter().zip(outline.iter().cycle().skip(1)) {
                if (a.y <= middle) != (b.y <= middle) {
                    let x = a.x + (middle - a.y) / (b.y - a.y) * (b.x - a.x);
                    crossings.push((x, if b.y > a.y { 1 } else { -1 }));
                }
            }
        }
        crossings.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut winding = 0;
        for pair in crossings.windows(2) {
            winding += pair[0].1;
            let is_in = match rule {
                FillRule::NonZero => winding != 0,
                FillRule::EvenOdd => winding % 2 != 0,
            };
            if is_in {
                let (left, right, low) = (pair[0].0, pair[1].0, y + BAND);
                let corners = [
                    Point::new(left, y),
                    Point::new(right, y),
                    Point::new(right, low),
                    Point::new(left, low),
                ];
                triangles.push([corners[0], corners[1], corners[2]]);
                triangles.push([corners[0], corners[2], corners[3]]);
            }
        }
        y += BAND;
    }
    triangles
}

/// A quad along each line of each outline, `width` wide.
fn stroke_of(outlines: &[Vec<Point>], width: f32) -> Vec<[Point; 3]> {
    let mut triangles = Vec::new();
    for outline in outlines {
        for (a, b) in outline.iter().zip(outline.iter().cycle().skip(1)) {
            let (dx, dy) = (b.x - a.x, b.y - a.y);
            let long = (dx * dx + dy * dy).sqrt();
            if long == 0.0 {
                continue;
            }
            let (nx, ny) = (-dy / long * width / 2.0, dx / long * width / 2.0);
            let corners = [
                Point::new(a.x + nx, a.y + ny),
                Point::new(b.x + nx, b.y + ny),
                Point::new(b.x - nx, b.y - ny),
                Point::new(a.x - nx, a.y - ny),
            ];
            triangles.push([corners[0], corners[1], corners[2]]);
            triangles.push([corners[0], corners[2], corners[3]]);
        }
    }
    triangles
}
