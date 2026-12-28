//! The name of a glyph's button, which shows once the pointer or the keyboard has rested there for half a second.

use crate::desk::{Desk, Id};
use crate::reading::{arrive, usual};
use native_components::{Label, button, glyph, glyph_button, line, select, select_height};
use native_contract::{Driver, Mark, WIDTH, Watched, keep_page};
use native_frame::App;
use native_interface::aria::Role;
use native_interface::{Control, Key, Kind, Modifiers, Press, SelectOption};
use native_surface::{Backend, Point, Rect};
use native_view::{Hint, Page, Ui};

on_each_backend!(
    a_glyph_s_name_shows_once_a_person_has_rested_on_it_for_half_a_second,
    a_glyph_that_goes_and_comes_back_shows_its_name_after_half_a_second_again,
    a_gray_glyph_says_why_to_who_rests_on_it,
    escape_hides_a_name_until_a_person_comes_back_and_does_what_it_does,
    a_hidden_name_stays_so_until_a_person_asks_again,
    a_name_stands_clear_of_the_controls_around_it,
    what_is_said_of_a_glyph_breaks_at_a_width_to_read_and_where_the_window_ends,
    a_hint_that_an_open_list_kept_away_is_not_there_once_it_closes,
    a_line_that_is_cut_may_say_all_of_itself_and_nothing_else,
);

/// How many frames a window here shows in a second.
const FRAMES: usize = 60;

fn is_shown<A: App>(window: &impl Driver<A>) -> bool {
    let mut marks = window.app().marks().iter();
    marks.any(|mark| matches!(mark, Mark::Text(text) if text.text == "Settings"))
}

/// How many frames go by until the name shows, or none within two seconds.
fn frames<A: App>(window: &mut impl Driver<A>) -> Option<usize> {
    (1..=2 * FRAMES).find(|_| {
        window.frame();
        is_shown(window)
    })
}

fn a_glyph_s_name_shows_once_a_person_has_rested_on_it_for_half_a_second<D: Driver<Desk>>() {
    let mut window = D::open((768.0, 700.0), Watched::new(Desk::new(usual(false), false)));
    window.frame();
    window.rest();
    assert!(!is_shown(&window), "with nobody there");
    let mut places = window.app().places();
    let gear = places.find(|(id, ..)| **id == Id::Gear);
    let at = gear.map(|(_, rect, _)| rect.center());
    let at = at.unwrap_or_else(|| panic!("no glyph"));
    drop(places);
    // Half a second, and the few frames in which a window takes in where the pointer is.
    let due = FRAMES / 2..=FRAMES / 2 + 4;
    window.point(at);
    let shown = frames(&mut window);
    assert!(shown.is_some_and(|it| due.contains(&it)), "{shown:?}");
    // The program shows the rest of its page after the glyph, and the name lies over all of it.
    let last = window.app().marks().last().and_then(|mark| match mark {
        Mark::Text(it) => Some(it.text.as_str()),
        _ => None,
    });
    assert_eq!(last, Some("Settings"));
    window.point(Point::new(1.0, 1.0));
    window.frame();
    assert!(!is_shown(&window), "the pointer has left");
    // By the keyboard, from when it came there.
    for _ in 0..10 {
        window.tab(false);
        window.frame();
        if window.app().focus() == Some(&Id::Gear) {
            break;
        }
    }
    assert_eq!(window.app().focus(), Some(&Id::Gear));
    let shown = frames(&mut window);
    assert!(shown.is_some_and(|it| due.contains(&(it + 1))), "{shown:?}");
    window.tab(false);
    window.frame();
    assert!(!is_shown(&window), "the focus has left");
}

/// A page with one glyph, or without it.
struct Gear(bool);

const GEAR: Rect = Rect::new(20.0, 20.0, 80.0, 50.0);

impl App for Gear {
    type Id = u8;
    type Command = ();

    fn page(&self) -> Page<'_, u8, ()> {
        let mut page = Page::default();
        if self.0 {
            page.add(0, Control::button("Settings", ()));
        }
        page
    }

    fn run(&mut self, (): (), _backend: &mut dyn Backend) {}

    fn show(&mut self, ui: &mut Ui<'_, u8>) {
        if self.0 {
            let face = (glyph::octicons::GEAR, Some("S"));
            glyph_button(ui, &usual(false), &0, face, GEAR);
        }
    }
}

