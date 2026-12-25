//! What a person presses in a list as rows arrive at its end, or over its first row: the click is the row's they pressed.

#![allow(clippy::unwrap_used, reason = "a test fails where one does")]

use crate::reading::usual;
use native_components::look;
use native_contract::{Driver, Watched};
use native_frame::App;
use native_interface::aria::Role;
use native_interface::{Control, Many};
use native_surface::{Backend, Point, Rect};
use native_view::{List, Page, Painter, Ui, width_inside};
use std::rc::Rc;

on_each_backend!(
    a_click_is_the_row_s_it_was_pressed_on_while_rows_arrive_at_the_end,
    a_click_is_the_row_s_it_was_pressed_on_while_rows_arrive_at_the_top,
    a_click_with_nothing_new_leaves_a_list_at_its_end_and_it_follows,
    the_very_top_is_the_top_again_once_a_person_has_gone_there,
    one_that_opens_at_its_top_follows_once_a_person_has_gone_to_its_end,
    a_list_that_was_empty_is_told_as_its_first_rows_come,
    a_row_stays_where_it_is_as_the_oldest_go_and_new_ones_come_at_once,
);

const REGION: i32 = i32::MIN;
const HIGH: f32 = 30.0;
/// The row that is only a text.
const TEXT: i32 = 37;
const VIEW: Rect = Rect::new(0.0, 0.0, 300.0, 200.0);

/// Rows by their number, from one to another, and which were clicked.
struct Rows {
    from: i32,
    to: i32,
    list: List<i32, Option<Rc<()>>>,
    clicked: Vec<i32>,
}

#[derive(Clone, Copy)]
struct Shown(i32, i32);

impl Many<i32, i32> for Shown {
    fn count(&self) -> usize {
        usize::try_from(self.1 - self.0).unwrap()
    }
    fn id(&self, index: usize) -> i32 {
        self.0 + i32::try_from(index).unwrap()
    }
    fn index(&self, id: &i32) -> Option<usize> {
        let is_there = (self.0..self.1).contains(id);
        is_there.then(|| usize::try_from(id - self.0).unwrap())
    }
    fn is_passed(&self, index: usize) -> bool {
        self.id(index) == TEXT
    }
    fn control(&self, index: usize) -> Control<i32> {
        if self.is_passed(index) {
            return Control::inert("A text", Role::Text);
        }
        Control::button(format!("Row {}", self.id(index)), self.id(index))
    }
    fn version(&self) -> u64 {
        u64::from(self.0.unsigned_abs()) << 32 | u64::from(self.1.unsigned_abs())
    }
    fn stop(&self) -> Option<usize> {
        None
    }
}

impl Painter<i32> for Shown {
    type Laid = ();
    fn lay(&self, _: &mut dyn Backend, _: usize) -> (Rc<()>, f32) {
        (Rc::new(()), HIGH)
    }
    fn paint(&self, _: &mut Ui<'_, i32>, _: usize, _: Rect, (): &()) {}
}

impl App for Rows {
    type Id = i32;
    type Command = i32;

    fn page(&self) -> Page<'_, i32, i32> {
        let mut page = Page::default();
        page.open(REGION, Control::inert("Rows", Role::Region), Vec::new());
        self.list.declare(&mut page);
        page.add_many(self.list.name(), Shown(self.from, self.to));
        page.close();
        page
    }

    fn run(&mut self, row: i32, _: &mut dyn Backend) {
        self.clicked.push(row);
    }

    fn show(&mut self, ui: &mut Ui<'_, i32>) {
        ui.place(&REGION, VIEW);
        let look = look(&usual(false), width_inside(VIEW.width()));
        let rows = Shown(self.from, self.to);
        self.list.show(ui, VIEW, &look, &rows, &rows);
    }
}

fn open<D: Driver<Rows>>(follows: bool) -> D {
    opened(List::new("rows", follows), 40)
}

fn opened<D: Driver<Rows>>(list: List<i32, Option<Rc<()>>>, to: i32) -> D {
    let rows = Rows {
        from: 0,
        to,
        list,
        clicked: Vec::new(),
    };
    let mut window = D::open((VIEW.right, VIEW.bottom), Watched::new(rows));
    window.frame();
    window.rest();
    window
}

fn top<D: Driver<Rows>>(window: &D, row: i32) -> f32 {
    window.app().extent(&row).map_or(f32::NAN, |it| it.top)
}

/// Presses at a place, has rows arrive in each of some frames, the one that hears the press and the one that hears its end
/// among them, and lets go. Returns the row that was there.
fn press_while<D: Driver<Rows>>(window: &mut D, at: Point, arrive: impl Fn(&mut Rows)) -> i32 {
    let is_there = |row: &i32| {
        let place = window.app().whole(row);
        place.is_some_and(|it| it.contains(at))
    };
    let row = (-100..100).find(is_there).unwrap();
    window.point(at);
    window.frame();
    window.button(at, false, true);
    for _ in 0..4 {
        arrive(&mut window.app_mut().app);
        window.frame();
    }
    window.button(at, false, false);
    arrive(&mut window.app_mut().app);
    window.frame();
    row
}

