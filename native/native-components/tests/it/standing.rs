//! What can't be taken back, as an approval: no press is for it that came before a person could see it where it is.

use crate::reading::usual;
use native_components::{Kind, button};
use native_contract::{Driver, Mark, PAST, WITHIN, Watched};
use native_frame::App;
use native_interface::aria::{Action, Role};
use native_interface::{Control, Key, Modifiers, node_id};
use native_surface::{Backend, Point, Rect, Wheel};
use native_view::{List, Look, Page, Ui};

on_egui!(
    a_press_is_for_what_has_stood_where_it_is,
    a_key_is_for_what_has_stood_too,
    who_scrolls_to_it_has_aimed_at_it,
    what_a_key_goes_to_out_of_view_is_pressed_once_it_has_stood_in_view,
    what_a_key_scrolls_into_view_has_just_come,
    what_shows_as_more_of_the_view_does_has_just_come,
    who_scrolls_by_less_than_what_shows_has_not_aimed_at_it,
    what_another_takes_the_place_of_is_another,
    what_lay_over_it_was_pressed_and_not_it,
    who_scrolls_it_under_a_double_click_has_not_aimed_at_it,
    what_comes_to_stand_out_of_view_leaves_nothing_to_show,
    a_tool_names_what_it_means,
    it_looks_as_the_next_press_finds_it,
    a_press_finds_what_the_paint_was_told_and_nothing_else,
    a_box_that_the_person_turned_takes_the_next_press_at_once,
);

const APPROVE: u8 = 1;
const OVER: u8 = 2;
const FIELD: u8 = 3;
const VIEW: Rect = Rect::new(0.0, 0.0, 300.0, 200.0);

/// A button that approves, in what scrolls.
struct Asks {
    has_button: bool,
    /// Which call it is for.
    meaning: u64,
    /// Whether it is a box instead, checked or not. What a press on it means then says which way it turns.
    checked: Option<bool>,
    /// The call that takes its place as it is pressed, and whether its box is turned then too.
    next: Option<(u64, bool)>,
    /// How far down it all it stands.
    top: f32,
    /// How high the view is that it scrolls in.
    high: f32,
    /// Whether something is told over the page there, or a dialog open, which a press on it ends.
    told: bool,
    dialog: bool,
    /// Where that starts from the left.
    over: f32,
    /// Whether whoever paints the button asks how it is to look.
    asks: bool,
    /// Whether what has the focus is brought into view.
    brings: bool,
    list: List<(), ()>,
    approved: Vec<u64>,
    /// How often the other button was pressed, which can be taken back.
    before: usize,
}

impl App for Asks {
    type Id = u8;
    type Command = (u8, u64);