fn a_glyph_that_goes_and_comes_back_shows_its_name_after_half_a_second_again<D: Driver<Gear>>() {
    let mut window = D::open((300.0, 200.0), Watched::new(Gear(true)));
    window.frame();
    window.point(GEAR.center());
    assert!(frames(&mut window).is_some());
    window.app_mut().app.0 = false;
    for _ in 0..3 {
        window.frame();
    }
    assert!(!is_shown(&window), "with no glyph there");
    window.app_mut().app.0 = true;
    let shown = frames(&mut window);
    assert!(shown.is_some_and(|it| it >= FRAMES / 2), "{shown:?}");
}

/// A glyph that can't be used, whose name is said with why.
struct Gray;

impl App for Gray {
    type Id = u8;
    type Command = ();

    fn page(&self) -> Page<'_, u8, ()> {
        let mut page = Page::default();
        let larger = Control {
            refused: Some("They can't be larger.".to_owned()),
            about: Some("Ctrl++".to_owned()),
            ..Control::button("Larger", ())
        };
        page.add(0, larger);
        page
    }

    fn run(&mut self, (): (), _backend: &mut dyn Backend) {}

    fn show(&mut self, ui: &mut Ui<'_, u8>) {
        glyph_button(ui, &usual(false), &0, (glyph::octicons::GEAR, None), GEAR);
    }
}

fn a_gray_glyph_says_why_to_who_rests_on_it<D: Driver<Gray>>() {
    let mut window = D::open((400.0, 200.0), Watched::new(Gray));
    window.frame();
    window.point(GEAR.center());
    for _ in 0..FRAMES {
        window.frame();
    }
    let mut marks = window.app().marks().iter();
    let is_said =
        |mark: &Mark| matches!(mark, Mark::Text(it) if it.text == "Larger: They can't be larger.");
    assert!(marks.any(is_said));
}

/// A page of glyphs, the first of which is the one with the name, that counts what Escape did.
struct Around {
    places: Vec<Rect>,
    /// Where a control stands that a dialog lies over.
    covered: Option<Rect>,
    closed: usize,
}

impl App for Around {
    type Id = usize;
    type Command = ();

    fn page(&self) -> Page<'_, usize, ()> {
        let mut page = Page::default();
        let escape = Press {
            key: Key::Escape,
            modifiers: Modifiers::NONE,
            repeated: false,
            composed: false,
        };
        if self.covered.is_some() {
            page.cover(Some("A dialog lies over it".to_owned()));
            page.add(98, Control::button("Covered", ()));
            page.cover(None);
        }
        let all = Control::inert("All", Role::Group);
        page.open(99, all, vec![(escape, ())]);
        for (index, _) in self.places.iter().enumerate() {
            let name = if index == 0 { "Settings" } else { "Other" };
            page.add(index, Control::button(name, ()));
        }
        page.close();
        page
    }

    fn run(&mut self, (): (), _backend: &mut dyn Backend) {
        self.closed += 1;
    }

    fn show(&mut self, ui: &mut Ui<'_, usize>) {
        let covered = self.covered.iter().map(|place| (98, place));
        for (index, place) in covered.chain(self.places.iter().enumerate()) {
            let face = (glyph::octicons::GEAR, None);
            glyph_button(ui, &usual(false), &index, face, *place);
        }
    }
}

fn around<D: Driver<Around>>(places: Vec<Rect>) -> D {
    let page = Around {
        places,
        covered: None,
        closed: 0,
    };
    let mut window = D::open((300.0, 200.0), Watched::new(page));
    window.frame();
    window
}

