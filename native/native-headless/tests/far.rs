//! What is painted far out of the window, or taller than it.

use native_contract::{Driver as _, Ink, Watched};
use native_frame::App;
use native_headless::Window;
use native_surface::{Backend, Color, FillRule, Input, Job, Paint, Path, Point, Rect, Style};
use native_view::{Page, Pressing, Ui};

const SIZE: (f32, f32) = (300.0, 200.0);

/// Fills one box, as a path and as a box, with an edge around it.
struct Far(Rect);

impl App for Far {
    type Id = u8;
    type Command = ();

    fn begin(&mut self, _input: &Input, _pressing: Pressing, _backend: &mut dyn Backend) {}

    fn page(&self) -> Page<'_, u8, ()> {
        Page::default()
    }

    fn run(&mut self, (): (), _backend: &mut dyn Backend) {}

    fn show(&mut self, ui: &mut Ui<'_, u8>) {
        let (at, ink) = (self.0, Color::new(1, 2, 3));
        let path = Path::default()
            .move_to(at.corner())
            .line_to(Point::new(at.right, at.top))
            .line_to(Point::new(at.right, at.bottom))
            .line_to(Point::new(at.left, at.bottom))
            .close();
        ui.backend.path(&path, Paint::fill(ink, FillRule::NonZero));
        ui.backend.fill(at, 0.0, ink);
        ui.backend.edge(at, 0.0, 1.0, ink);
    }
}

fn painted(at: Rect) -> Vec<Ink> {
    let mut window: Window<_> = Window::open(SIZE, Watched::new(Far(at)));
    window.frame();
    window.screen().into_iter().map(|out| out.what).collect()
}

/// An icon of a header that a long text has scrolled away stands where `f32` can't tell a quarter of a pixel from the next.
#[test]
fn nothing_is_painted_of_what_is_out_of_the_window() {
    for far in [-1.0e9, -5.0e6, -310.0, 310.0, 5.0e6, 1.0e9] {
        let at = Rect::sized(Point::new(20.0, far), 16.0, 16.0);
        assert_eq!(painted(at).len(), 0, "{far} down");
        let at = Rect::sized(Point::new(far, 20.0), 16.0, 16.0);
        assert_eq!(painted(at).len(), 0, "{far} across");
    }
}

/// However tall it is, a path costs by what shows of it, and all of that is there.
#[test]
fn a_path_taller_than_the_window_is_filled_where_it_shows() {
    for tall in [150.0, 5.0e6, 1.0e30] {
        let painted = painted(Rect::new(20.0, -tall, 36.0, tall));
        let Some(Ink::Path(area)) = painted.first() else {
            panic!("no path, {tall} up");
        };
        let triangles = area.triangles.iter().map(|(it, _)| it);
        let ys: Vec<f32> = triangles.flatten().map(|it| it.y).collect();
        let (top, bottom) = ys
            .iter()
            .fold((f32::MAX, f32::MIN), |(lo, hi), y| (lo.min(*y), hi.max(*y)));
        assert!(
            top <= 0.0 && bottom >= SIZE.1.min(tall),
            "{top} to {bottom}, {tall} up"
        );
        assert!(ys.len() < 10_000, "{} corners, {tall} up", ys.len());
    }
}

/// Nor does one without an end take for ever, wherever its ends are.
#[test]
fn a_path_without_an_end_ends() {
    for (top, bottom) in [
        (f32::NEG_INFINITY, f32::INFINITY),
        (0.0, f32::INFINITY),
        (f32::NEG_INFINITY, 100.0),
        (f32::NAN, 100.0),
    ] {
        let count = |ink: &Ink| match ink {
            Ink::Path(area) => area.triangles.len(),
            _ => 0,
        };
        let painted = painted(Rect::new(20.0, top, 36.0, bottom));
        let triangles: usize = painted.iter().map(count).sum();
        assert!(triangles < 10_000, "{triangles} from {top} to {bottom}");
    }
}

/// A line along the window's edge shows by half its width, also where the path itself is out of the window.
#[test]
fn a_line_whose_path_is_out_of_the_window_shows_as_far_as_it_is_wide() {
    let count = |y: f32| {
        let mut window: Window<_> = Window::open(SIZE, Watched::new(Line(y)));
        window.frame();
        window.screen().len()
    };
    assert_eq!([-6.0, -4.0, 0.0, 204.0, 206.0].map(count), [0, 1, 1, 1, 0]);
}

/// A line across the window, 10 wide.
struct Line(f32);

impl App for Line {
    type Id = u8;
    type Command = ();

    fn begin(&mut self, _input: &Input, _pressing: Pressing, _backend: &mut dyn Backend) {}

    fn page(&self) -> Page<'_, u8, ()> {
        Page::default()
    }

    fn run(&mut self, (): (), _backend: &mut dyn Backend) {}

    fn show(&mut self, ui: &mut Ui<'_, u8>) {
        let path = Path::default()
            .move_to(Point::new(20.0, self.0))
            .line_to(Point::new(200.0, self.0));
        ui.backend
            .path(&path, Paint::stroke(10.0, Color::new(1, 2, 3)));
    }
}

/// Letters that are beside the window aren't painted, and those of which some show are.
#[test]
fn letters_beside_the_window_are_not_painted() {
    let count = |x: f32| {
        let mut window: Window<_> = Window::open(SIZE, Watched::new(Word(x)));
        window.frame();
        window.screen().len()
    };
    assert_eq!([-2000.0, -10.0, 290.0, 2000.0].map(count), [0, 1, 1, 0]);
}

/// A word that starts at a place across the window.
struct Word(f32);

impl App for Word {
    type Id = u8;
    type Command = ();

    fn begin(&mut self, _input: &Input, _pressing: Pressing, _backend: &mut dyn Backend) {}

    fn page(&self) -> Page<'_, u8, ()> {
        Page::default()
    }

    fn run(&mut self, (): (), _backend: &mut dyn Backend) {}

    fn show(&mut self, ui: &mut Ui<'_, u8>) {
        let laid = ui
            .backend
            .lay(Job::new("words", Style::new(16.0, Color::new(1, 2, 3))));
        ui.backend.text(Point::new(self.0, 50.0), &laid, None);
    }
}

/// A path that stays as it is isn't cut into triangles again, and one that is anywhere else, or whose window shows other parts of
/// it, looks as it does in a new window.
#[test]
fn a_path_is_cut_once_while_it_stays() {
    let at = |top: f32| Rect::sized(Point::new(20.0, top), 16.0, 60.0);
    let mut window: Window<_> = Window::open(SIZE, Watched::new(Far(at(20.0))));
    let mut frame = |top: f32, size: (f32, f32)| {
        window.app_mut().app.0 = at(top);
        window.resize(size);
        window.frame();
        window.screen()
    };
    let triangles = |shown: &[native_contract::Out]| match &shown[0].what {
        Ink::Path(area) => area.triangles.clone(),
        other => panic!("no path, but {other:?}"),
    };
    let first = frame(20.0, SIZE);
    let again = frame(20.0, SIZE);
    assert!(std::rc::Rc::ptr_eq(&triangles(&first), &triangles(&again)));
    for (top, size) in [(21.0, SIZE), (21.0, (300.0, 50.0)), (20.0, SIZE)] {
        let mut anew: Window<_> = Window::open(size, Watched::new(Far(at(top))));
        anew.frame();
        assert_eq!(frame(top, size), anew.screen(), "{top}, {size:?}");
    }
}
