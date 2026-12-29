//! A sound that is seen: the same whenever the place in it is, and no frame more than that takes.

use crate::reading::usual;
use native_components::{Theme, Wave, wave};
use native_contract::{Driver, Mark, PAST, Watched};
use native_frame::App;
use native_interface::Control;
use native_interface::aria::Role;
use native_surface::{Backend, Color, Rect};
use native_view::{Page, Ui};
use std::time::Duration;

on_egui!(
    a_place_in_a_sound_has_one_picture,
    a_bar_keeps_its_height_as_it_passes,
    silence_is_a_row_of_dots_and_what_isn_t_known_a_line,
    a_voice_stands_out_of_a_hiss,
    nothing_is_before_a_sound_nor_after_it,
    with_less_motion_only_the_line_moves,
    it_asks_for_a_frame_while_it_plays_and_is_seen_alone,
);

const SIZE: (f32, f32) = (700.0, 400.0);
/// A bar of it, in seconds.
const EACH: f64 = 0.035;
/// From here to there it is silent.
const SILENT: (f64, f64) = (20.0, 24.0);

struct Hall {
    theme: Theme,
    at: f64,
    length: f64,
    /// Up to where it is known.
    known: f64,
    plays: bool,
    is_still: bool,
    /// Whether it is a voice over a constant hiss, a fifth as loud.
    hisses: bool,
    top: f32,
}

impl Hall {
    fn new() -> Self {
        Self {
            theme: usual(false),
            at: 10.01,
            length: 60.0,
            known: 60.0,
            plays: false,
            is_still: false,
            hisses: false,
            top: 50.0,
        }
    }

    fn place(&self) -> Rect {
        Rect::new(40.0, self.top, 660.0, self.top + 300.0)
    }
}

/// No two stretches near each other are as loud.
fn loud(from: f64) -> f32 {
    if (SILENT.0..SILENT.1).contains(&from) {
        return 0.0;
    }
    let turn = (from / EACH).round() * 0.618;
    0.2 + 0.8 * (turn - turn.floor()) as f32
}

impl App for Hall {
    type Id = u8;
    type Command = ();

    fn page(&self) -> Page<'_, u8, ()> {
        let mut page = Page::default();
        page.add(0, Control::inert("Page", Role::Main));
        page
    }

    fn run(&mut self, (): (), _: &mut dyn Backend) {}

    fn show(&mut self, ui: &mut Ui<'_, u8>) {
        let window = ui.window();
        ui.place(&0, window);
        let (known, length) = (self.known, self.length);
        let hisses = self.hisses;
        let told = Wave {
            at: self.at,
            length: Some(length),
            plays: self.plays,
            is_still: self.is_still,
            loudness: &|from, each, count| {
                let stretches = (0..count).map(|it| from + each * it as f64);
                // The last stretch may go on past the end.
                let known = |it: f64| {
                    (it + each <= known || known >= length).then(|| match hisses {
                        true if (10.0..10.5).contains(&it) => 1.0,
                        true => 0.2,
                        false => loud(it),
                    })
                };
                stretches.map(known).collect()
            },
        };
        wave(ui, &self.theme, &told, self.place());
    }
}

fn opened<D: Driver<Hall>>(change: impl FnOnce(&mut Hall)) -> D {
    let mut hall = Hall::new();
    change(&mut hall);
    let mut window = D::open(SIZE, Watched::new(hall));
    settle(&mut window);
    window
}

fn settle<D: Driver<Hall>>(window: &mut D) {
    for _ in 0..PAST {
        window.frame();
    }
}

fn went<D: Driver<Hall>>(window: &mut D, at: f64) -> Vec<(Rect, Color)> {
    window.app_mut().app.at = at;
    window.frame();
    window.frame();
    drawn(window)
}

/// All that is drawn of it, from left to right, but the line at the place that is heard.
fn drawn<D: Driver<Hall>>(window: &D) -> Vec<(Rect, Color)> {
    let ink = window.app().app.theme.ink;
    let fills = window.app().marks().iter().filter_map(|mark| match mark {
        Mark::Fill(rect, color) if *color != ink => Some((*rect, *color)),
        _ => None,
    });
    fills.collect()
}

/// Where the line is.
fn line<D: Driver<Hall>>(window: &D) -> f32 {
    let ink = window.app().app.theme.ink;
    let mut lines = window.app().marks().iter().filter_map(|mark| match mark {
        Mark::Fill(rect, color) if *color == ink => Some(rect.center().x),
        _ => None,
    });
    lines
        .next_back()
        .unwrap_or_else(|| panic!("the line is drawn"))
}

fn near(one: f32, other: f32) -> bool {
    (one - other).abs() < 0.05
}

fn a_place_in_a_sound_has_one_picture<D: Driver<Hall>>() {
    let mut window: D = opened(|_| {});
    let first = drawn(&window);
    assert!(first.len() > 80, "{}", first.len());
    // As long as it stands there, however long that is, and whichever way it came.
    for _ in 0..30 {
        window.frame();
    }
    assert_eq!(drawn(&window), first);
    assert_ne!(went(&mut window, 12.5), first);
    assert_eq!(went(&mut window, 10.01), first);
    window.app_mut().app.plays = true;
    window.frame();
    assert_eq!(drawn(&window), first, "it says nothing of playing");
}

