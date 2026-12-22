//! A vector path as egui draws it: by how much of each physical pixel it covers, as egui's own letters are drawn, and by
//! the same rasterizer. egui's tessellator fills convex shapes alone.
//!
//! What is covered alike along a row of pixels is one box of a mesh in the path's color, let through by that much, so
//! nothing is kept from frame to frame: no texture, and nothing to do anew when a path moves, or its color or the
//! window's scale changes.
//!
//! It costs by the pixels in the box of the path that shows, the window's at most, four bytes each while it's counted,
//! and by its curves. The 80 icons of a list take 1.1 ms of each frame at a scale of 1 and 1.7 at 2, and one path as high
//! as a 4K window 13 to 19, filled and stroked (this crate's stress tests): one that large, in every frame, would call
//! for keeping its mesh.
//!
//! What is out of sight is cut away before anything is counted, as rasterizers cull a curve by the box of its control
//! points: a straight line takes its place, which winds around what shows as the curve does. A curve that is partly in
//! sight is halved until each half is either out of it or within [`ROOM`] pixels, so that a path costs by its segments
//! and by what shows, however far it goes. A line is drawn [`WIDEST`] pixels wide at most, and a path with a coordinate
//! that isn't finite isn't drawn.

use crate::shaped::color;
use eframe::egui::epaint::Mesh;
use eframe::egui::{Painter, Rect, Shape, pos2};
use native_toolkit::{Color, FillRule, Paint, Path, Segment, Stroke};
use vello_cpu::color::palette::css::WHITE;
use vello_cpu::kurbo::{self, Affine, BezPath, Cap, Join, ParamCurve, PathEl, PathSeg, StrokeOpts};
use vello_cpu::peniko::Fill;
use vello_cpu::{Pixmap, RenderContext, RenderSettings, Resources};

/// How far a curve's lines may be from it, in physical pixels. The rasterizer's own cut, a quarter of a pixel, takes a
/// fortieth off an icon's disc.
const TOLERANCE: f64 = 0.02;

/// How far beyond what shows a path is kept as it is, in physical pixels.
const ROOM: f64 = 4096.0;

/// The widest line, in physical pixels.
const WIDEST: f64 = 65536.0;

/// How often a segment is halved at most: from the largest `f32` at any scale to less than [`ROOM`].
const HALVINGS: u32 = 140;

/// What counts pixels, one for a frame's paths: made anew for each, a list's icons take up to a tenth longer.
pub struct Raster {
    context: RenderContext,
    resources: Resources,
    pixels: Pixmap,
}

impl Default for Raster {
    fn default() -> Self {
        let settings = RenderSettings {
            // On this thread, whatever another crate asks of the rasterizer.
            num_threads: 0,
            ..RenderSettings::default()
        };
        Self {
            context: RenderContext::new_with(1, 1, settings),
            resources: Resources::new(),
            pixels: Pixmap::new(1, 1),
        }
    }
}

impl Raster {
    /// Paints a path, where any of it shows.
    pub fn paint(&mut self, painter: &Painter, path: &Path, paint: Paint) {
        let scale = painter.pixels_per_point();
        let Some(bounds) = path.bounds() else {
            return;
        };
        let bounds = Rect::from_min_max(
            pos2(bounds.left, bounds.top),
            pos2(bounds.right, bounds.bottom),
        );
        let shown = painter.clip_rect().intersect(painter.ctx().content_rect());
        let curves = curves(path);
        if !curves.is_finite() {
            return;
        }
        let mut add = |ink, line: Option<Stroke>| {
            let reach = line.map_or(0.0, |it| it.width / 2.0);
            let area = bounds.expand(reach).intersect(shown) * scale;
            let area = Rect::from_min_max(area.min.floor(), area.max.ceil());
            if area.is_positive() {
                let boxes = self.covered(&curves, paint.rule, line, scale, area);
                if !boxes.is_empty() {
                    painter.add(mesh(&boxes, ink, scale));
                }
            }
        };
        if let Some(ink) = paint.fill {
            add(ink, None);
        }
        if let Some(line) = paint.stroke {
            add(line.color, Some(line));
        }
    }