    fn page(&self) -> Page<'_, u8, (u8, u64)> {
        let mut page = Page::default();
        page.open(0, Control::inert("Call", Role::Group), Vec::new());
        self.list.declare(&mut page);
        page.add(FIELD, Control::button("Before", (FIELD, 0)));
        if self.has_button {
            let command = (APPROVE, self.meaning);
            let mut approve = Control::button("Approve", command);
            if let Some(checked) = self.checked {
                approve.name = format!("Always {}", self.meaning).into();
                approve.kind = native_interface::Kind::Check {
                    checked,
                    toggle: command,
                };
            }
            let approve = Control {
                is_final: true,
                meaning: Some(self.meaning + u64::from(self.checked == Some(true)) * 100),
                ..approve
            };
            page.add(APPROVE, approve);
        }
        page.close();
        if self.told {
            page.add(OVER, Control::button("Told", (OVER, 0)));
        }
        if self.dialog {
            page.layer(9, 1, None);
            page.open(9, Control::inert("Dialog", Role::Dialog), Vec::new());
            page.add(OVER, Control::button("Done", (OVER, 0)));
            page.close();
        }
        page
    }

    fn run(&mut self, (id, meaning): (u8, u64), _backend: &mut dyn Backend) {
        match id {
            APPROVE => {
                self.approved.push(meaning);
                let (meaning, turns) = self.next.take().unwrap_or((self.meaning, true));
                self.meaning = meaning;
                self.checked = self.checked.map(|it| it != turns);
            }
            FIELD => self.before += 1,
            OVER => (self.told, self.dialog) = (false, false),
            _ => {}
        }
    }

    fn show(&mut self, ui: &mut Ui<'_, u8>) {
        let theme = usual(false);
        ui.backend.fill(ui.window(), 0.0, theme.bg.base);
        let look = Look {
            width: 280.0,
            scale: 1.0,
            letters: 0,
            paint: 0,
            bar: (theme.muted, theme.ink),
        };
        let (at, has_button, asks) = (self.top, self.has_button, self.asks);
        let focus = ui.focus().filter(|_| self.brings).and_then(|id| match *id {
            FIELD => Some((10.0, 41.0)),
            APPROVE => Some((at, at + 31.0)),
            _ => None,
        });
        let paint = |ui: &mut Ui<'_, u8>, top: f32| {
            button(ui, &theme, Kind::Plain, &FIELD, |_, _| {
                Point::new(150.0, top + 10.0)
            });
            if has_button && !asks {
                ui.place(
                    &APPROVE,
                    Rect::sized(Point::new(20.0, top + at), 80.0, 30.0),
                );
            } else if has_button {
                button(ui, &theme, Kind::Plain, &APPROVE, |_, _| {
                    Point::new(20.0, top + at)
                });
            }
        };
        let view = Rect {
            bottom: VIEW.top + self.high,
            ..VIEW
        };
        self.list
            .show_one(ui, view, &look, (600.0, focus), (None, |_, _| None), paint);
        if self.told || self.dialog {
            let from = self.over;
            button(ui, &theme, Kind::Plain, &OVER, |_, _| Point::new(from, at));
        }
    }
}

/// A window whose button has just come, 100 points down.
fn open<D: Driver<Asks>>() -> D {
    let asks = Asks {
        has_button: false,
        meaning: 1,
        checked: None,
        next: None,
        top: 100.0,
        high: VIEW.height(),
        told: false,
        dialog: false,
        over: 20.0,
        asks: true,
        brings: false,
        list: List::new("asks", false),
        approved: Vec::new(),
        before: 0,
    };
    let mut window = D::open((300.0, 200.0), Watched::new(asks));
    window.frame();
    window.stand();
    window.app_mut().app.has_button = true;
    window.frame();
    window
}

const AT: Point = Point { x: 30.0, y: 110.0 };

/// Shows frames for this long, of 16 ms each.
fn pass<D: Driver<Asks>>(window: &mut D, seconds: f64) {
    for _ in 0..(seconds / 0.016) as usize {
        window.frame();
    }
}

/// What a press by a pointer or a finger approves.
fn press<D: Driver<Asks>>(window: &mut D, at: Point, is_finger: bool) -> Vec<u64> {
    for is_down in [true, false] {
        if is_finger {
            window.finger(at, is_down);
        } else {
            window.point(at);
            window.button(at, false, is_down);
        }
        window.frame();
    }
    std::mem::take(&mut window.app_mut().app.approved)
}

fn a_press_is_for_what_has_stood_where_it_is<D: Driver<Asks>>() {
    for is_finger in [false, true] {
        let mut window: D = open();
        assert_eq!(press(&mut window, AT, is_finger), [], "it has just come");
        pass(&mut window, 0.4);
        assert_eq!(press(&mut window, AT, is_finger), [], "nor is it seen yet");
        pass(&mut window, 0.4);
        assert_eq!(press(&mut window, AT, is_finger), [1]);
        // Something over it comes.
        window.app_mut().app.top = 140.0;
        window.frame();
        let there = Point::new(AT.x, 150.0);
        assert_eq!(press(&mut window, there, is_finger), [], "it has moved");
        pass(&mut window, 0.4);
        assert_eq!(press(&mut window, there, is_finger), [], "a little ago");
        pass(&mut window, 0.4);
        assert_eq!(press(&mut window, there, is_finger), [1]);
    }
}