fn escape_hides_a_name_until_a_person_comes_back_and_does_what_it_does<D: Driver<Around>>() {
    let mut window: D = around(vec![GEAR, Rect::new(200.0, 20.0, 260.0, 50.0)]);
    let closed = |window: &D| window.app().app.closed;
    window.point(GEAR.center());
    window.press(Key::Escape, Modifiers::NONE);
    window.frame();
    assert_eq!(
        closed(&window),
        1,
        "before the name shows, the key is the page's"
    );
    assert!(frames(&mut window).is_some());
    // Held, it does so once.
    for _ in 0..3 {
        window.key(Key::Escape, Modifiers::NONE, true);
        window.frame();
        assert!(!is_shown(&window));
        assert_eq!(closed(&window), 2, "one press hides it and is the page's");
    }
    window.key(Key::Escape, Modifiers::NONE, false);
    assert_eq!(frames(&mut window), None, "while the pointer stays");
    window.point(Point::new(1.0, 199.0));
    window.frame();
    window.point(GEAR.center());
    assert!(frames(&mut window).is_some(), "once it has come back");
    // By the keyboard too.
    window.point(Point::new(1.0, 199.0));
    for _ in 0..3 {
        window.tab(false);
        window.frame();
        if window.app().focus() == Some(&0) {
            break;
        }
    }
    assert!(frames(&mut window).is_some());
    window.press(Key::Escape, Modifiers::NONE);
    window.frame();
    assert_eq!(closed(&window), 3);
    assert_eq!(frames(&mut window), None, "while the focus stays");
    window.tab(false);
    window.frame();
    window.tab(true);
    assert!(
        frames(&mut window).is_some(),
        "once the focus has come back"
    );
}

/// Whatever the press led to, as a dialog over the glyph that is closed again: the pointer hasn't gone anywhere, and then the
/// focus hasn't. The pointer that has left and comes back asks for the name, though the focus never left, and the focus asks
/// for it once neither was there.
fn a_hidden_name_stays_so_until_a_person_asks_again<D: Driver<Around>>() {
    let other = Rect::new(200.0, 20.0, 260.0, 50.0);
    let away = Point::new(100.0, 199.0);
    for by_escape in [false, true] {
        let mut window: D = around(vec![GEAR, other]);
        window.point(GEAR.center());
        assert!(frames(&mut window).is_some());
        window.click(GEAR.center());
        window.frame();
        assert!(!is_shown(&window), "it goes");
        assert_eq!(frames(&mut window), None, "while the pointer stays");
        let places = std::mem::take(&mut window.app_mut().app.places);
        assert_eq!(frames(&mut window), None);
        window.app_mut().app.places = places;
        assert_eq!(frames(&mut window), None, "though the glyph went and came");
        // The first shows where the focus is, on the glyph.
        for back in [false, false, true] {
            window.tab(back);
            window.frame();
        }
        assert_eq!(window.app().focus(), Some(&0));
        if by_escape {
            window.press(Key::Escape, Modifiers::NONE);
            window.frame();
        }
        window.point(away);
        assert_eq!(frames(&mut window), None, "the focus is there still");
        for _ in 0..2 {
            window.point(GEAR.center());
            assert!(frames(&mut window).is_some(), "the pointer has come back");
            window.point(away);
            window.frame();
            assert!(!is_shown(&window), "the focus hasn't");
        }
        // Hidden again, while both are there.
        window.point(GEAR.center());
        assert!(frames(&mut window).is_some());
        window.press(Key::Escape, Modifiers::NONE);
        window.frame();
        assert_eq!(frames(&mut window), None, "both are there still");
        window.tab(false);
        window.frame();
        assert_eq!(frames(&mut window), None, "the pointer is there still");
        window.point(away);
        window.frame();
        window.point(GEAR.center());
        assert!(frames(&mut window).is_some(), "once it has come back");
        // By the keyboard.
        window.point(away);
        window.frame();
        window.tab(true);
        assert!(frames(&mut window).is_some());
        window.press(Key::Enter, Modifiers::NONE);
        window.frame();
        assert_eq!(frames(&mut window), None, "while the focus stays");
    }
}

