//! The bar of a player on a page that scrolls: how a person drags its two sliders, by whatever they act with, and what the
//! program and a tool hear of that.

#![allow(clippy::unwrap_used, reason = "a test fails where one does")]

use crate::reading::usual;
use native_components::{
    InPlayer, Kind, Loudness, Player, PlayerAct, PlayerBar, Theme, button, look, ring,
};
use native_contract::{Driver, Look, Mark, PAST, WITHIN, Watched, keep, keep_low};
use native_frame::App;
use native_interface::aria::{Action, Role};
use native_interface::{Control, Key, Modifiers, node_id};
use native_surface::{Backend, Point, Rect, Wheel};
use native_view::{List, Page, Ui};
use std::time::Duration;

on_egui!(
    a_place_is_dragged_past_its_ends_and_sought_once_as_it_is_let_go,
    a_press_on_the_thumb_moves_nothing_by_itself,
    a_drag_is_over_without_a_word_where_it_is_for_nothing_any_more,
    a_drag_goes_on_within_a_length_that_is_known_better,
    how_loud_it_is_is_told_as_it_is_dragged_once_a_frame,
    the_keys_move_a_slider_and_never_the_page,
    an_arrow_that_is_held_stops_at_the_next_file,
    a_tool_moves_a_slider_by_a_step_and_to_a_value,
    a_tool_hears_no_second_of_a_place_that_runs_by_itself,
    a_wheel_over_a_slider_and_a_finger_on_a_refused_one_scroll_the_page,
    the_second_press_of_a_double_click_does_nothing_on_the_bar_that_came,
    a_press_as_the_bar_comes_is_for_nothing,
    play_and_pause_take_turns_and_no_press_is_for_the_other,
    a_player_wakes_its_window_while_it_plays_and_is_seen,
    the_time_and_all_beside_it_keep_still,
    a_bar_keeps_the_contract_in_each_of_its_states,
    the_example_keeps_the_contract,
);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Id {
    Page,
    /// What stands where the bar comes.
    Start,
    In(InPlayer),
}

#[derive(Clone, Debug, PartialEq)]
enum Do {
    Start,
    Act(PlayerAct),
}

struct Hall {
    theme: Theme,
    list: List<(), ()>,
    player: Player,
    bar: PlayerBar,
    /// Whether the bar is there, or what it takes the place of.
    is_open: bool,
    /// Whether its place has the shape of a sound.
    is_shaped: bool,
    /// Whether the page says that the two take turns.
    takes_turns: bool,
    did: Vec<Do>,
}

/// How far down the page the bar stands, and how high the page is.
const TOP: f32 = 100.0;
const LONG: f32 = 1500.0;
const SIZE: (f32, f32) = (700.0, 400.0);

fn ready() -> Player {
    Player {
        plays: false,
        at: 60.0,
        length: Some(180.0),
        volume: 0.5,
        is_muted: false,
        refused: None,
        which: 1,
    }
}

impl Hall {
    fn new(theme: Theme, player: Player) -> Self {
        Self {
            theme,
            list: List::new("page", false),
            player,
            bar: PlayerBar::default(),
            is_open: true,
            is_shaped: false,
            takes_turns: true,
            did: Vec::new(),
        }
    }
}

impl App for Hall {
    type Id = Id;
    type Command = Do;