fn a_click_is_the_row_s_it_was_pressed_on_while_rows_arrive_at_the_end<D: Driver<Rows>>() {
    let mut window = open::<D>(true);
    let at = Point::new(100.0, 150.0);
    let row = press_while(&mut window, at, |rows| rows.to += 2);
    assert_eq!(window.app().app.clicked, [row]);
    // More came, so what the person pressed stays where it is, and the end is followed once they go there.
    let (stands, list) = (top(&window, row), &window.app().app.list);
    assert!(!list.is_at_end());
    window.app_mut().app.to += 5;
    window.frame();
    assert_eq!(top(&window, row).to_bits(), stands.to_bits());
}

fn a_click_is_the_row_s_it_was_pressed_on_while_rows_arrive_at_the_top<D: Driver<Rows>>() {
    let mut window = open::<D>(false);
    let row = press_while(&mut window, Point::new(100.0, 100.0), |rows| rows.from -= 2);
    assert_eq!(window.app().app.clicked, [row]);
    let stands = top(&window, row);
    window.app_mut().app.from -= 2;
    window.frame();
    assert_eq!(top(&window, row).to_bits(), stands.to_bits());
}

/// What a click gave the focus stays, as whatever has the focus does. One on a text gave it to nothing.
fn a_click_with_nothing_new_leaves_a_list_at_its_end_and_it_follows<D: Driver<Rows>>() {
    for (follows, y) in [(true, 95.0), (true, 120.0), (false, 95.0)] {
        let mut window = open::<D>(follows);
        let row = press_while(&mut window, Point::new(100.0, y), |_| {});
        let clicked = if row == TEXT { vec![] } else { vec![row] };
        assert_eq!(window.app().app.clicked, clicked);
        assert_eq!(row == TEXT, y > 100.0 && follows, "{row}");
        let rows = &mut window.app_mut().app;
        (rows.from, rows.to) = (rows.from - 3, rows.to + 3);
        let stood = top(&window, row).to_bits();
        window.frame();
        let newest = if follows { 42 } else { -3 };
        let has_come = window.app().whole(&newest).is_some();
        assert_eq!(has_come, row == TEXT || !follows, "{follows}, {row}");
        assert!(has_come || top(&window, row).to_bits() == stood);
    }
}

/// What came over a row that was held at the very top is over the view. Who goes up to it is at the top.
fn the_very_top_is_the_top_again_once_a_person_has_gone_there<D: Driver<Rows>>() {
    let mut window = open::<D>(false);
    press_while(&mut window, Point::new(100.0, 100.0), |rows| rows.from -= 2);
    window.app_mut().app.list.scroll_to(0.0);
    window.frame();
    window.app_mut().app.from -= 1;
    window.frame();
    let first = window.app().app.from;
    assert!(top(&window, first).abs() < 1.0);
}

fn one_that_opens_at_its_top_follows_once_a_person_has_gone_to_its_end<D: Driver<Rows>>() {
    let list = List::new("rows", true).from_the_top();
    let mut window = opened::<D>(list, 40);
    assert!(top(&window, 0).abs() < 1.0);
    window.app_mut().app.to += 3;
    window.frame();
    assert!(top(&window, 0).abs() < 1.0);
    window.app_mut().app.list.scroll_to(f64::MAX);
    window.frame();
    window.app_mut().app.to += 3;
    window.frame();
    assert!(window.app().whole(&45).is_some());
}

fn a_list_that_was_empty_is_told_as_its_first_rows_come<D: Driver<Rows>>() {
    for follows in [true, false] {
        let mut window = opened::<D>(List::new("rows", follows), 0);
        window.app_mut().app.to = 2;
        window.frame();
        assert!(window.app().whole(&1).is_some());
        assert!(window.told(|it| it.nodes.contains_key(&native_interface::node_id(&1))));
    }
}

/// As in a log that keeps so many: with each that comes one goes.
fn a_row_stays_where_it_is_as_the_oldest_go_and_new_ones_come_at_once<D: Driver<Rows>>() {
    let mut window = open::<D>(true);
    window.app_mut().app.list.scroll_to(300.0);
    window.frame();
    let stood = top(&window, 12).to_bits();
    for _ in 0..5 {
        let rows = &mut window.app_mut().app;
        (rows.from, rows.to) = (rows.from + 2, rows.to + 2);
        window.frame();
        assert_eq!(top(&window, 12).to_bits(), stood);
    }
}