fn a_bar_keeps_its_height_as_it_passes<D: Driver<Hall>>() {
    let mut window: D = opened(|_| {});
    // Without those at the sides, which are cut there.
    let whole = |all: &[(Rect, Color)]| -> Vec<Rect> {
        all[3..all.len() - 3].iter().map(|it| it.0).collect()
    };
    let first = whole(&drawn(&window));
    let apart = first[1].left - first[0].left;
    let mut pairs = first.windows(2);
    assert!(pairs.all(|it| !near(it[0].height(), it[1].height())));
    for part in [0.25, 0.5, 1.0] {
        let next = whole(&went(&mut window, 10.01 + EACH * part));
        let moved = first[20].moved(-apart * part as f32, 0.0);
        let same = |it: &&Rect| near(it.left, moved.left) && near(it.height(), moved.height());
        assert_eq!(next.iter().filter(same).count(), 1, "{part}: {moved:?}");
    }
}

fn silence_is_a_row_of_dots_and_what_isn_t_known_a_line<D: Driver<Hall>>() {
    let mut window: D = opened(|it| (it.at, it.known) = (22.0, 23.0));
    let theme = window.app().app.theme.clone();
    let all = drawn(&window);
    let Some((unknown, dots)) = all.split_last() else {
        panic!("it is drawn");
    };
    assert!(dots.len() > 40);
    // What is silent just before and after the place that is heard.
    let middle = SIZE.0 / 2.0;
    let is_near = |it: &&(Rect, Color)| (it.0.center().x - middle).abs() < 100.0;
    for (dot, _) in dots.iter().filter(is_near) {
        assert!(near(dot.width(), dot.height()), "{dot:?}");
    }
    assert!(near(unknown.0.height(), theme.width.thin), "{unknown:?}");
    assert!(unknown.0.width() > 20.0 * unknown.0.height());
    // It gives way to what is read, and nothing that stood has moved.
    window.app_mut().app.known = 60.0;
    window.frame();
    let known = drawn(&window);
    assert_eq!(known[..dots.len()], *dots);
    assert!(known.len() > all.len());
}

/// A bar is as high as the sound is loud, and not by its root, which would make a fifth nearly a half.
fn a_voice_stands_out_of_a_hiss<D: Driver<Hall>>() {
    for is_still in [false, true] {
        let mut window: D = opened(|it| (it.hisses, it.is_still, it.at) = (true, is_still, 10.2));
        let heights = drawn(&window).into_iter().map(|it| it.0.height());
        let (mut low, mut high): (Vec<f32>, Vec<f32>) = (Vec::new(), Vec::new());
        for height in heights {
            if height > 100.0 { &mut high } else { &mut low }.push(height);
        }
        assert!(low.len() > 30 && !high.is_empty(), "{is_still}");
        let most = high.iter().copied().fold(0.0, f32::max);
        assert!(
            low.iter().all(|it| near(it * 5.0, most)),
            "{is_still}: {low:?} of {most}"
        );
        window.rest();
    }
}

fn nothing_is_before_a_sound_nor_after_it<D: Driver<Hall>>() {
    let mut window: D = opened(|it| it.at = 0.0);
    let middle = SIZE.0 / 2.0;
    let all = drawn(&window);
    assert!(all.len() > 40 && all.iter().all(|it| it.0.left >= middle));
    let all = went(&mut window, 60.0);
    // The last bar stands for less than the others where the sound ends in it.
    let apart = window.app().app.theme.em(0.4);
    let ends = |it: &(Rect, Color)| it.0.left <= middle + apart;
    assert!(all.len() > 40 && all.iter().all(ends));
    assert!(near(line(&window), middle));
}

fn with_less_motion_only_the_line_moves<D: Driver<Hall>>() {
    let mut window: D = opened(|it| (it.is_still, it.at) = (true, 15.0));
    let place = window.app().app.place();
    let (first, before) = (drawn(&window), line(&window));
    let heard = window.app().app.theme.primary.solid;
    let count = |all: &[(Rect, Color)]| all.iter().filter(|it| it.1 == heard).count();
    let next = went(&mut window, 45.0);
    let after = line(&window);
    assert!(first.iter().map(|it| it.0).eq(next.iter().map(|it| it.0)));
    // It is all of the sound, so a half further is half of the way, and as many more are heard.
    let half = (after - before) / place.width();
    assert!((0.45..=0.5).contains(&half), "{before} to {after}");
    let share = (count(&next) - count(&first)) as f32 / first.len() as f32;
    assert!((0.48..=0.52).contains(&share), "{share}");
}

fn it_asks_for_a_frame_while_it_plays_and_is_seen_alone<D: Driver<Hall>>() {
    let mut window: D = opened(|_| {});
    window.rest();
    assert_eq!(window.wakes(), None, "it is paused");
    window.app_mut().app.plays = true;
    settle(&mut window);
    assert_eq!(window.wakes(), Some(Duration::ZERO), "it moves in each");
    // The line of a still one goes on by a pixel in a tenth of a second here.
    window.app_mut().app.is_still = true;
    settle(&mut window);
    let next = window.wakes().unwrap_or_default().as_secs_f64();
    assert!((0.03..=0.11).contains(&next), "{next}");
    for is_still in [false, true] {
        (window.app_mut().app.is_still, window.app_mut().app.top) = (is_still, 900.0);
        window.rest();
        assert_eq!(window.wakes(), None, "it is out of view");
        assert_eq!(drawn(&window), []);
    }
}
