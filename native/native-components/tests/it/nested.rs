//! A region that scrolls in another that scrolls: the wheel and a finger move the innermost that has room that way, and
//! never both by the same turn, as in a browser.

use crate::reading::usual;
use native_components::Theme;
use native_toolkit::contract::{Driver, WIDTH, Watched};
use native_toolkit::controls::aria::Role;
use native_toolkit::{App, Backend, Control, List, Page, Point, Rect, Ui, Wheel};

on_each_backend!(
    a_turn_of_the_wheel_moves_the_innermost_that_has_room_and_no_other,
    a_finger_moves_the_innermost_that_has_room_and_no_other,
    a_turn_of_the_wheel_beside_a_list_in_its_region_moves_the_one_around_it,
);

/// How high the window is, and what is in the outer region and in the inner.
const HEIGHT: f32 = 300.0;
const OUTER: f32 = 700.0;
const INNER: f32 = 400.0;
/// Where the inner one stands in the outer, and how high it is.
const AT: (f32, f32) = (50.0, 200.0);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Id {
    Outer,
    Inner,
}

struct Nested {
    theme: Theme,
    outer: List<u8, ()>,
    inner: List<u8, ()>,
    /// How high the inner region is above its list, as with a title that doesn't scroll.
    head: f32,
}

impl Nested {
    fn new() -> Self {
        let list = |name, height| {
            let mut list = List::new(name, false);
            list.replace(0..0, vec![(0, height, (0.0, 0.0))], 0);
            list
        };
        Self {
            theme: usual(false),
            outer: list("outer", OUTER),
            inner: list("inner", INNER),
            head: 0.0,
        }
    }

    /// How far each is scrolled, the outer first.
    fn offsets(&self) -> (f32, f32) {
        let outer = -self.outer.top(0);
        (outer, AT.0 - outer - self.inner.top(0))
    }
}

impl App for Nested {
    type Id = Id;
    type Command = ();

    fn page(&self) -> Page<'_, Id, ()> {
        let mut page = Page::default();
        for (id, name, list) in [
            (Id::Outer, "Around", "outer"),
            (Id::Inner, "Within", "inner"),
        ] {
            page.open(id, Control::inert(name, Role::Region), Vec::new());
            page.scrolls(list);
        }
        page.close();
        page.close();
        page
    }

    fn run(&mut self, (): (), _backend: &mut dyn Backend) {}

    fn show(&mut self, ui: &mut Ui<'_, Id>) {
        let theme = self.theme.clone();
        ui.backend.fill(ui.window(), 0.0, theme.bg.base);
        let window = ui.window();
        let show = |ui: &mut Ui<'_, Id>,
                    list: &mut List<u8, ()>,
                    id,
                    (head, view): (f32, Rect),
                    height| {
            let region = Rect::new(view.left, view.top - head, view.right, view.bottom);
            ui.place(&id, region);
            let look = native_components::look(&theme, view.width());
            let mut lay = |_: &mut dyn Backend, _: &u8, (): &mut ()| height;
            list.settle(ui.budget(), view, &look, &mut lay);
            list.scroll(ui, view);
            list.settle(ui.budget(), view, &look, &mut lay);
        };
        show(ui, &mut self.outer, Id::Outer, (0.0, window), OUTER);
        let top = self.outer.top(0) + AT.0;
        let view = Rect::new(20.0, top, 220.0, top + AT.1);
        show(ui, &mut self.inner, Id::Inner, (self.head, view), INNER);
    }
}

fn open<D: Driver<Nested>>() -> D {
    let mut window = D::open((WIDTH, HEIGHT), Watched::new(Nested::new()));
    window.frame();
    window.frame();
    window
}

/// Where the pointer is over the inner one, wherever the outer is scrolled to here, and over the outer alone.
const WITHIN: Point = Point { x: 100.0, y: 120.0 };
const BESIDE: Point = Point { x: 280.0, y: 120.0 };

fn a_turn_of_the_wheel_moves_the_innermost_that_has_room_and_no_other<D: Driver<Nested>>() {
    let mut window = open::<D>();
    for (at, points, expected, why) in [
        (WITHIN, -50.0, (0.0, 50.0), "the inner alone"),
        (WITHIN, -300.0, (0.0, 200.0), "to its end, and no further"),
        (WITHIN, -30.0, (30.0, 200.0), "the outer, once it is there"),
        (WITHIN, 40.0, (30.0, 160.0), "the inner again, back"),
        (BESIDE, 20.0, (10.0, 160.0), "the outer, beside the inner"),
        (WITHIN, 200.0, (10.0, 0.0), "the inner to its start"),
        (WITHIN, 200.0, (0.0, 0.0), "then the outer"),
    ] {
        window.point(at);
        window.frame();
        window.wheel(Wheel { points, lines: 0.0 });
        for _ in 0..3 {
            window.frame();
        }
        let now = window.app().app.offsets();
        let is_there = (now.0 - expected.0).abs() < 1.0 && (now.1 - expected.1).abs() < 1.0;
        assert!(is_there, "{why}: {now:?}, not {expected:?}");
    }
}

fn a_finger_moves_the_innermost_that_has_room_and_no_other<D: Driver<Nested>>() {
    let mut window = open::<D>();
    window.finger(WITHIN, true);
    window.frame();
    // It goes on beyond the inner one's edge, which it began in.
    for y in [90.0, 60.0, 30.0] {
        window.point(Point::new(WITHIN.x, y));
        window.frame();
    }
    window.finger(Point::new(WITHIN.x, 30.0), false);
    window.frame();
    let (outer, inner) = window.app().app.offsets();
    assert!(outer.abs() < 1.0, "the outer moved by {outer}");
    assert!((inner - 90.0).abs() < 1.0, "the inner moved by {inner}");
}

fn a_turn_of_the_wheel_beside_a_list_in_its_region_moves_the_one_around_it<D: Driver<Nested>>() {
    let mut window = open::<D>();
    window.app_mut().app.head = 30.0;
    window.point(Point::new(WITHIN.x, AT.0 - 15.0));
    window.frame();
    let lines = 0.0;
    let points = -40.0;
    window.wheel(Wheel { points, lines });
    window.frame();
    window.rest();
    let (outer, inner) = window.app().app.offsets();
    assert!((outer - 40.0).abs() < 1.0, "the outer moved by {outer}");
    assert!(inner.abs() < 1.0, "the inner moved by {inner}");
}
