//! What only egui does beneath the toolkit. What every backend does is in the toolkit's contract.

use egui::{Color32, Mesh, Shape, Theme, ViewportId};
use native_egui::testing::{Window, open};
use native_toolkit::{App, Backend, Color, FillRule, Page, Paint, Path, Point, Rect, Stroke, Ui};
use std::f32::consts::{PI, SQRT_2};
use std::time::Duration;

/// A background with a box on it, and a time after which it wants to be shown again.
struct Sheet {
    background: Color,
    over: Color,
    wake: Option<Duration>,
}

impl App for Sheet {
    type Id = u8;
    type Command = ();

    fn page(&self) -> Page<'_, u8, ()> {
        Page::default()
    }

    fn run(&mut self, (): (), _backend: &mut dyn Backend) {}

    fn show(&mut self, ui: &mut Ui<'_, u8>) {
        let window = ui.window();
        ui.backend.fill(window, 0.0, self.background);
        ui.backend.fill(window, 0.0, self.over);
        ui.backend.fill(
            Rect::new(0.0, 0.0, 9.0, 9.0),
            0.0,
            Color::new(255, 255, 255),
        );
        if let Some(time) = self.wake {
            ui.backend.wake_after(time);
        }
    }
}

fn shown(background: Color, over: Color, wake: Option<Duration>) -> Window<Sheet> {
    let page = Sheet {
        background,
        over,
        wake,
    };
    let mut window = open((200.0, 100.0), page);
    window.run_steps(3);
    window
}

const DARK: Color = Color::new(20, 20, 24);
const HALF: Color = Color::rgba(255, 255, 255, 128);

#[test]
fn letters_are_blended_for_the_background_whatever_lies_over_it() {
    for (background, theme) in [
        (DARK, Theme::Dark),
        (Color::new(250, 250, 250), Theme::Light),
    ] {
        let window = shown(background, Color::rgba(128, 128, 128, 100), None);
        assert_eq!(window.ctx.theme(), theme);
    }
}

#[test]
fn a_color_covers_as_much_as_it_says() {
    let window = shown(DARK, HALF, None);
    let mut shapes = window.output().shapes.iter();
    let half = Color32::from_rgba_unmultiplied(255, 255, 255, 128);
    assert!(shapes.any(|it| matches!(&it.shape, Shape::Rect(rect) if rect.fill == half)));
}

#[test]
fn it_wakes_after_the_time_it_is_asked_to() {
    for (wake, least, most) in [
        (None, Duration::MAX, Duration::MAX),
        (
            Some(Duration::from_secs(2)),
            Duration::from_secs(1),
            Duration::from_secs(2),
        ),
        (Some(Duration::ZERO), Duration::ZERO, Duration::ZERO),
    ] {
        let window = shown(DARK, HALF, wake);
        let delay = window.output().viewport_output[&ViewportId::ROOT].repaint_delay;
        assert!((least..=most).contains(&delay), "{wake:?}: {delay:?}");
    }
}

/// Paths, each painted in its way, and what of the window shows them.
struct Paths(Vec<(Path, Paint)>, Option<Rect>);

impl App for Paths {
    type Id = u8;
    type Command = ();

    fn page(&self) -> Page<'_, u8, ()> {
        Page::default()
    }

    fn run(&mut self, (): (), _backend: &mut dyn Backend) {}

    fn show(&mut self, ui: &mut Ui<'_, u8>) {
        if let Some(clip) = self.1 {
            ui.backend.clip(clip);
        }
        for (path, paint) in &self.0 {
            ui.backend.path(path, *paint);
        }
    }
}

