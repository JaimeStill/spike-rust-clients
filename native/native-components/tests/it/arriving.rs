//! What a person presses in a list as rows arrive at its end, or over its first row: the click is the row's they pressed.

#![allow(clippy::unwrap_used, reason = "a test fails where one does")]

use crate::reading::usual;
use native_components::look;
use native_contract::{Driver, Watched};
use native_frame::{App, Effect};
use native_interface::aria::Role;
use native_interface::{Control, Key, Many, Modifiers};
use native_surface::{Backend, DOUBLE_CLICK, Point, Rect, Wheel};
use native_view::{List, Page, Painter, Ui, width_inside};
use std::rc::Rc;

on_each_backend!(
    a_click_is_the_row_s_it_was_pressed_on_while_rows_arrive_at_the_end,
    a_click_is_the_row_s_it_was_pressed_on_while_rows_arrive_at_the_top,
    at_its_end_a_list_waits_for_a_second_press_and_then_goes_on,
    at_the_top_a_click_with_nothing_new_leaves_it_there,
    the_end_is_left_and_followed_by_the_keys_that_move_the_view,
    what_is_opened_under_the_view_leaves_the_end_and_closing_it_goes_back,
    whoever_goes_up_from_what_is_open_stays_there_as_it_closes,
    a_row_that_is_higher_than_the_view_shows_from_above_its_top,
    a_full_list_that_lets_the_oldest_go_keeps_the_click,
    one_that_opens_at_its_top_follows_once_a_person_has_gone_to_its_end,
    a_list_that_was_empty_is_told_as_its_first_rows_come,
    a_row_stays_where_it_is_as_the_oldest_go_and_new_ones_come_at_once,
);

const REGION: i32 = i32::MIN;
const HIGH: f32 = 30.0;
/// How far a ring around a row reaches, for which the first has room over it.
const RING: f32 = 4.0;
/// The row that only grows, and isn't opened, and the one that is only a text.
const GROWN: i32 = 38;
const TEXT: i32 = 37;
const VIEW: Rect = Rect::new(0.0, 0.0, 300.0, 200.0);

/// Rows by their number, from one to another, and which were clicked.
struct Rows {
    from: i32,
    to: i32,
    list: List<i32, Option<Rc<()>>>,
    clicked: Vec<i32>,
    /// The one that is open, which is as much higher as this says.
    open: Option<(i32, f32)>,
    /// How often one was opened or closed.
    turned: u16,
    width: f32,
    /// Where the focus is to go.
    goes: Option<i32>,
}

impl Rows {
    fn shown(&self) -> Shown {
        Shown(self.from, self.to, self.open, self.turned)
    }

    fn turn(&mut self, open: Option<(i32, f32)>) {
        self.open = open;
        self.turned += 1;
    }
}

#[derive(Clone, Copy)]
struct Shown(i32, i32, Option<(i32, f32)>, u16);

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
        let rows = u64::from(self.0.unsigned_abs()) << 40 | u64::from(self.1.unsigned_abs());
        rows ^ u64::from(self.3) << 20
    }
    fn stop(&self) -> Option<usize> {
        None
    }
}

impl Painter<i32> for Shown {
    type Laid = ();
    fn lay(&self, _: &mut dyn Backend, index: usize) -> (Rc<()>, f32) {
        let open = self.2.filter(|it| it.0 == self.id(index));
        (Rc::new(()), HIGH + open.map_or(0.0, |it| it.1))
    }
    fn paint(&self, _: &mut Ui<'_, i32>, _: usize, _: Rect, (): &()) {}
    fn opened(&self) -> usize {
        self.2.into_iter().filter(|it| it.0 != GROWN).count()
    }
    fn around(&self, index: usize) -> (f32, f32) {
        let is_first = index == 0 && self.2.is_some_and(|it| it.0 == self.0);
        (if is_first { RING } else { 0.0 }, 0.0)
    }
}

impl App for Rows {
    type Id = i32;
    type Command = i32;

    fn page(&self) -> Page<'_, i32, i32> {
        let mut page = Page::default();
        page.open(REGION, Control::inert("Rows", Role::Region), Vec::new());
        self.list.declare(&mut page);
        page.add_many(self.list.name(), self.shown());
        page.close();
        page
    }

    fn events(&mut self) -> Vec<Effect<i32>> {
        self.goes.take().map(Effect::Focus).into_iter().collect()
    }

    fn run(&mut self, row: i32, _: &mut dyn Backend) {
        self.clicked.push(row);
    }

