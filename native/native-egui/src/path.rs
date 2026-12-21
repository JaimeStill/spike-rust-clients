//! A vector path as egui draws it: lyon tessellates its fill by the rule it names, and its stroke, into triangles,
//! since egui's own tessellator fills convex shapes alone. egui smooths the edges of what it tessellates itself, and
//! not of a mesh, so a fill's outlines are drawn again as one physical pixel's line of egui's own, which it smooths.

use crate::shaped::color;
use eframe::egui::epaint::{Mesh, PathShape, Vertex, WHITE_UV};
use eframe::egui::{Painter, Pos2, Shape, Stroke as Line, pos2};
use lyon_tessellation::math::point;
use lyon_tessellation::path::Path as Outline;
use lyon_tessellation::{
    BuffersBuilder, FillOptions, FillRule as Rule, FillTessellator, FillVertex, LineJoin,
    StrokeOptions, StrokeTessellator, StrokeVertex, VertexBuffers,
};
use native_toolkit::{Color, FillRule, Paint, Path, Segment};

/// How far a curve's lines may be from it, in window units.
const TOLERANCE: f32 = 0.05;

/// Paints a path.
pub fn paint(painter: &Painter, path: &Path, paint: Paint) {
    let outline = outline(path);
    let pixel = 1.0 / painter.pixels_per_point();
    if let Some(fill) = paint.fill {
        let rule = match paint.rule {
            FillRule::NonZero => Rule::NonZero,
            FillRule::EvenOdd => Rule::EvenOdd,
        };
        let options = FillOptions::tolerance(TOLERANCE).with_fill_rule(rule);
        let mut buffers: VertexBuffers<Pos2, u32> = VertexBuffers::new();
        let mut builder = BuffersBuilder::new(&mut buffers, |it: FillVertex<'_>| {
            pos2(it.position().x, it.position().y)
        });
        if FillTessellator::new()
            .tessellate_path(&outline, &options, &mut builder)
            .is_ok()
        {
            painter.add(mesh(buffers, fill));
            for points in path.outlines(TOLERANCE) {
                let points = points.into_iter().map(|it| pos2(it.x, it.y)).collect();
                let edge = Line::new(pixel, color(fill));
                painter.add(Shape::Path(PathShape::closed_line(points, edge)));
            }
        }
    }
    if let Some(stroke) = paint.stroke {
        let options = StrokeOptions::tolerance(TOLERANCE)
            .with_line_width(stroke.width)
            .with_line_join(LineJoin::Round);
        let mut buffers: VertexBuffers<Pos2, u32> = VertexBuffers::new();
        let mut builder = BuffersBuilder::new(&mut buffers, |it: StrokeVertex<'_, '_>| {
            pos2(it.position().x, it.position().y)
        });
        if StrokeTessellator::new()
            .tessellate_path(&outline, &options, &mut builder)
            .is_ok()
        {
            painter.add(mesh(buffers, stroke.color));
        }
    }
}

fn mesh(buffers: VertexBuffers<Pos2, u32>, ink: Color) -> Shape {
    let ink = color(ink);
    let vertices = buffers.vertices.into_iter().map(|pos| Vertex {
        pos,
        uv: WHITE_UV,
        color: ink,
    });
    Shape::mesh(Mesh {
        indices: buffers.indices,
        vertices: vertices.collect(),
        ..Mesh::default()
    })
}

/// The path as lyon's: each outline begun with its move, and one that goes on after a close begun again where the
/// closed one started, as SVG's does.
fn outline(path: &Path) -> Outline {
    let mut builder = Outline::builder();
    let (mut open, mut start) = (false, None);
    let begin = |builder: &mut lyon_tessellation::path::path::Builder, open: &mut bool, at| {
        if !*open {
            builder.begin(at);
            *open = true;
        }
    };
    for segment in path.segments() {
        match *segment {
            Segment::Move(at) => {
                if open {
                    builder.end(false);
                    open = false;
                }
                let at = point(at.x, at.y);
                start = Some(at);
                begin(&mut builder, &mut open, at);
            }
            Segment::Line(at) => {
                begin(&mut builder, &mut open, start.unwrap_or(point(at.x, at.y)));
                builder.line_to(point(at.x, at.y));
            }
            Segment::Cubic(one, two, to) => {
                begin(
                    &mut builder,
                    &mut open,
                    start.unwrap_or(point(one.x, one.y)),
                );
                builder.cubic_bezier_to(
                    point(one.x, one.y),
                    point(two.x, two.y),
                    point(to.x, to.y),
                );
            }
            Segment::Close => {
                if open {
                    builder.end(true);
                    open = false;
                }
            }
        }
    }
    if open {
        builder.end(false);
    }
    builder.build()
}