fn a_name_stands_clear_of_the_controls_around_it<D: Driver<Around>>() {
    let own = Rect::new(120.0, 80.0, 180.0, 110.0);
    let below = Rect::new(100.0, 116.0, 200.0, 146.0);
    let above = Rect::new(100.0, 44.0, 200.0, 74.0);
    let right = Rect::new(186.0, 80.0, 246.0, 110.0);
    let left = Rect::new(54.0, 80.0, 114.0, 110.0);
    type Side = fn(Rect, Rect) -> bool;
    let beside = Rect::new(58.0, 116.0, 118.0, 146.0);
    let cases: [(&[Rect], Side); 5] = [
        (&[], |name, own| name.top >= own.bottom),
        // Still below, from its control's own side.
        (&[beside], |name, own| {
            name.top >= own.bottom && name.left >= 118.0 && name.left < own.right
        }),
        (&[below], |name, own| name.bottom <= own.top),
        (&[below, above], |name, own| name.left >= own.right),
        (&[below, above, right], |name, own| name.right <= own.left),
    ];
    let name = |window: &D| {
        let mut marks = window.app().marks().iter();
        marks.find_map(|mark| match mark {
            Mark::Text(text) if text.text == "Settings" => Some(text.rect),
            _ => None,
        })
    };
    for (others, stands) in cases {
        let mut window: D = around([&[own], others].concat());
        window.point(own.center());
        assert!(frames(&mut window).is_some());
        let name = name(&window).unwrap_or(own);
        assert!(stands(name, own), "{name:?} with {others:?}");
    }
    // What a dialog lies over can't be pressed, so the name keeps clear of nothing there.
    let mut window: D = around(vec![own]);
    window.app_mut().app.covered = Some(below);
    window.frame();
    window.point(own.center());
    assert!(frames(&mut window).is_some());
    assert!(name(&window).is_some_and(|it| it.top >= own.bottom));
    // With no room at all it still shows.
    let mut window: D = around(vec![own, below, above, right, left]);
    window.point(own.center());
    assert!(frames(&mut window).is_some());
}

/// A page with one glyph that has more said about it than a small window is wide.
struct Told;

impl App for Told {
    type Id = u8;
    type Command = ();

    fn page(&self) -> Page<'_, u8, ()> {
        let mut page = Page::default();
        let mut gear = Control::button("Settings", ());
        gear.about = Some("what they are for, ".repeat(6));
        page.add(0, gear);
        page
    }

    fn run(&mut self, (): (), _backend: &mut dyn Backend) {}

    fn show(&mut self, ui: &mut Ui<'_, u8>) {
        let face = (glyph::octicons::GEAR, None);
        glyph_button(ui, &usual(false), &0, face, GEAR);
    }
}

fn what_is_said_of_a_glyph_breaks_at_a_width_to_read_and_where_the_window_ends<D: Driver<Told>>() {
    // However wide the window, a line has some forty letters.
    let widest = said_in::<D>((1280.0, 200.0)).width();
    assert!((200.0..=400.0).contains(&widest), "{widest}");
    said_in::<D>((300.0, 200.0));
}

/// Where the hint shows in a window of this size, which holds all of it, on more than one line.
fn said_in<D: Driver<Told>>(size: (f32, f32)) -> Rect {
    let mut window = D::open(size, Watched::new(Told));
    window.frame();
    window.point(GEAR.center());
    for _ in 0..FRAMES {
        window.frame();
    }
    let mut marks = window.app().marks().iter();
    let said = marks.find_map(|mark| match mark {
        Mark::Text(text) if text.text.starts_with("Settings (") => Some(text),
        _ => None,
    });
    let said = said.unwrap_or_else(|| panic!("no hint"));
    assert!(said.lines.len() > 1, "{} lines", said.lines.len());
    let at = said.rect;
    assert!(at.left >= 0.0 && at.right <= size.0, "{at:?}");
    assert!(at.top >= 0.0 && at.bottom <= size.1, "{at:?}");
    at
}

/// A select, and a link whose address shows at once, as a link's does.
struct Leads(&'static str);

impl App for Leads {
    type Id = u8;
    type Command = ();

    fn page(&self) -> Page<'_, u8, ()> {
        let mut page = Page::default();
        let options = ["Apple", "Fig"].map(|name| SelectOption::new(name, ()));
        let kind = Kind::Select {
            chosen: Some(0),
            options: options.to_vec(),
        };
        page.add(0, Control::new("Fruit", kind));
        page.add(1, Control::button("Link", ()));
        page
    }

    fn run(&mut self, (): (), _backend: &mut dyn Backend) {}

    fn show(&mut self, ui: &mut Ui<'_, u8>) {
        let theme = usual(false);
        let high = select_height(ui, &theme, &0, (200.0, Label::Above));
        let own = Rect::sized(Point::new(20.0, 100.0), 200.0, high);
        select(ui, &theme, &0, (own, Label::Above, "Nothing"));
        ui.place(&1, GEAR);
        let hint = Hint {
            words: ui.words(self.0, theme.words(theme.ink)),
            ground: theme.bg.base,
            pad: (4.0, 4.0),
            gap: 4.0,
            waits: false,
        };
        ui.hint(&1, GEAR, hint);
    }
}