fn a_key_is_for_what_has_stood_too<D: Driver<Asks>>() {
    for key in [Key::Space, Key::Enter] {
        let mut window: D = open();
        for _ in 0..3 {
            if window.app().focus() != Some(&APPROVE) {
                window.tab(false);
                window.frame();
            }
        }
        assert_eq!(window.app().focus(), Some(&APPROVE));
        let keyed = |window: &mut D| {
            window.press(key, Modifiers::NONE);
            std::mem::take(&mut window.app_mut().app.approved)
        };
        assert_eq!(keyed(&mut window), [], "{key:?}: it has just come");
        window.stand();
        assert_eq!(keyed(&mut window), [1], "{key:?}");
        window.app_mut().app.top = 140.0;
        window.frame();
        assert_eq!(keyed(&mut window), [], "{key:?}: it looks as if it can't");
        window.stand();
        assert_eq!(keyed(&mut window), [1], "{key:?}");
    }
}

fn who_scrolls_to_it_has_aimed_at_it<D: Driver<Asks>>() {
    for comes in [false, true] {
        let mut window: D = open();
        window.app_mut().app.top = 260.0;
        window.stand();
        window.point(AT);
        window.wheel(Wheel {
            points: -150.0,
            ..Wheel::default()
        });
        if comes {
            window.app_mut().app.top = 300.0;
        }
        window.frame();
        let at = Point::new(AT.x, if comes { 160.0 } else { 120.0 });
        let approved = press(&mut window, at, false);
        assert_eq!(approved.is_empty(), comes, "{approved:?}");
    }
}