    fn page(&self) -> Page<'_, Id, Do> {
        let mut page = Page::default();
        page.open(Id::Page, Control::inert("Page", Role::Main), Vec::new());
        page.scrolls("page");
        if self.is_open {
            let makes_way = self.takes_turns.then_some(Id::Start);
            (self.bar).declare(&mut page, &self.player, Id::In, Do::Act, makes_way);
            if !self.takes_turns {
                // A group of its own, which is nothing to the bar's.
                page.alternate([Id::Start]);
            }
        } else {
            page.add(Id::Start, Control::button("Start it", Do::Start));
        }
        page.close();
        page.slide = Some(|id, value| match id {
            Id::In(part) => part.slid(value).map(Do::Act),
            _ => None,
        });
        page
    }

    fn run(&mut self, act: Do, _backend: &mut dyn Backend) {
        self.did.push(act.clone());
        match act {
            Do::Start => self.is_open = true,
            Do::Act(act) => _ = self.player.asked(act),
        }
    }

    fn show(&mut self, ui: &mut Ui<'_, Id>) {
        let theme = self.theme.clone();
        let window = ui.window();
        ui.backend.fill(window, 0.0, theme.bg.base);
        ui.place(&Id::Page, window);
        let look = look(&theme, window.width());
        let (bar, player, is_open) = (&mut self.bar, &self.player, self.is_open);
        let is_shaped = self.is_shaped;
        let width = window.width() - 48.0;
        let is_in = matches!(ui.focus(), Some(Id::In(_)));
        let high = bar.height(ui, &theme, player, width);
        let size = (LONG, is_in.then_some((TOP, TOP + high)));
        self.list
            .show_one(ui, window, &look, size, (None, |_, _| None), |_, _| {});
        let top = self.list.top(0) + TOP;
        ui.within(window, |ui| {
            if is_open {
                let rect = Rect::sized(Point::new(24.0, top), width, high);
                // All of it is known but its end.
                let shape = |_: f64, _: f64, count: usize| {
                    let known = |it: usize| (it * 10 < count * 9).then_some(0.4);
                    (0..count).map(known).collect()
                };
                let shape: Loudness<'_> = &shape;
                let shape = is_shaped.then_some((shape, theme.bg.base));
                bar.show(ui, &theme, player, Id::In, (rect, shape));
            } else {
                button(ui, &theme, Kind::Plain, &Id::Start, |_, _| {
                    Point::new(200.0, top)
                });
            }
        });
        if ui.is_marked(&Id::Page) {
            ring(ui, &theme, window.inset(theme.space.xs2, theme.space.xs2));
        }
    }
}

fn opened<D: Driver<Hall>>(player: Player) -> D {
    let mut window = D::open(SIZE, Watched::new(Hall::new(usual(false), player)));
    settle(&mut window);
    window
}

/// Waits until what came last has its place, and no press is one of a double click.
fn settle<D: Driver<Hall>>(window: &mut D) {
    for _ in 0..PAST {
        window.frame();
    }
}

const PLACE: Id = Id::In(InPlayer::Place);
const VOLUME: Id = Id::In(InPlayer::Volume);
const PLAY: Id = Id::In(InPlayer::Play);

fn rect<D: Driver<Hall>>(window: &D, id: Id) -> Rect {
    let mut places = window.app().places();
    places.find(|it| *it.0 == id).unwrap().1
}

/// Where the middle of a slider's thumb is drawn: the last circle in its place, or on the shape of a sound the last upright that
/// is as high as the slider.
fn thumb<D: Driver<Hall>>(window: &D, id: Id) -> Point {
    let place = rect(window, id);
    let mut circles = window.app().marks().iter().filter_map(|mark| match mark {
        Mark::Fill(it, _) if (it.width() - it.height()).abs() < 0.01 => Some(it.center()),
        Mark::Fill(it, _) if it.width() < 9.0 && it.height() == place.height() => Some(it.center()),
        _ => None,
    });
    circles.rfind(|at| place.contains(*at)).unwrap()
}

/// Where the thumb is at a share of the way.
fn at<D: Driver<Hall>>(window: &D, id: Id, share: f32) -> Point {
    let (place, half) = (rect(window, id), window.app().app.theme.size.m / 2.0);
    let long = place.width() - 2.0 * half;
    Point::new(place.left + half + long * share, place.center().y)
}

/// Puts the pointer, or a finger, down, or lifts it.
fn hold<D: Driver<Hall>>(window: &mut D, at: Point, is_finger: bool, is_down: bool) {
    if is_finger {
        window.finger(at, is_down);
    } else {
        window.point(at);
        window.button(at, false, is_down);
    }
}

fn did<D: Driver<Hall>>(window: &mut D) -> Vec<PlayerAct> {
    let did = std::mem::take(&mut window.app_mut().app.did);
    let acts = did.into_iter().filter_map(|it| match it {
        Do::Act(act) => Some(act),
        Do::Start => None,
    });
    acts.collect()
}