    /// What a path's fill covers of an area, or the line along it where one is given: the runs of pixels that it
    /// covers alike, each with how much, of 255. The area and the runs are in whole pixels.
    fn covered(
        &mut self,
        curves: &BezPath,
        rule: FillRule,
        line: Option<Stroke>,
        scale: f32,
        area: Rect,
    ) -> Vec<(Rect, u8)> {
        let (width, height) = (area.width() as u16, area.height() as u16);
        let corner = (-f64::from(area.min.x), -f64::from(area.min.y));
        let placed = Affine::translate(corner) * Affine::scale(f64::from(scale));
        let sight = kurbo::Rect::new(0.0, 0.0, f64::from(width), f64::from(height));
        let mut curves = placed * curves;
        let mut inside = match rule {
            FillRule::NonZero => Fill::NonZero,
            FillRule::EvenOdd => Fill::EvenOdd,
        };
        if let Some(line) = line {
            let width = (f64::from(line.width) * f64::from(scale)).min(WIDEST);
            curves = cut(curves, sight.inflate(width, width), false);
            let line = kurbo::Stroke::new(width);
            let line = line.with_join(Join::Round).with_caps(Cap::Butt);
            curves = kurbo::stroke(curves, &line, &StrokeOpts::default(), TOLERANCE);
            inside = Fill::NonZero;
        } else {
            curves = cut(curves, sight, true);
        }
        let mut lines = BezPath::new();
        kurbo::flatten(curves, TOLERANCE, |it| lines.push(it));

        self.context.reset_and_resize(width, height);
        self.context.set_paint(WHITE);
        self.context.set_fill_rule(inside);
        self.context.fill_path(&lines);
        if self.pixels.capacity() < usize::from(width) * usize::from(height) {
            // The system hands out memory that is clear already, where growing would write all of it.
            self.pixels = Pixmap::new(width, height);
        }
        self.pixels.resize(width, height);
        self.context.flush();
        self.context.render(&mut self.pixels, &mut self.resources);

        let mut runs = Vec::new();
        let mut y = area.min.y;
        for row in self.pixels.data().chunks_exact(usize::from(width)) {
            let mut x = area.min.x;
            for run in row.chunk_by(|one, next| one.a == next.a) {
                let end = x + run.len() as f32;
                if run[0].a > 0 {
                    let place = Rect::from_min_max(pos2(x, y), pos2(end, y + 1.0));
                    runs.push((place, run[0].a));
                }
                x = end;
            }
            y += 1.0;
        }
        runs
    }
}

/// A path that covers what is in sight as this one does, and goes no farther than [`ROOM`] from it. A fill's open
/// outlines are closed first, since the line back may be in sight where neither of its ends is.
fn cut(path: BezPath, sight: kurbo::Rect, is_fill: bool) -> BezPath {
    let room = sight.inflate(ROOM, ROOM);
    let all = path.control_box();
    if room.contains_rect(all) {
        return path;
    }
    let mut kept = BezPath::new();
    let (mut start, mut last) = (kurbo::Point::ZERO, kurbo::Point::ZERO);
    let back = |kept: &mut BezPath, last, start| {
        near(
            PathSeg::Line(kurbo::Line::new(last, start)),
            sight,
            HALVINGS,
            kept,
        );
    };
    for element in path.elements() {
        let segment = match *element {
            PathEl::MoveTo(at) => {
                if is_fill && last != start {
                    back(&mut kept, last, start);
                }
                (start, last) = (at, at);
                kept.move_to(clamped(at, room));
                continue;
            }
            PathEl::ClosePath => {
                back(&mut kept, last, start);
                kept.close_path();
                last = start;
                continue;
            }
            PathEl::LineTo(to) => PathSeg::Line(kurbo::Line::new(last, to)),
            PathEl::QuadTo(one, to) => PathSeg::Quad(kurbo::QuadBez::new(last, one, to)),
            PathEl::CurveTo(one, two, to) => {
                PathSeg::Cubic(kurbo::CubicBez::new(last, one, two, to))
            }
        };
        near(segment, sight, HALVINGS, &mut kept);
        last = segment.end();
    }
    if is_fill && last != start {
        back(&mut kept, last, start);
    }
    kept
}