    fn show(&mut self, ui: &mut Ui<'_, i32>) {
        ui.place(&REGION, VIEW);
        let look = look(&usual(false), width_inside(self.width));
        let rows = self.shown();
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
        open: None,
        turned: 0,
        width: VIEW.width(),
        goes: None,
    };
    let mut window = D::open((VIEW.right, VIEW.bottom), Watched::new(rows));
    window.frame();
    window.rest();
    window
}

fn top<D: Driver<Rows>>(window: &D, row: i32) -> f32 {
    window.app().extent(&row).map_or(f32::NAN, |it| it.top)
}

/// The row at a place.
fn under<D: Driver<Rows>>(window: &D, at: Point) -> i32 {
    let is_there = |row: &i32| {
        let place = window.app().extent(row);
        place.is_some_and(|it| it.contains(at))
    };
    (-100..100).find(is_there).unwrap()
}

/// Presses at a place, has rows arrive in each of some frames, the one that hears the press and the one that hears its end
/// among them, and lets go. Returns the row that was there.
fn press_while<D: Driver<Rows>>(window: &mut D, at: Point, arrive: impl Fn(&mut Rows)) -> i32 {
    let row = under(window, at);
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
    assert!(!window.app().app.list.is_at_end(), "what was pressed stays");
    window.rest();
    assert!(window.app().app.list.is_at_end(), "and then it goes on");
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

/// Shows frames for so many seconds, of which a window here shows sixty in one, with a row that arrives in each.
fn while_rows_arrive<D: Driver<Rows>>(window: &mut D, time: f32) {
    for _ in 0..(time * 60.0) as usize {
        window.app_mut().app.to += 1;
        window.frame();
    }
}

/// However the press goes: slow, within one frame, twice, and on a text, which no focus goes to.
fn at_its_end_a_list_waits_for_a_second_press_and_then_goes_on<D: Driver<Rows>>() {
    let newest = |window: &D| window.app().whole(&(window.app().app.to - 1)).is_some();
    let soon = DOUBLE_CLICK as f32 * 2.0 / 3.0;
    for (is_slow, y) in [(true, 95.0), (false, 95.0), (true, 120.0), (false, 120.0)] {
        let what = format!("slow: {is_slow}, at {y}");
        let mut window = open::<D>(true);
        let at = Point::new(100.0, y);
        let row = if is_slow {
            press_while(&mut window, at, |rows| rows.to += 1)
        } else {
            let row = under(&window, at);
            window.click(at);
            row
        };
        let stood = top(&window, row).to_bits();
        while_rows_arrive(&mut window, soon);
        assert_eq!(
            top(&window, row).to_bits(),
            stood,
            "{what}: a click may follow"
        );
        // The second is on the same row, and it waits anew.
        window.button(at, false, true);
        while_rows_arrive(&mut window, 0.5);
        window.button(at, false, false);
        while_rows_arrive(&mut window, soon);
        assert_eq!(top(&window, row).to_bits(), stood, "{what}: twice");
        let clicked = if row == TEXT { vec![] } else { vec![row; 2] };
        assert_eq!(window.app().app.clicked, clicked, "{what}");
        let has_focus = window.app().focus() == Some(&row);
        assert_eq!(has_focus, row != TEXT, "{what}");
        while_rows_arrive(&mut window, soon);
        assert!(newest(&window), "{what}: it goes on");
        while_rows_arrive(&mut window, 0.2);
        assert!(newest(&window), "{what}: it follows");
    }
    // The wheel says otherwise meanwhile.
    for (points, follows) in [(50.0, false), (-50.0, true)] {
        let mut window = open::<D>(true);
        window.click(Point::new(100.0, 95.0));
        while_rows_arrive(&mut window, 0.1);
        window.wheel(Wheel { lines: 0.0, points });
        while_rows_arrive(&mut window, 0.6);
        assert_eq!(newest(&window), follows, "{points}");
    }
}

fn at_the_top_a_click_with_nothing_new_leaves_it_there<D: Driver<Rows>>() {
    let mut window = open::<D>(false);
    press_while(&mut window, Point::new(100.0, 95.0), |_| {});
    window.app_mut().app.from -= 3;
    window.frame();
    assert!(window.app().whole(&-3).is_some());
}

fn the_end_is_left_and_followed_by_the_keys_that_move_the_view<D: Driver<Rows>>() {
    let go = |window: &mut D, row| {
        window.app_mut().app.goes = Some(row);
        window.frame();
    };
    let arrives = |window: &mut D| {
        window.app_mut().app.to += 1;
        window.frame();
        let newest = window.app().app.to - 1;
        window.app().whole(&newest).is_some()
    };
    let mut window = open::<D>(true);
    // Up, to a row that shows already, and on to one that doesn't.
    go(&mut window, 38);
    assert!(arrives(&mut window), "nothing has moved");
    go(&mut window, 25);
    assert!(!arrives(&mut window));
    // Down again, to the last.
    let last = window.app().app.to - 1;
    go(&mut window, last);
    assert!(arrives(&mut window));
    for key in [Key::PageUp, Key::Home] {
        go(&mut window, REGION);
        window.press(key, Modifiers::NONE);
        assert!(!arrives(&mut window), "{key:?}");
        window.press(Key::End, Modifiers::NONE);
        assert!(arrives(&mut window), "End after {key:?}");
    }
}

/// By a key, on a row in the middle of the view and on one that its edge cuts, and by a click.
fn what_is_opened_under_the_view_leaves_the_end_and_closing_it_goes_back<D: Driver<Rows>>() {
    for (y, is_click) in [(95.0, false), (5.0, false), (95.0, true), (5.0, true)] {
        let what = format!("at {y}, clicked: {is_click}");
        let mut window = open::<D>(true);
        let at = Point::new(100.0, y);
        let row = under(&window, at);
        let stood = top(&window, row).to_bits();
        for is_open in [true, false] {
            if is_click {
                window.click(at);
            }
            let rows = &mut window.app_mut().app;
            rows.turn(is_open.then_some((row, 120.0)));
            window.frame();
            assert_eq!(top(&window, row).to_bits(), stood, "{what}, {is_open}");
            while_rows_arrive(&mut window, 0.6);
            let is_at_end = window.app().app.list.is_at_end();
            assert_eq!(is_at_end, !is_open, "{what}");
            if is_open {
                assert_eq!(top(&window, row).to_bits(), stood, "{what}");
            }
        }
    }
    // Another width breaks its lines otherwise, and one may say more by itself: neither opens anything.
    let mut window = open::<D>(true);
    window.app_mut().app.turn(Some((GROWN, 40.0)));
    window.app_mut().app.width = 200.0;
    window.frame();
    assert!(window.app().app.list.is_at_end());
}

/// What is open pauses it, and who goes up meanwhile has left the end. Who goes back to it follows, whatever is open.
fn whoever_goes_up_from_what_is_open_stays_there_as_it_closes<D: Driver<Rows>>() {
    for (ways, follows) in [
        (&[60.0][..], false),
        (&[-20.0], true),
        (&[60.0, -900.0], true),
    ] {
        let mut window = open::<D>(true);
        window.point(Point::new(100.0, 95.0));
        window.app_mut().app.turn(Some((36, 120.0)));
        while_rows_arrive(&mut window, 0.2);
        for points in ways {
            let points = *points;
            window.wheel(Wheel { lines: 0.0, points });
            window.frame();
        }
        let is_back = ways.len() > 1;
        while_rows_arrive(&mut window, 0.2);
        assert_eq!(window.app().app.list.is_at_end(), is_back, "{ways:?}, open");
        window.app_mut().app.turn(None);
        while_rows_arrive(&mut window, 0.6);
        assert_eq!(window.app().app.list.is_at_end(), follows, "{ways:?}");
    }
}

/// The ring around it shows there.
fn a_row_that_is_higher_than_the_view_shows_from_above_its_top<D: Driver<Rows>>() {
    for row in [0, 10] {
        let mut window = open::<D>(false);
        window.app_mut().app.turn(Some((row, 300.0)));
        window.frame();
        for to in [39, row] {
            window.app_mut().app.goes = Some(to);
            window.frame();
            window.rest();
            assert_eq!(window.app().focus(), Some(&to));
        }
        let top = top(&window, row);
        assert!((RING..RING * 3.0).contains(&top), "{row} at {top}");
    }
}

/// With each that comes one goes, up to the first in view, while the button is down. What is over the row that is pressed may
/// change its height too.
fn a_full_list_that_lets_the_oldest_go_keeps_the_click<D: Driver<Rows>>() {
    let mut window = open::<D>(true);
    let row = press_while(&mut window, Point::new(100.0, 155.0), |rows| {
        (rows.from, rows.to) = (rows.from + 6, rows.to + 6);
        rows.turn(Some((35, HIGH * f32::from(rows.turned + 1))));
    });
    assert_eq!(window.app().app.clicked, [row]);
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
