//! A vector path as egui draws it: by how much of each physical pixel it covers, as egui's own letters are drawn, and by
//! the same rasterizer. egui's tessellator fills convex shapes alone.
//!
//! What is covered alike along a row of pixels is one box of a mesh in the path's color, let through by that much, so
//! nothing is kept from frame to frame: no texture, and nothing to do anew when a path moves, or its color or the
//! window's scale changes.
//!
//! It costs by the pixels in the box of the path that shows, the window's at most, four bytes each while it's counted,
//! and by its curves. Fifty icons take a millisecond of each frame at a scale of 2, and a path as large as a 4K window
//! five for its fill and as much for its line (this crate's stress tests): one that large, in every frame, would call
//! for keeping its mesh.

use crate::shaped::color;
use eframe::egui::epaint::Mesh;
use eframe::egui::{Painter, Rect, Shape, pos2};
use native_toolkit::{Color, FillRule, Paint, Path, Segment, Stroke};
use vello_cpu::color::palette::css::WHITE;
use vello_cpu::kurbo::{self, Affine, BezPath, Cap, Join, StrokeOpts};
use vello_cpu::peniko::Fill;
use vello_cpu::{Pixmap, RenderContext, RenderSettings, Resources};

/// How far a curve's lines may be from it, in physical pixels. The rasterizer's own cut, a quarter of a pixel, takes a
/// fortieth off an icon's disc.
const TOLERANCE: f64 = 0.02;

/// Paints a path.
pub fn paint(painter: &Painter, path: &Path, paint: Paint) {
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
    let add = |ink, line: Option<Stroke>| {
        let reach = line.map_or(0.0, |it| it.width / 2.0);
        let area = bounds.expand(reach).intersect(shown) * scale;
        let area = Rect::from_min_max(area.min.floor(), area.max.ceil());
        if area.is_positive() {
            let boxes = covered(&curves, paint.rule, line, scale, area);
            painter.add(mesh(&boxes, ink, scale));
        }
    };
    if let Some(ink) = paint.fill {
        add(ink, None);
    }
    if let Some(line) = paint.stroke {
        add(line.color, Some(line));
    }
}

/// What a path's fill covers of an area, or the line along it where one is given: the runs of pixels that it covers
/// alike, each with how much, of 255. The area and the runs are in whole pixels.
fn covered(
    curves: &BezPath,
    rule: FillRule,
    line: Option<Stroke>,
    scale: f32,
    area: Rect,
) -> Vec<(Rect, u8)> {
    let (width, height) = (area.width() as u16, area.height() as u16);
    let settings = RenderSettings {
        // On this thread, whatever another crate asks of the rasterizer.
        num_threads: 0,
        ..RenderSettings::default()
    };
    let corner = (-f64::from(area.min.x), -f64::from(area.min.y));
    let placed = Affine::translate(corner) * Affine::scale(f64::from(scale));
    let mut curves = placed * curves;
    let mut inside = match rule {
        FillRule::NonZero => Fill::NonZero,
        FillRule::EvenOdd => Fill::EvenOdd,
    };
    if let Some(line) = line {
        let line = kurbo::Stroke::new(f64::from(line.width * scale));
        let line = line.with_join(Join::Round).with_caps(Cap::Butt);
        curves = kurbo::stroke(curves, &line, &StrokeOpts::default(), TOLERANCE);
        inside = Fill::NonZero;
    }
    let mut lines = BezPath::new();
    kurbo::flatten(curves, TOLERANCE, |it| lines.push(it));

    let mut context = RenderContext::new_with(width, height, settings);
    context.set_paint(WHITE);
    context.set_fill_rule(inside);
    context.fill_path(&lines);
    let mut pixels = Pixmap::new(width, height);
    context.flush();
    context.render(&mut pixels, &mut Resources::new());

    let mut runs = Vec::new();
    let mut y = area.min.y;
    for row in pixels.data().chunks_exact(usize::from(width)) {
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