/// While a list is open no hint shows, and none of those frames' is left for the frame that closes it: the link leads
/// elsewhere by then.
fn a_hint_that_an_open_list_kept_away_is_not_there_once_it_closes<D: Driver<Leads>>() {
    let shown = |window: &D| -> Vec<&'static str> {
        let marks = || window.app().marks().iter();
        let is_there =
            |it: &&str| marks().any(|mark| matches!(mark, Mark::Text(text) if text.text == *it));
        ["old.example", "new.example"]
            .into_iter()
            .filter(is_there)
            .collect()
    };
    let mut window = D::open((300.0, 400.0), Watched::new(Leads("old.example")));
    window.frame();
    arrive(&mut window);
    window.point(GEAR.center());
    window.frame();
    window.frame();
    assert_eq!(shown(&window), ["old.example"]);
    window.press(Key::Enter, Modifiers::NONE);
    window.frame();
    assert!(shown(&window).is_empty(), "the list is open");
    window.app_mut().app.0 = "new.example";
    window.key(Key::Escape, Modifiers::NONE, true);
    window.frame();
    assert_eq!(shown(&window), ["new.example"]);
}

/// A line that does nothing and is cut, over the middle of the window, where the contract points. It is called `name`.
struct Cut {
    is_dark: bool,
    name: String,
    more: More,
}

/// What a line does besides, under the pointer.
#[derive(Clone, Copy, PartialEq)]
enum More {
    Nothing,
    /// A box is painted there too.
    Box,
    /// These words are its hint, cut or not.
    Hint(&'static str),
}

impl App for Cut {
    type Id = Id;
    type Command = ();

    fn page(&self) -> Page<'_, Id, ()> {
        let mut page = Page::default();
        page.add(Id::Send, Control::button("Send", ()));
        page.add(Id::Gear, Control::inert(self.name.as_str(), Role::Text));
        page
    }

    fn run(&mut self, (): (), _backend: &mut dyn Backend) {}

    fn show(&mut self, ui: &mut Ui<'_, Id>) {
        let theme = usual(self.is_dark);
        let window = ui.window();
        ui.backend.fill(window, 0.0, theme.bg.base);
        button(
            ui,
            &theme,
            native_components::Kind::Plain,
            &Id::Send,
            |_, _| Point::new(10.0, 10.0),
        );
        let place = Rect::new(20.0, 60.0, window.right - 20.0, window.bottom - 20.0);
        let style = theme.small(theme.ink);
        if let More::Hint(words) = self.more {
            // Before the line's own, so that it is the one that shows.
            let hint = Hint {
                words: ui.words(words, theme.small(theme.bg.base)),
                ground: theme.ink,
                pad: (4.0, 2.0),
                gap: 2.0,
                waits: true,
            };
            ui.hint(&Id::Gear, place, hint);
        }
        line(ui, &theme, (&Id::Gear, &self.name), (place, style));
        if self.more == More::Box && ui.pointer_on(&Id::Gear).is_some() {
            ui.backend.fill(place, 0.0, theme.bg.hover);
        }
    }
}

/// The contract holds that nothing reacts to the pointer which does nothing. The whole of a line that is cut is no reaction.
fn a_line_that_is_cut_may_say_all_of_itself_and_nothing_else<D: Driver<Cut>>() {
    let long = "a line that goes on ".repeat(40);
    let short = "a line".to_owned();
    for (name, more, is_kept) in [
        (&long, More::Nothing, true),
        (&long, More::Hint("another thing"), false),
        (&long, More::Box, false),
        (&short, More::Nothing, true),
        (&short, More::Hint("a line"), false),
    ] {
        let kept = std::panic::catch_unwind(|| {
            keep_page::<D, _>(WIDTH, |look| Cut {
                is_dark: look.dark,
                name: name.clone(),
                more,
            })
        });
        let told = kept.err().map(|it| it.downcast_ref::<String>().cloned());
        let told = told.map(Option::unwrap_or_default);
        match told {
            None => assert!(is_kept),
            Some(told) => {
                let is_it = told.contains("changes what shows");
                assert!(!is_kept && is_it, "{told}");
            }
        }
    }
}