/// The meshes that a window this large, with this many pixels to a unit, draws some paths as.
fn drawn(size: (f32, f32), scale: f32, paths: Paths) -> Vec<std::sync::Arc<Mesh>> {
    // The harness keeps the window's pixels when its scale changes.
    let mut window = open((size.0 * scale, size.1 * scale), paths);
    window.set_pixels_per_point(scale);
    window.run_steps(2);
    assert_eq!(window.ctx.pixels_per_point(), scale);
    let shapes = window.output().shapes.iter();
    let meshes = shapes.filter_map(|it| match &it.shape {
        Shape::Mesh(mesh) => Some(mesh.clone()),
        _ => None,
    });
    meshes.collect()
}

/// How many square units' worth of ink a mesh lays down, each of its boxes counted. Each has to lie on whole pixels,
/// and on none that another is on.
fn ink(mesh: &Mesh, scale: f32) -> f32 {
    let mut taken = std::collections::HashSet::new();
    let mut total = 0.0;
    for corners in mesh.vertices.as_chunks::<4>().0 {
        let place = egui::Rect::from_points(&[corners[0].pos, corners[3].pos]) * scale;
        let near = |it: f32| (it - it.round()).abs() < 0.01;
        assert!(
            [place.min.x, place.min.y, place.max.x, place.max.y]
                .into_iter()
                .all(near),
            "{place:?} isn't on whole pixels at {scale}"
        );
        for x in place.min.x.round() as i32..place.max.x.round() as i32 {
            for y in place.min.y.round() as i32..place.max.y.round() as i32 {
                assert!(taken.insert((x, y)), "({x}, {y}) is inked twice at {scale}");
                total += f32::from(corners[0].color.a()) / 255.0;
            }
        }
    }
    total / (scale * scale)
}

const INK: Color = Color::new(0, 0, 0);

fn circle(at: Point, radius: f32, path: Path) -> Path {
    let k = radius * 0.552_284_8;
    let p = |x: f32, y: f32| Point::new(at.x + x, at.y + y);
    let r = radius;
    path.move_to(p(r, 0.0))
        .cubic_to(p(r, k), p(k, r), p(0.0, r))
        .cubic_to(p(-k, r), p(-r, k), p(-r, 0.0))
        .cubic_to(p(-r, -k), p(-k, -r), p(0.0, -r))
        .cubic_to(p(k, -r), p(r, -k), p(r, 0.0))
        .close()
}

/// Areas known by hand, at whole and fractional scales, off the pixels' grid: a grown edge, a shrunk hole, a seam or an
/// edge drawn twice each changes the sum.
#[test]
fn a_path_lays_down_as_much_ink_as_its_area_at_any_scale() {
    let p = |x: f32, y: f32| Point::new(10.3 + x, 10.7 + y);
    let square = Path::new()
        .move_to(p(0.0, 0.0))
        .line_to(p(10.0, 0.0))
        .line_to(p(10.0, 10.0))
        .line_to(p(0.0, 10.0));
    let ring = circle(p(8.0, 8.0), 6.5, circle(p(8.0, 8.0), 8.0, Path::new()));
    let corner = Path::new()
        .move_to(p(0.0, 0.0))
        .line_to(p(12.0, 0.0))
        .line_to(p(12.0, 12.0));
    let slant = Path::new().move_to(p(0.0, 0.0)).line_to(p(9.0, 9.0));
    let fill = |rule| Paint::fill(INK, rule);
    let line = |width| Paint::stroke(width, INK);
    let known = [
        ("a square", square.clone(), fill(FillRule::NonZero), 100.0),
        (
            "a ring",
            ring.clone(),
            fill(FillRule::EvenOdd),
            PI * (64.0 - 42.25),
        ),
        // Both circles go round the same way, so that this rule leaves no hole.
        ("a disc", ring, fill(FillRule::NonZero), PI * 64.0),
        // Two lines, each up to the middle of the corner, and the corner's square with a quarter of a disc for its
        // outer part.
        ("an open corner", corner, line(2.0), 48.0 - 1.0 + PI / 4.0),
        ("a line", slant, line(1.5), 9.0 * SQRT_2 * 1.5),
        // Its line, closed: the inner edge is a square, and the outer one has round corners.
        (
            "a closed line",
            square.close(),
            line(2.0),
            100.0 + 40.0 + PI - 64.0,
        ),
    ];
    for scale in [1.0, 1.25, 1.5, 2.0] {
        for (name, path, paint, area) in &known {
            let paths = Paths(vec![(path.clone(), *paint)], None);
            let meshes = drawn((60.0, 60.0), scale, paths);
            assert_eq!(meshes.len(), 1, "{name}");
            let found = ink(&meshes[0], scale);
            assert!(
                (found - area).abs() < area * 0.01,
                "{name} at {scale}: {found}, not {area}"
            );
        }
    }
}