/// Adds a segment's pieces: those near what is in sight as they are, and a straight line for each that is out of it.
fn near(segment: PathSeg, sight: kurbo::Rect, halvings: u32, kept: &mut BezPath) {
    let room = sight.inflate(ROOM, ROOM);
    let curve = segment.to_cubic();
    let hull = kurbo::Rect::from_points(curve.p0, curve.p3);
    let hull = hull.union_pt(curve.p1).union_pt(curve.p2);
    if room.contains_rect(hull) {
        kept.push(segment.as_path_el());
    } else if halvings == 0 || !hull.overlaps(sight) {
        kept.line_to(clamped(segment.end(), room));
    } else {
        let (one, other) = match segment {
            PathSeg::Line(it) => halves(it, PathSeg::Line),
            PathSeg::Quad(it) => halves(it, PathSeg::Quad),
            PathSeg::Cubic(it) => halves(it, PathSeg::Cubic),
        };
        near(one, sight, halvings - 1, kept);
        near(other, sight, halvings - 1, kept);
    }
}

fn halves<C: ParamCurve>(curve: C, segment: fn(C) -> PathSeg) -> (PathSeg, PathSeg) {
    let (one, other) = curve.subdivide();
    (segment(one), segment(other))
}

fn clamped(at: kurbo::Point, room: kurbo::Rect) -> kurbo::Point {
    let x = at.x.clamp(room.x0, room.x1);
    kurbo::Point::new(x, at.y.clamp(room.y0, room.y1))
}

fn mesh(boxes: &[(Rect, u8)], ink: Color, scale: f32) -> Shape {
    let ink = color(ink);
    let mut mesh = Mesh::default();
    mesh.reserve_triangles(boxes.len() * 2);
    mesh.reserve_vertices(boxes.len() * 4);
    for (place, share) in boxes {
        let share = f32::from(*share) / 255.0;
        mesh.add_colored_rect(*place / scale, ink.gamma_multiply(share));
    }
    Shape::mesh(mesh)
}

/// The path as the rasterizer takes it: one that goes on after a close begins again where the closed outline started,
/// as SVG's does.
fn curves(path: &Path) -> BezPath {
    let place = |at: native_toolkit::Point| (f64::from(at.x), f64::from(at.y));
    let mut curves = BezPath::new();
    let (mut start, mut is_closed) = ((0.0, 0.0), false);
    for segment in path.segments() {
        if is_closed && !matches!(segment, Segment::Move(_) | Segment::Close) {
            curves.move_to(start);
        }
        is_closed = matches!(segment, Segment::Close);
        match *segment {
            Segment::Move(at) => {
                start = place(at);
                curves.move_to(start);
            }
            Segment::Line(at) => curves.line_to(place(at)),
            Segment::Cubic(one, two, to) => curves.curve_to(place(one), place(two), place(to)),
            Segment::Close => curves.close_path(),
        }
    }
    curves
}

#[cfg(test)]
mod tests {
    use super::{HALVINGS, ROOM, cut};
    use vello_cpu::kurbo::{BezPath, Rect};

    /// The largest coordinates there are, through what shows: the pieces are few, and none goes far.
    #[test]
    fn a_path_is_cut_to_what_shows_however_far_it_goes() {
        let far = f64::from(f32::MAX) * 2.0;
        let sight = Rect::new(0.0, 0.0, 100.0, 60.0);
        let mut path = BezPath::new();
        path.move_to((-far, -far));
        path.curve_to((far, far), (-far, far), (far, -far));
        path.line_to((-far, far));
        for is_fill in [true, false] {
            let kept = cut(path.clone(), sight, is_fill);
            let most = 3 * 8 * HALVINGS as usize;
            assert!(kept.elements().len() <= most, "{}", kept.elements().len());
            let room = sight.inflate(ROOM, ROOM);
            assert!(room.contains_rect(kept.control_box()));
        }
    }
}