/// The button has stood for long, out of view or in it, and the person knows the way there. What they do is by keys alone, and a
/// frame comes between any two parts of it.
fn what_a_key_goes_to_out_of_view_is_pressed_once_it_has_stood_in_view<D: Driver<Asks>>() {
    let tab = |window: &mut D| window.tab(false);
    let enter = |window: &mut D| {
        for is_down in [true, false] {
            window.key(Key::Enter, Modifiers::NONE, is_down);
        }
    };
    let both = |window: &mut D| {
        window.tab(false);
        for is_down in [true, false] {
            window.key(Key::Enter, Modifiers::NONE, is_down);
        }
    };
    type First<'a, D> = &'a dyn Fn(&mut D);
    // How far down the button is, where the focus is before, what they do first, and whether Enter counts then, at once.
    let ways: [(&str, f32, u8, First<'_, D>, bool); 6] = [
        ("Tab", 400.0, FIELD, &tab, false),
        ("Tab with Enter", 400.0, FIELD, &both, false),
        ("Enter", 400.0, APPROVE, &enter, false),
        ("Tab, in view", 100.0, FIELD, &tab, true),
        ("Tab, in view but for a part", 180.0, FIELD, &tab, true),
        ("Tab, less than half in view", 188.0, FIELD, &tab, false),
    ];
    for (what, top, from, first, counts) in ways {
        let mut window: D = open();
        let app = &mut window.app_mut().app;
        (app.top, app.brings) = (top, true);
        // The first one stays where the window had put the focus.
        for _ in 0..if from == APPROVE { 2 } else { 1 } {
            window.tab(false);
            window.frame();
        }
        assert_eq!(window.app().focus(), Some(&from), "{what}");
        window.point(AT);
        window.wheel(Wheel {
            points: 3000.0,
            ..Wheel::default()
        });
        window.stand();
        first(&mut window);
        window.frame();
        assert_eq!(window.app().focus(), Some(&APPROVE), "{what}");
        let keyed = |window: &mut D| {
            window.press(Key::Enter, Modifiers::NONE);
            std::mem::take(&mut window.app_mut().app.approved)
        };
        assert_eq!(keyed(&mut window), vec![1; usize::from(counts)], "{what}");
        window.stand();
        assert_eq!(keyed(&mut window), [1], "{what}: it has stood there");
    }
}

/// A page, a line and the end come at once, and nobody watches the button come. It stays pressable where it was in view.
fn what_a_key_scrolls_into_view_has_just_come<D: Driver<Asks>>() {
    let ways = [
        (Key::PageDown, 260.0, false),
        (Key::End, 500.0, false),
        (Key::Down, 190.0, false),
        (Key::Down, 150.0, true),
    ];
    for (key, top, counts) in ways {
        let mut window: D = open();
        window.app_mut().app.top = top;
        window.stand();
        let before = window.app().app.list.top(0);
        window.press(key, Modifiers::NONE);
        let by = before - window.app().app.list.top(0);
        assert!(by > 0.0, "{key:?} scrolls nothing");
        let at = Point::new(AT.x, top - by + 15.0);
        assert!(at.y > 0.0 && at.y < 200.0, "{key:?}: it is at {at:?}");
        let expected = vec![1; usize::from(counts)];
        assert_eq!(press(&mut window, at, false), expected, "{key:?}");
        window.stand();
        assert_eq!(press(&mut window, at, false), [1], "{key:?}: it has stood");
    }
}

/// The window rests before what is scrolled away has stood for its time, since nobody can see how that looks. Scrolled to, it
/// looks as it is.
fn what_comes_to_stand_out_of_view_leaves_nothing_to_show<D: Driver<Asks>>() {
    let mut window: D = open();
    window.app_mut().app.top = 400.0;
    window.frame();
    window.rest();
    let shows = window.screen();
    for frames in 0..40 {
        window.frame();
        assert!(
            window.screen() == shows,
            "it looks otherwise after {frames}"
        );
    }
    // Not on it, where it would look as what a press is about to be for.
    window.point(Point::new(200.0, 60.0));
    window.wheel(Wheel {
        points: -290.0,
        ..Wheel::default()
    });
    window.frame();
    let shows = window.screen();
    window.stand();
    assert!(window.screen() == shows, "it looked as if it took no press");
    assert_eq!(press(&mut window, Point::new(AT.x, 120.0), false), [1]);
}

/// Only what showed less than half of itself, and only where a press can't be taken back.
fn what_shows_as_more_of_the_view_does_has_just_come<D: Driver<Asks>>() {
    // The button is from 100 to 130 points down.
    for (high, is_new) in [
        (90.0, true),
        (101.0, true),
        (113.0, true),
        (116.0, false),
        (VIEW.height(), false),
    ] {
        let mut window: D = open();
        window.app_mut().app.high = high;
        window.stand();
        window.app_mut().app.high = VIEW.height();
        window.frame();
        assert_eq!(press(&mut window, AT, false).is_empty(), is_new, "{high}");
    }
    // Nor where it comes bit by bit, by less in each frame than a place is rounded by.
    let mut window: D = open();
    window.app_mut().app.high = 114.0;
    window.stand();
    for _ in 0..4 {
        window.app_mut().app.high += 0.5;
        window.frame();
    }
    let at = Point::new(AT.x, 105.0);
    assert_eq!(press(&mut window, at, false), [], "bit by bit");
    // The other one is from 10 down.
    let mut window: D = open();
    window.app_mut().app.high = 5.0;
    window.stand();
    window.app_mut().app.high = VIEW.height();
    window.frame();
    press(&mut window, Point::new(170.0, 20.0), false);
    assert_eq!(window.app().app.before, 1, "that one takes it at once");
}

/// A wheel that still glides by a point as a desktop makes the window larger brought no more than that point into view.
fn who_scrolls_by_less_than_what_shows_has_not_aimed_at_it<D: Driver<Asks>>() {
    // The button is from 100 to 130 points down, and none of it, or the first 12 points, showed.
    for (high, by, is_new) in [
        (90.0, 1.0, true),
        (112.0, 1.0, true),
        (90.0, 40.0, false),
        (112.0, 18.0, false),
    ] {
        let mut window: D = open();
        window.app_mut().app.high = high;
        window.stand();
        window.point(Point::new(AT.x, 50.0));
        window.wheel(Wheel {
            points: -by,
            ..Wheel::default()
        });
        window.app_mut().app.high = VIEW.height();
        window.frame();
        let at = Point::new(AT.x, 115.0 - by);
        let approved = press(&mut window, at, false);
        assert_eq!(approved.is_empty(), is_new, "{high}, {by}");
    }
}

fn what_another_takes_the_place_of_is_another<D: Driver<Asks>>() {
    let mut window: D = open();
    window.stand();
    window.app_mut().app.meaning = 2;
    window.frame();
    pass(&mut window, 0.3);
    assert_eq!(press(&mut window, AT, false), []);
    window.stand();
    assert_eq!(press(&mut window, AT, false), [2]);
}

/// Who presses, and scrolls while the second press of a double click can still come, brings it under that press, which was for
/// what lay there before. Once none can come, they have aimed at it as by any scrolling.
fn who_scrolls_it_under_a_double_click_has_not_aimed_at_it<D: Driver<Asks>>() {
    for is_finger in [false, true] {
        for (frames, is_new) in [(2, true), (WITHIN, true), (PAST, false)] {
            let mut window: D = open();
            window.app_mut().app.top = 260.0;
            window.stand();
            assert_eq!(press(&mut window, AT, is_finger), [], "nothing is there");
            // The press itself took two.
            for _ in 2..frames {
                window.frame();
            }
            window.point(AT);
            window.wheel(Wheel {
                points: -150.0,
                ..Wheel::default()
            });
            window.frame();
            let approved = press(&mut window, AT, is_finger);
            assert_eq!(approved.is_empty(), is_new, "{is_finger}, {frames} frames");
        }
    }
}

fn what_lay_over_it_was_pressed_and_not_it<D: Driver<Asks>>() {
    // Of what lies on no more than its corner the rest can be pressed meanwhile.
    for (is_dialog, over) in [(false, 20.0), (false, -10.0), (true, 20.0)] {
        for wait in [0.0, 0.2, 0.8] {
            let mut window: D = open();
            window.stand();
            let app = &mut window.app_mut().app;
            (app.told, app.dialog, app.over) = (!is_dialog, is_dialog, over);
            window.stand();
            assert_eq!(press(&mut window, AT, false), [], "it was for that");
            let app = &window.app().app;
            assert!(!app.told && !app.dialog, "{is_dialog}");
            pass(&mut window, wait);
            let approved = press(&mut window, AT, false);
            assert_eq!(
                approved.is_empty(),
                wait < 0.5,
                "{is_dialog}, {over}, {wait}"
            );
        }
    }
}

fn a_tool_names_what_it_means<D: Driver<Asks>>() {
    let mut window: D = open();
    window.frame();
    window.ask(Action::Click, node_id(&APPROVE));
    window.frame();
    assert_eq!(window.app().app.approved, [1]);
}

/// How the button looks in the last frame: as one that can be used, or can't.
fn looks_ready<D: Driver<Asks>>(window: &D) -> Option<bool> {
    let theme = usual(false);
    let mut marks = window.app().marks().iter();
    marks.find_map(|mark| match mark {
        Mark::Text(text) if text.text == "Approve" => Some(text.color == Some(theme.ink)),
        _ => None,
    })
}

/// Something that has the button come or move, and what it is.
type Change<D> = (&'static str, fn(&mut D));

/// In each frame after it came, after it was moved, after something on it went, after more of the view shows, and as a person scrolls: a press right after
/// that frame does as the frame showed. The frame in which it is ready comes by itself.
fn it_looks_as_the_next_press_finds_it<D: Driver<Asks>>() {
    let changes: [Change<D>; 5] = [
        ("it came", |_| {}),
        ("it moved", |window| {
            window.stand();
            window.app_mut().app.top = 104.0;
            window.frame();
        }),
        ("what lay on it went", |window| {
            window.app_mut().app.told = true;
            window.stand();
            window.app_mut().app.told = false;
            window.frame();
        }),
        ("the view was made higher", |window| {
            window.app_mut().app.high = 90.0;
            window.stand();
            window.app_mut().app.high = VIEW.height();
            window.frame();
        }),
        ("a dialog closed by a press there", |window| {
            window.app_mut().app.dialog = true;
            window.stand();
            window.click(AT);
        }),
    ];
    for (what, change) in changes {
        for by in ["pointer", "finger", "key"] {
            let mut was_off = 0;
            for frames in (0..40).step_by(3).chain(28..36) {
                let mut window: D = open();
                for _ in 0..3 {
                    if window.app().focus() != Some(&APPROVE) {
                        window.tab(false);
                        window.frame();
                    }
                }
                change(&mut window);
                window.app_mut().app.approved.clear();
                for _ in 0..frames {
                    window.frame();
                }
                let is_ready = looks_ready(&window) == Some(true);
                let approved = match by {
                    "key" => {
                        window.press(Key::Space, Modifiers::NONE);
                        std::mem::take(&mut window.app_mut().app.approved)
                    }
                    _ => press(&mut window, AT, by == "finger"),
                };
                let case = format!("{what}, {by}, {frames} frames");
                assert_eq!(approved.len(), usize::from(is_ready), "{case}");
                was_off += usize::from(!is_ready);
                assert!(frames < 34 || is_ready, "{case}");
            }
            assert!(was_off > 5, "{what}, {by}");
            // The window shows the change by itself.
            let mut window: D = open();
            change(&mut window);
            assert_eq!(looks_ready(&window), Some(false), "{what}");
            window.rest();
            assert_eq!(looks_ready(&window), Some(true), "{what}");
        }
    }
}

/// One that is painted without asking how it is to look may look ready and not be: no press is for it, however long it stood.
fn a_press_finds_what_the_paint_was_told_and_nothing_else<D: Driver<Asks>>() {
    let mut window: D = open();
    window.app_mut().app.asks = false;
    window.frame();
    window.stand();
    assert_eq!(press(&mut window, AT, false), []);
    window.app_mut().app.asks = true;
    window.frame();
    window.stand();
    assert_eq!(press(&mut window, AT, false), [1]);
}

/// Who has just turned a box may turn it back at once, by a press or by a key: it stands where it did, and they saw it turn.
/// One that turned by itself they haven't seen, nor one of another call that took its place as they pressed.
fn a_box_that_the_person_turned_takes_the_next_press_at_once<D: Driver<Asks>>() {
    for how in ["pointer", "finger", "key"] {
        let mut window: D = open();
        let press = |window: &mut D| {
            if how != "key" {
                return press(window, AT, how == "finger");
            }
            window.press(Key::Space, Modifiers::NONE);
            window.frame();
            std::mem::take(&mut window.app_mut().app.approved)
        };
        window.app_mut().app.checked = Some(false);
        while window.app().focus() != Some(&APPROVE) {
            window.tab(false);
            window.frame();
        }
        window.stand();
        for time in 0..3 {
            assert_eq!(press(&mut window), [1], "{how}: {time}");
        }
        window.app_mut().app.checked = Some(false);
        window.frame();
        assert_eq!(press(&mut window), [], "{how}: by itself");
        window.stand();
        for (call, turns) in [(2, false), (3, true)] {
            window.app_mut().app.next = Some((call, turns));
            assert_eq!(press(&mut window), [call - 1], "{how}");
            assert_eq!(press(&mut window), [], "{how}: another, {call}");
            window.stand();
        }
        assert_eq!(press(&mut window), [3], "{how}");
        // A key that is held turns it once.
        for _ in 0..40 {
            window.key(Key::Space, Modifiers::NONE, true);
            window.frame();
        }
        window.key(Key::Space, Modifiers::NONE, false);
        window.frame();
        let turned = std::mem::take(&mut window.app_mut().app.approved);
        assert_eq!(turned, [3], "{how}: held");
    }
}