fn scrolled<D: Driver<Hall>>(window: &D) -> f32 {
    -window.app().app.list.top(0)
}

fn near(one: Point, other: Point) -> bool {
    (one.x - other.x).abs() < 0.6
}

fn a_place_is_dragged_past_its_ends_and_sought_once_as_it_is_let_go<D: Driver<Hall>>() {
    for (is_finger, is_shaped) in [(false, false), (true, false), (false, true), (true, true)] {
        let mut window: D = opened(Player {
            plays: true,
            ..ready()
        });
        window.app_mut().app.is_shaped = is_shaped;
        window.frame();
        let low = at(&window, PLACE, 0.25);
        hold(&mut window, low, is_finger, true);
        window.frame();
        assert!(near(thumb(&window, PLACE), low), "it goes to the press");
        for (x, y, share, time) in [
            (0.75, 0.0, 0.75, "2:15"),
            (1.4, 90.0, 1.0, "3:00"),
            (-0.2, 200.0, 0.0, "0:00"),
            (0.5001, -60.0, 0.5, "1:30"),
        ] {
            window.point(at(&window, PLACE, x).moved(0.0, y));
            // The sound plays on meanwhile.
            window.app_mut().app.player.at += 1.0;
            window.frame();
            let due = at(&window, PLACE, share);
            assert!(near(thumb(&window, PLACE), due), "finger: {is_finger}, {x}");
            window.frame();
            assert!(near(thumb(&window, PLACE), due), "finger: {is_finger}, {x}");
            let says = |mark: &Mark| matches!(mark, Mark::Text(it) if it.text == time);
            assert!(window.app().marks().iter().any(says), "{time}");
        }
        assert_eq!(did(&mut window), [], "nothing is sought on the way");
        assert_eq!(scrolled(&window), 0.0, "the page doesn't scroll");
        let end = at(&window, PLACE, 0.5);
        // It goes on, and is let go in the same frame.
        window.point(at(&window, PLACE, 0.6));
        hold(&mut window, end, is_finger, false);
        window.frame();
        let acts = did(&mut window);
        let [PlayerAct::Seek(to)] = acts[..] else {
            panic!("{acts:?}");
        };
        assert!((to - 90.0).abs() < 0.5, "{to}");
        window.frame();
        assert!(near(thumb(&window, PLACE), end));
        // A whole press in one frame seeks too.
        hold(&mut window, low, is_finger, true);
        hold(&mut window, low, is_finger, false);
        window.frame();
        assert!(matches!(did(&mut window)[..], [PlayerAct::Seek(to)] if (to - 45.0).abs() < 0.5));
        window.point(end);
        window.frame();
        assert_eq!(did(&mut window), [], "it is let go");
        assert_eq!(window.app().focus(), Some(&PLACE));
    }
}

fn a_press_on_the_thumb_moves_nothing_by_itself<D: Driver<Hall>>() {
    for off in [-5.0, 0.0, 5.0] {
        let mut window: D = opened(ready());
        let start = thumb(&window, PLACE);
        let from = start.moved(off, 0.0);
        hold(&mut window, from, false, true);
        window.frame();
        assert!(near(thumb(&window, PLACE), start), "{off}");
        hold(&mut window, from, false, false);
        window.frame();
        assert_eq!(did(&mut window), [], "{off}");
        // Dragged, it keeps as far from the pointer as it was.
        hold(&mut window, from, false, true);
        window.point(from.moved(40.0, 0.0));
        window.frame();
        assert!(near(thumb(&window, PLACE), start.moved(40.0, 0.0)), "{off}");
    }
}