/// What is out of sight costs nothing: it's neither counted nor handed on.
#[test]
fn a_path_larger_than_the_window_is_drawn_where_it_shows() {
    let huge = |at| circle(at, 90_000.0, Path::new());
    let fill = Paint::fill(INK, FillRule::NonZero);
    let shown = |clip| {
        let paths = Paths(vec![(huge(Point::new(0.0, 0.0)), fill)], clip);
        drawn((60.0, 40.0), 1.5, paths)
    };
    assert_eq!(ink(&shown(None)[0], 1.5), 60.0 * 40.0);
    let clip = Rect::new(20.0, 10.0, 30.0, 20.0);
    assert_eq!(ink(&shown(Some(clip))[0], 1.5), 100.0);
    let away = Paths(vec![(huge(Point::new(200_000.0, 0.0)), fill)], None);
    assert!(drawn((60.0, 40.0), 1.5, away).is_empty());
}

/// What a frame's paths cost: a stress test (STANDARDS C10), run in release by `mise run stress`.
mod stress {
    use super::{Color, FillRule, INK, Paint, Path, Paths, Point, Rect, Stroke, circle, open};
    use std::time::{Duration, Instant};

    /// The least time of a few frames that show some paths, without what the same window takes with none.
    fn cost(size: (f32, f32), scale: f32, paths: Vec<(Path, Paint)>) -> Duration {
        let frame = |paths| {
            let mut window = open((size.0 * scale, size.1 * scale), Paths(paths, None));
            window.set_pixels_per_point(scale);
            window.run_steps(2);
            let times = (0..10).map(|_| {
                let from = Instant::now();
                window.run_steps(1);
                from.elapsed()
            });
            times.min().unwrap_or_default()
        };
        frame(paths).saturating_sub(frame(Vec::new()))
    }

    #[test]
    #[ignore = "a measure, in release"]
    fn fifty_icons_take_a_part_of_a_frame() {
        for scale in [1.0, 2.0] {
            let icon = |index: usize| {
                let at = Point::new(
                    12.3 + (index % 10) as f32 * 20.0,
                    12.6 + (index / 10) as f32 * 20.0,
                );
                let ring = circle(at, 6.5, circle(at, 8.0, Path::new()));
                (circle(at, 2.0, ring), Paint::fill(INK, FillRule::EvenOdd))
            };
            let took = cost((220.0, 120.0), scale, (0..50).map(icon).collect());
            eprintln!("50 icons at {scale}: {took:?}");
            assert!(took < Duration::from_millis(2), "{took:?}");
        }
    }

    #[test]
    #[ignore = "a measure, in release"]
    fn a_path_as_large_as_a_4k_window_is_measured() {
        let window = Rect::new(0.0, 0.0, 3840.0, 2160.0);
        let ring = |far: f32, path| circle(window.center(), far, path);
        let rings = (1..=10).fold(Path::new(), |path, it| ring(it as f32 * 107.0, path));
        let paint = Paint {
            stroke: Some(Stroke {
                width: 3.0,
                color: Color::rgba(200, 0, 0, 128),
            }),
            ..Paint::fill(INK, FillRule::EvenOdd)
        };
        let took = cost((3840.0, 2160.0), 1.0, vec![(rings, paint)]);
        eprintln!("ten rings as high as a 4K window, filled and stroked: {took:?}");
    }
}
