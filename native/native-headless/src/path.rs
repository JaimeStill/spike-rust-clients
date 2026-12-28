//! A vector path, filled by scanlines and stroked by a quad along each line and a disc at each join, as triangles a
//! painter would be told. It smooths nothing: they are the path's own shape, and how much of a pixel that covers is
//! the painter's to say.

use native_contract::{Area, Ink};
use native_surface::{Color, FillRule, Outline, Paint, Path, Point, Rect};
use std::f32::consts::TAU;

/// How far a curve's lines may be from it.
const TOLERANCE: f32 = 0.05;
/// How high each band of a fill is.
const BAND: f32 = 0.25;
/// How many corners stand for a join's circle.
const ROUND: usize = 16;

/// The paths of the last frame, each with its triangles, so that one that stays as it is isn't cut anew.
#[derive(Default)]
pub struct Kept(Vec<Cut>);

struct Cut {
    path: Path,
    paint: Paint,
    clip: Rect,
    inks: Vec<Ink>,
    /// Whether this frame asked for it.
    is_used: bool,
}

impl Kept {
    /// Forgets every path that the last frame didn't ask for.
    pub fn start_frame(&mut self) {
        self.0.retain_mut(|it| std::mem::take(&mut it.is_used));
    }

    /// What [`paint`] says of it.
    pub fn paint(&mut self, path: &Path, paint: Paint, clip: &Rect) -> Vec<Ink> {
        let is_it = |it: &&mut Cut| it.path == *path && it.paint == paint && it.clip == *clip;
        if let Some(cut) = self.0.iter_mut().find(is_it) {
            cut.is_used = true;
            return cut.inks.clone();
        }
        let inks = self::paint(path, paint, clip);
        self.0.push(Cut {
            path: path.clone(),
            paint,
            clip: *clip,
            inks: inks.clone(),
            is_used: true,
        });
        inks
    }
}

/// The triangles of a path's fill, as far down as `clip` shows it, then of its stroke.
fn paint(path: &Path, paint: Paint, clip: &Rect) -> Vec<Ink> {
    let outlines = path.outlines(TOLERANCE);
    let area = |triangles: Vec<[Point; 3]>, color: Color| {
        let triangles = triangles.into_iter().map(|it| (it, color)).collect();
        Ink::Path(Area { triangles })
    };
    let fill = paint
        .fill
        .map(|color| area(fill(&outlines, paint.rule, clip), color));
    let stroke = paint
        .stroke
        .map(|it| area(stroke_of(&outlines, it.width), it.color));
    fill.into_iter().chain(stroke).collect()
}

/// Each band's spans that the rule says are inside, at the band's middle, as two triangles each. A level edge ends a band,
/// or a wide one, as of a line of words, would be off by much of what little shows of a path that is scrolled away.
fn fill(outlines: &[Outline], rule: FillRule, clip: &Rect) -> Vec<[Point; 3]> {
    let ys = outlines.iter().flat_map(|it| &it.points).map(|it| it.y);
    let (top, bottom) = ys.fold((f32::MAX, f32::MIN), |(lo, hi), y| (lo.min(y), hi.max(y)));
    let (top, bottom) = (top.max(clip.top - BAND), bottom.min(clip.bottom));
    // Counted, and not added up: far from the window a band is less than `f32` can add.
    let bands = ((bottom - top) / BAND).ceil() as usize;
    let mut cuts: Vec<f32> = (0..=bands).map(|it| top + it as f32 * BAND).collect();
    for outline in outlines {
        let points = &outline.points;
        let edges = points.iter().zip(points.iter().cycle().skip(1));
        let level = edges.filter(|(a, b)| a.y == b.y && (a.x - b.x).abs() > 1.0);
        cuts.extend(level.map(|it| it.0.y).filter(|y| (top..bottom).contains(y)));
    }
    cuts.sort_by(f32::total_cmp);
    let mut triangles = Vec::new();
    for band in cuts.windows(2) {
        let (y, low) = (band[0], band[1]);
        let middle = y.midpoint(low);
        // Where each edge crosses the middle, and which way it winds.
        let mut crossings: Vec<(f32, i32)> = Vec::new();
        for outline in outlines {
            let points = &outline.points;
            for (a, b) in points.iter().zip(points.iter().cycle().skip(1)) {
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
                let (left, right) = (pair[0].0, pair[1].0);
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
    }
    triangles
}

/// A quad along each line of each outline, `width` wide, and a disc where two of them join.
fn stroke_of(outlines: &[Outline], width: f32) -> Vec<[Point; 3]> {
    let half = width / 2.0;
    let mut triangles = Vec::new();
    for outline in outlines {
        for (a, b) in outline.lines() {
            let (dx, dy) = (b.x - a.x, b.y - a.y);
            let long = dx.hypot(dy);
            if long == 0.0 {
                continue;
            }
            let (nx, ny) = (-dy / long * half, dx / long * half);
            let corners = [
                Point::new(a.x + nx, a.y + ny),
                Point::new(b.x + nx, b.y + ny),
                Point::new(b.x - nx, b.y - ny),
                Point::new(a.x - nx, a.y - ny),
            ];
            triangles.push([corners[0], corners[1], corners[2]]);
            triangles.push([corners[0], corners[2], corners[3]]);
        }
        let last = outline.points.len() - 1;
        for (index, at) in outline.points.iter().enumerate() {
            if !outline.is_closed && (index == 0 || index == last) {
                continue;
            }
            let rim = |step: usize| {
                let (sin, cos) = (TAU * step as f32 / ROUND as f32).sin_cos();
                Point::new(at.x + cos * half, at.y + sin * half)
            };
            triangles.extend((0..ROUND).map(|step| [*at, rim(step), rim(step + 1)]));
        }
    }
    triangles
}

#[cfg(test)]
mod tests {
    use super::*;

    fn corner(at: f32) -> Path {
        Path::default()
            .move_to(Point::new(at, at))
            .line_to(Point::new(at + 10.0, at))
            .line_to(Point::new(at, at + 10.0))
            .close()
    }

    const WINDOW: Rect = Rect {
        left: 0.0,
        top: 0.0,
        right: 100.0,
        bottom: 100.0,
    };

    #[test]
    fn a_path_in_another_color_is_another() {
        let mut kept = Kept::default();
        for color in [Color::new(1, 2, 3), Color::new(4, 5, 6)] {
            let painted = Paint::fill(color, FillRule::NonZero);
            let inks = kept.paint(&corner(0.0), painted, &WINDOW);
            assert_eq!(inks, paint(&corner(0.0), painted, &WINDOW));
        }
    }

    #[test]
    fn a_path_that_a_frame_leaves_out_is_forgotten() {
        let mut kept = Kept::default();
        let painted = Paint::fill(Color::new(1, 2, 3), FillRule::NonZero);
        for frame in 0..5_u8 {
            kept.start_frame();
            kept.paint(&corner(f32::from(frame)), painted, &WINDOW);
            kept.paint(&corner(50.0), painted, &WINDOW);
        }
        kept.start_frame();
        assert_eq!(kept.0.len(), 2, "those of the last frame");
    }
}