fn a_drag_is_over_without_a_word_where_it_is_for_nothing_any_more<D: Driver<Hall>>() {
    type Ends<D> = (&'static str, fn(&mut D));
    let ends: [Ends<D>; 5] = [
        ("another file", |it| it.app_mut().app.player.which += 1),
        ("refused", |it| {
            it.app_mut().app.player.refused = Some("It is being read".to_owned());
        }),
        ("gone", |it| it.app_mut().app.is_open = false),
        ("the window is left", |it| it.lose()),
        ("Escape", |it| it.press(Key::Escape, Modifiers::NONE)),
    ];
    for (why, end) in ends {
        for frames in 0..2 {
            let mut window: D = opened(ready());
            let (from, to) = (at(&window, PLACE, 0.1), at(&window, PLACE, 0.8));
            hold(&mut window, from, false, true);
            window.frame();
            window.point(to);
            window.frame();
            end(&mut window);
            for _ in 0..frames {
                window.frame();
            }
            window.point(to.moved(9.0, 0.0));
            hold(&mut window, to, false, false);
            window.frame();
            assert_eq!(did(&mut window), [], "{why}, {frames}");
            let app = &mut window.app_mut().app;
            (app.player, app.is_open) = (ready(), true);
            settle(&mut window);
            let now = thumb(&window, PLACE);
            assert!(near(now, at(&window, PLACE, 1.0 / 3.0)), "{why}, {frames}");
            window.click(from);
            window.frame();
            assert_eq!(did(&mut window).len(), 1, "{why}: the next is a new one");
        }
    }
}

fn a_drag_goes_on_within_a_length_that_is_known_better<D: Driver<Hall>>() {
    for (length, stays, goes) in [(200.0, 135.0, 100.0), (90.0, 90.0, 45.0)] {
        for moves in [false, true] {
            let mut window: D = opened(ready());
            let (from, to) = (at(&window, PLACE, 0.1), at(&window, PLACE, 0.75));
            hold(&mut window, from, false, true);
            window.frame();
            window.point(to);
            window.frame();
            window.app_mut().app.player.length = Some(length);
            window.frame();
            window.frame();
            // It has what the time said, or as near as there is, until the pointer moves on.
            let now = thumb(&window, PLACE);
            let share = (stays / length) as f32;
            assert!(near(now, at(&window, PLACE, share)), "{length}");
            let last = if moves { at(&window, PLACE, 0.5) } else { to };
            window.point(last);
            hold(&mut window, last, false, false);
            window.frame();
            let acts = did(&mut window);
            let [PlayerAct::Seek(it)] = acts[..] else {
                panic!("{length}: {acts:?}");
            };
            let due = if moves { goes } else { stays };
            assert!((it - due).abs() < 0.5, "{length}, {moves}: {it}");
        }
        // Escape is still to ask for nothing.
        let mut window: D = opened(ready());
        let (from, to) = (at(&window, PLACE, 0.1), at(&window, PLACE, 0.75));
        hold(&mut window, from, false, true);
        window.point(to);
        window.frame();
        window.app_mut().app.player.length = Some(50.0);
        window.frame();
        window.press(Key::Escape, Modifiers::NONE);
        window.frame();
        assert_eq!(did(&mut window), []);
    }
}

fn how_loud_it_is_is_told_as_it_is_dragged_once_a_frame<D: Driver<Hall>>() {
    let muted = Player {
        is_muted: true,
        ..ready()
    };
    let mut window: D = opened(muted);
    let volume = |window: &mut D| match did(window)[..] {
        [PlayerAct::Volume(volume)] => volume,
        [] => f64::NAN,
        ref many => panic!("{many:?}"),
    };
    let first = at(&window, VOLUME, 0.2);
    hold(&mut window, first, false, true);
    window.frame();
    assert!((volume(&mut window) - 0.2).abs() < 0.01);
    assert!(!window.app().app.player.is_muted);
    for share in [0.3, 0.5, 0.7] {
        window.point(at(&window, VOLUME, share));
    }
    window.frame();
    assert!((volume(&mut window) - 0.7).abs() < 0.01, "the last of them");
    window.frame();
    assert!(volume(&mut window).is_nan(), "nothing moved");
    window.point(at(&window, VOLUME, 2.0));
    window.frame();
    assert_eq!(volume(&mut window), 1.0);
    window.press(Key::Escape, Modifiers::NONE);
    window.frame();
    assert_eq!(volume(&mut window), 0.5, "as it was");
    let last = at(&window, VOLUME, 0.1);
    hold(&mut window, last, false, false);
    window.frame();
    assert!(volume(&mut window).is_nan());
}

fn the_keys_move_a_slider_and_never_the_page<D: Driver<Hall>>() {
    let mut window: D = opened(ready());
    window.click(thumb(&window, PLACE));
    window.frame();
    for (key, due) in [
        (Key::Right, Some(65.0)),
        (Key::Up, Some(70.0)),
        (Key::Left, Some(65.0)),
        (Key::Down, Some(60.0)),
        (Key::PageUp, Some(90.0)),
        (Key::PageDown, Some(60.0)),
        (Key::End, Some(180.0)),
        (Key::PageUp, None),
        (Key::Right, None),
        (Key::End, None),
        (Key::Home, Some(0.0)),
        (Key::PageDown, None),
        (Key::Down, None),
        // It does nothing here, and is no less the slider's.
        (Key::Space, None),
    ] {
        window.press(key, Modifiers::NONE);
        window.frame();
        window.frame();
        let due: Vec<_> = due.map(PlayerAct::Seek).into_iter().collect();
        assert_eq!(did(&mut window), due, "{key:?}");
        assert_eq!(scrolled(&window), 0.0, "{key:?}");
    }
    // Two of them in one frame go on from each other.
    window.press(Key::Right, Modifiers::NONE);
    window.press(Key::Right, Modifiers::NONE);
    window.frame();
    let both = [PlayerAct::Seek(5.0), PlayerAct::Seek(10.0)];
    assert_eq!(did(&mut window), both);
    // While a hand has it, it is where the hand has it.
    let (from, to) = (at(&window, PLACE, 0.3), at(&window, PLACE, 0.5));
    hold(&mut window, from, false, true);
    window.frame();
    window.press(Key::End, Modifiers::NONE);
    window.point(to);
    window.frame();
    assert_eq!(did(&mut window), []);
    hold(&mut window, to, false, false);
    window.frame();
    assert_eq!(did(&mut window).len(), 1);
}

fn an_arrow_that_is_held_stops_at_the_next_file<D: Driver<Hall>>() {
    let mut window: D = opened(ready());
    window.click(thumb(&window, PLACE));
    window.frame();
    let hold = |window: &mut D, repeated: bool, due: &[f64], why: &str| {
        if !repeated {
            window.key(Key::Right, Modifiers::NONE, false);
        }
        // Without a release between two, the later one is of a key that is held.
        window.key(Key::Right, Modifiers::NONE, true);
        window.frame();
        let due: Vec<_> = due.iter().copied().map(PlayerAct::Seek).collect();
        assert_eq!(did(window), due, "{why}");
        assert_eq!(scrolled(window), 0.0, "{why}");
    };
    hold(&mut window, false, &[65.0], "pressed");
    hold(&mut window, true, &[70.0], "held");
    window.app_mut().app.player.length = Some(200.0);
    hold(&mut window, true, &[75.0], "a better length");
    let player = &mut window.app_mut().app.player;
    (player.which, player.at) = (2, 0.0);
    window.frame();
    hold(&mut window, true, &[], "the next file");
    hold(&mut window, true, &[], "the next file, and still held");
    hold(&mut window, false, &[5.0], "pressed anew");
    hold(&mut window, true, &[10.0], "and held");
}

fn a_tool_moves_a_slider_by_a_step_and_to_a_value<D: Driver<Hall>>() {
    let mut window: D = opened(ready());
    let node = node_id(&PLACE);
    let told = window.told(|heard| heard.nodes[&node].clone());
    assert_eq!(told.role, Role::Slider);
    let range = told.range.unwrap();
    assert_eq!((range.now, range.ends), (60.0, (0.0, 180.0)));
    assert_eq!(told.value.as_deref(), Some("1 minute of 3 minutes"));
    let ask = |window: &mut D, act: fn(&mut D)| {
        act(window);
        window.frame();
        did(window)
    };
    let up: fn(&mut D) = |it| it.ask(Action::Increment, node_id(&PLACE));
    let down: fn(&mut D) = |it| it.ask(Action::Decrement, node_id(&PLACE));
    let to: fn(&mut D) = |it| it.ask_value(node_id(&PLACE), 100.0);
    let far: fn(&mut D) = |it| it.ask_value(node_id(&PLACE), 999.0);
    let none: fn(&mut D) = |it| it.ask_value(node_id(&PLACE), f64::NAN);
    for (act, due) in [(up, 65.0), (down, 60.0), (to, 100.0), (far, 180.0)] {
        assert_eq!(ask(&mut window, act), [PlayerAct::Seek(due)]);
    }
    assert_eq!(ask(&mut window, none), []);
    let from = at(&window, PLACE, 0.5);
    hold(&mut window, from, false, true);
    window.frame();
    for act in [up, down, to] {
        assert_eq!(ask(&mut window, act), [], "a hand has it");
    }
    window.press(Key::Escape, Modifiers::NONE);
    window.app_mut().app.player.refused = Some("It is being read".to_owned());
    window.frame();
    for act in [up, down, to] {
        assert_eq!(ask(&mut window, act), [], "it is refused");
    }
}

fn a_tool_hears_no_second_of_a_place_that_runs_by_itself<D: Driver<Hall>>() {
    let mut window: D = opened(Player {
        plays: true,
        ..ready()
    });
    let heard = |window: &D| {
        let node = window.told(|heard| heard.nodes[&node_id(&PLACE)].clone());
        (
            node.value.as_ref().unwrap().to_string(),
            node.range.unwrap().now,
        )
    };
    let go = |window: &mut D, at: f64| {
        window.app_mut().app.player.at = at;
        window.frame();
    };
    // Read by nobody now, it is told with each second, and with nothing between two.
    go(&mut window, 61.25);
    assert_eq!(
        heard(&window),
        ("1 minute 1 second of 3 minutes".to_owned(), 61.25)
    );
    go(&mut window, 61.75);
    assert_eq!(heard(&window).1, 61.25);
    // As the focus comes it is told as it is.
    let thumb = thumb(&window, PLACE);
    window.app_mut().app.player.at = 62.0;
    window.click(thumb);
    window.frame();
    let first = heard(&window);
    assert_eq!(first, ("1 minute 2 seconds of 3 minutes".to_owned(), 62.0));
    for at in [63.0, 64.5, 70.0] {
        go(&mut window, at);
        assert_eq!(heard(&window), first);
    }
    window.press(Key::Right, Modifiers::NONE);
    window.frame();
    let moved = ("1 minute 15 seconds of 3 minutes".to_owned(), 75.0);
    assert_eq!(heard(&window), moved, "what they did is told");
    go(&mut window, 80.0);
    assert_eq!(heard(&window), moved);
    window.app_mut().app.player.plays = false;
    window.frame();
    assert_eq!(heard(&window).1, 80.0, "it stands still");
}

fn a_wheel_over_a_slider_and_a_finger_on_a_refused_one_scroll_the_page<D: Driver<Hall>>() {
    let mut window: D = opened(ready());
    let over = at(&window, PLACE, 0.5);
    window.point(over);
    window.frame();
    window.wheel(Wheel {
        points: -40.0,
        lines: 0.0,
    });
    for _ in 0..3 {
        window.frame();
    }
    assert!((scrolled(&window) - 40.0).abs() < 1.0);
    assert_eq!(did(&mut window), []);

    let refused = Some("It is being read".to_owned());
    let mut window: D = opened(Player { refused, ..ready() });
    let from = at(&window, PLACE, 0.5);
    window.finger(from, true);
    window.frame();
    for step in 1..=5 {
        window.point(from.moved(0.0, -10.0 * step as f32));
        window.frame();
    }
    assert!(scrolled(&window) > 20.0, "{}", scrolled(&window));
    assert_eq!(did(&mut window), []);
}

fn the_second_press_of_a_double_click_does_nothing_on_the_bar_that_came<D: Driver<Hall>>() {
    for is_finger in [false, true] {
        for (frames, takes_turns) in [(1, true), (WITHIN, true), (WITHIN, false), (PAST, true)] {
            let mut window: D = opened(ready());
            let app = &mut window.app_mut().app;
            (app.is_open, app.takes_turns) = (false, takes_turns);
            settle(&mut window);
            let start = rect(&window, Id::Start).center();
            for is_down in [true, false] {
                hold(&mut window, start, is_finger, is_down);
                window.frame();
            }
            assert!(rect(&window, PLACE).contains(start), "it lies there now");
            for _ in 0..frames {
                window.frame();
            }
            hold(&mut window, start, is_finger, true);
            window.point(start.moved(3.0, 0.0));
            window.frame();
            hold(&mut window, start, is_finger, false);
            window.frame();
            // By the page's word alone, and not for longer than a double click takes.
            let is_for_it = !takes_turns || frames == PAST;
            let case = format!("{frames}, {takes_turns}, finger: {is_finger}");
            assert_eq!(did(&mut window).len(), usize::from(is_for_it), "{case}");
        }
    }
}

/// The program starts it by itself, and a person was just about to press what stood there.
fn a_press_as_the_bar_comes_is_for_nothing<D: Driver<Hall>>() {
    for (frames, makes_way, due) in [(1, true, 0), (12, true, 1), (1, false, 1)] {
        let mut window: D = opened(ready());
        let place = at(&window, PLACE, 0.8);
        let app = &mut window.app_mut().app;
        (app.is_open, app.takes_turns) = (false, makes_way);
        settle(&mut window);
        window.app_mut().app.is_open = true;
        for _ in 0..frames {
            window.frame();
        }
        window.click(place);
        window.frame();
        let case = format!("{frames} frames, makes way: {makes_way}");
        assert_eq!(did(&mut window).len(), due, "{case}");
    }
}

/// What each act makes of it, and the place that a sound has to go to for that.
#[test]
fn a_player_stands_as_it_was_asked_to() {
    let mut player = ready();
    let muted = Player {
        is_muted: true,
        ..ready()
    };
    for (act, to, due) in [
        (PlayerAct::Mute(true), None, muted.clone()),
        (
            PlayerAct::Volume(0.2),
            None,
            Player {
                volume: 0.2,
                ..ready()
            },
        ),
        (PlayerAct::Volume(0.5), None, ready()),
        (
            PlayerAct::Play,
            None,
            Player {
                plays: true,
                ..ready()
            },
        ),
        (
            PlayerAct::Seek(180.0),
            Some(180.0),
            Player {
                plays: true,
                at: 180.0,
                ..ready()
            },
        ),
        (
            PlayerAct::Pause,
            None,
            Player {
                at: 180.0,
                ..ready()
            },
        ),
        (
            PlayerAct::Play,
            Some(0.0),
            Player {
                plays: true,
                at: 0.0,
                ..ready()
            },
        ),
    ] {
        assert_eq!(player.asked(act), to, "{act:?}");
        assert_eq!(player, due, "{act:?}");
    }
    // Where nobody knows its end, it is at none.
    let mut endless = Player {
        length: None,
        ..muted
    };
    assert_eq!(endless.asked(PlayerAct::Play), None);
}

fn play_and_pause_take_turns_and_no_press_is_for_the_other<D: Driver<Hall>>() {
    let mut window: D = opened(ready());
    let play = rect(&window, PLAY).center();
    // A double click plays, or pauses, and doesn't undo that.
    for due in [PlayerAct::Play, PlayerAct::Pause] {
        for _ in 0..2 {
            window.click(play);
            for _ in 0..9 {
                window.frame();
            }
        }
        assert_eq!(did(&mut window), [due]);
        settle(&mut window);
        assert_eq!(rect(&window, PLAY).center(), play);
    }
    // The sound ends just before a person presses Pause: they don't start it again.
    for (frames, due) in [(1, 0), (40, 1)] {
        for by_key in [false, true] {
            window.app_mut().app.player.plays = true;
            settle(&mut window);
            window.app_mut().app.player.plays = false;
            for _ in 0..frames {
                window.frame();
            }
            if by_key {
                window.press(Key::Space, Modifiers::NONE);
            } else {
                window.click(play);
            }
            window.frame();
            assert_eq!(did(&mut window).len(), due, "{frames}, key: {by_key}");
            settle(&mut window);
        }
    }
    // Nor where it ends between the press and the release.
    window.app_mut().app.player.plays = true;
    settle(&mut window);
    hold(&mut window, play, false, true);
    window.frame();
    window.app_mut().app.player.plays = false;
    window.frame();
    hold(&mut window, play, false, false);
    window.frame();
    assert_eq!(did(&mut window), []);
}

fn a_player_wakes_its_window_while_it_plays_and_is_seen<D: Driver<Hall>>() {
    let mut window: D = opened(ready());
    window.rest();
    assert_eq!(window.wakes(), None, "it is paused");
    // The next pixel of three minutes is some half a second away, that of ten seconds nearer than a frame has to be.
    for (length, at, least, most) in [
        (180.0, 60.0, 0.2, 1.0),
        (180.0, 60.95, 0.03, 0.06),
        (10.0, 0.0, 0.03, 0.04),
        (36_000.0, 0.0, 0.9, 1.01),
    ] {
        let player = &mut window.app_mut().app.player;
        (player.plays, player.length, player.at) = (true, Some(length), at);
        for _ in 0..12 {
            window.frame();
        }
        let next = window.wakes().unwrap_or(Duration::MAX).as_secs_f64();
        assert!((least..=most).contains(&next), "{length}, {at}: {next}");
    }
    window.point(Point::new(300.0, 300.0));
    window.wheel(Wheel {
        points: -600.0,
        lines: 0.0,
    });
    for _ in 0..12 {
        window.frame();
    }
    assert!(scrolled(&window) > 500.0);
    window.rest();
    assert_eq!(window.wakes(), None, "it is out of view");
}

fn the_time_and_all_beside_it_keep_still<D: Driver<Hall>>() {
    let places = |window: &D| {
        let parts = [
            InPlayer::Play,
            InPlayer::Place,
            InPlayer::Time,
            InPlayer::Mute,
        ];
        parts.map(|it| rect(window, Id::In(it)))
    };
    for (size, text, length, has_volume, lines) in [
        (700.0, 16.0, 180.0, true, 1),
        (359.0, 16.0, 180.0, true, 2),
        (332.0, 24.0, 180.0, false, 2),
        (332.0, 24.0, 10_800.0, false, 3),
    ] {
        let player = Player {
            length: Some(length),
            at: 0.0,
            ..ready()
        };
        let hall = Hall::new(usual(false).with_text(text), player);
        let mut window = D::open((size, 400.0), Watched::new(hall));
        for _ in 0..3 {
            window.frame();
        }
        let first = places(&window);
        let mut tops: Vec<f32> = first.iter().map(|it| it.center().y.round()).collect();
        tops.dedup();
        assert_eq!(tops.len(), lines, "{size}, {text}, {length}: {first:?}");
        let there = window.app().places().any(|it| *it.0 == VOLUME);
        assert_eq!(there, has_volume, "{size}, {text}, {length}");
        assert_eq!(window.used().find(&VOLUME).is_some(), has_volume);
        for at in [1.0, 11.0, 48.0, 119.0, length] {
            window.app_mut().app.player.at = at;
            window.frame();
            assert_eq!(places(&window), first, "{at}");
        }
        // What is written lies in its place, and nothing over the bar's edge.
        for place in first {
            assert!(
                place.left >= 23.9 && place.right <= size - 23.9,
                "{place:?}"
            );
        }
    }
}

/// The example shows the bar in each way that it can stand.
#[path = "../../examples/player/app.rs"]
mod example;

fn worn(look: Look) -> Theme {
    let theme = usual(look.dark);
    if look.large {
        theme.with_text(Theme::LARGEST)
    } else {
        theme
    }
}

fn a_bar_keeps_the_contract_in_each_of_its_states<D: Driver<Hall>>() {
    for (_, player) in example::states() {
        // One that plays never comes to rest, which the contract asks for. It looks otherwise by its button's glyph alone.
        // A program may tell files apart by a hash, which is any number.
        let which = u64::MAX;
        let player = Player { which, ..player };
        for is_shaped in [false, true] {
            let hall = |look: Look| Hall {
                is_shaped,
                ..Hall::new(worn(look), player.clone())
            };
            keep::<D, Hall>(hall);
            keep_low::<D, Hall>(hall, &[]);
        }
    }
}

fn the_example_keeps_the_contract<D: Driver<example::Players>>() {
    keep::<D, example::Players>(|look| example::Players::new(worn(look)));
}
