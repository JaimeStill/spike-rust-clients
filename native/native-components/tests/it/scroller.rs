//! A region that scrolls, by the keyboard: Tab stops at one whose end no other stop reaches, and the keys that nothing
//! else hears move the innermost one around the focus.

use crate::reading::usual;
use native_components::{Kind, Theme, button, ring};
use native_toolkit::contract::{Driver, WIDTH, Watched, keep, keep_page};
use native_toolkit::controls::aria::Role;
use native_toolkit::controls::{self, Key, Modifiers};
use native_toolkit::{App, Backend, Control, List, Many, Page, Point, Rect, Ui};

on_each_backend!(
    a_region_that_scrolls_is_a_stop_only_while_no_other_stop_reaches_its_end,
    each_key_that_scrolls_a_page_scrolls_the_region_around_the_focus,
    a_region_that_is_a_stop_keeps_the_contract,
    only_a_scroll_bar_that_is_there_may_react_at_the_edge_of_a_region,
);

const HEIGHT: f32 = 300.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Id {
    Top,
    /// What the region stands in, where something does.
    Frame,
    Body,
    Inside,
    /// One of a list's controls, which stands where `Inside` does.
    Listed,
}

/// A button above a region of lines, with a button in the region, or none.
struct Sheet {
    theme: Theme,
    list: List<u8, ()>,
    lines: u8,
    /// How far down the region its button stands, in lines.
    button: Option<u8>,
    /// Whether that button is a list's.
    is_listed: bool,
    /// What the region stands in.
    frame: Option<Rect>,
    /// A region whose right edge looks otherwise with the pointer on it, though nothing says that it does anything.
    hot: Option<Id>,
}

/// The one control of a list.
struct One;

impl Many<Id, ()> for One {
    fn count(&self) -> usize {
        1
    }

    fn id(&self, _: usize) -> Id {
        Id::Listed
    }

    fn index(&self, id: &Id) -> Option<usize> {
        (*id == Id::Listed).then_some(0)
    }

    fn control(&self, _: usize) -> Control<()> {
        Control::new("More", controls::Kind::Link(()))
    }

    fn version(&self) -> u64 {
        0
    }

    fn stop(&self) -> Option<usize> {
        None
    }
}

impl Sheet {
    fn new(lines: u8, button: Option<u8>) -> Self {
        Self {
            theme: usual(false),
            list: List::new("body", false),
            lines,
            button,
            is_listed: false,
            frame: None,
            hot: None,
        }
    }

    /// How far it is scrolled.
    fn offset(&self) -> f64 {
        self.list.distance(HEIGHT) - f64::from(HEIGHT) + f64::from(self.view().top)
    }

    fn view(&self) -> Rect {
        Rect::new(10.0, 60.0, WIDTH * 0.3 + 6.0, HEIGHT - 10.0)
    }
}

const LINE: f32 = 30.0;

impl App for Sheet {
    type Id = Id;
    type Command = ();

    fn page(&self) -> Page<'_, Id, ()> {
        let mut page = Page::default();
        page.add(Id::Top, Control::button("Close", ()));
        if self.frame.is_some() {
            page.open(Id::Frame, Control::inert("Desk", Role::Main), Vec::new());
        }
        page.open(Id::Body, Control::inert("Notes", Role::Region), Vec::new());
        page.scrolls("body");
        if self.is_listed {
            page.add_many("links", One);
        } else if self.button.is_some() {
            page.add(Id::Inside, Control::button("More", ()));
        }
        page.close();
        if self.frame.is_some() {
            page.close();
        }
        page
    }

    fn run(&mut self, (): (), _backend: &mut dyn Backend) {}

    fn show(&mut self, ui: &mut Ui<'_, Id>) {
        let theme = self.theme.clone();
        ui.backend.fill(ui.window(), 0.0, theme.bg.base);
        button(ui, &theme, Kind::Plain, &Id::Top, |_, _| {
            Point::new(10.0, 10.0)
        });
        if let Some(frame) = self.frame {
            ui.place(&Id::Frame, frame);
        }
        let view = self.view();
        ui.place(&Id::Body, view);
        let height = LINE * f32::from(self.lines);
        if self.list.rows().is_empty() {
            self.list.replace(0..0, vec![(0, height, (0.0, 0.0))], 0);
        }
        let look = native_components::look(&theme, view.width());
        let mut lay = |_: &mut dyn Backend, _: &u8, (): &mut ()| height;
        self.list.settle(ui.budget(), view, &look, &mut lay);
        self.list.scroll(ui, view);
        let part = self.button.map(|it| {
            let top = f32::from(it) * LINE;
            (top, top + LINE)
        });
        if ui.has_gone() && ui.focus() == Some(&Id::Inside) {
            self.list.reveal(ui.budget(), 0, &mut lay, |()| part);
        }
        self.list.settle(ui.budget(), view, &look, &mut lay);
        let top = self.list.top(0);
        ui.within(view, |ui| {
            for line in 0..self.lines {
                let at = Point::new(view.left + 8.0, top + LINE * f32::from(line));
                if self.button == Some(line) {
                    let id = if self.is_listed {
                        Id::Listed
                    } else {
                        Id::Inside
                    };
                    button(ui, &theme, Kind::Plain, &id, |_, _| at);
                } else {
                    let words = ui.words(&format!("Line {line}"), theme.words(theme.ink));
                    ui.backend.text(at, &words, None);
                }
            }
        });
        let (_, track) = List::<u8, ()>::divide(view);
        self.list.paint_bar(ui, track);
        if ui.is_marked(&Id::Body) {
            ring(ui, &theme, view);
        }
        let hot = self.hot.map(|id| {
            let frame = self.frame.filter(|_| id == Id::Frame);
            (id, List::<u8, ()>::divide(frame.unwrap_or(view)).1)
        });
        if let Some((id, strip)) = hot
            && ui.pointer_on(&id).is_some_and(|at| strip.contains(at))
        {
            ui.backend.fill(strip, 0.0, theme.bg.control);
        }
    }
}

fn open<D: Driver<Sheet>>(lines: u8, button: Option<u8>) -> D {
    let mut window = D::open((WIDTH, HEIGHT), Watched::new(Sheet::new(lines, button)));
    window.frame();
    window.rest();
    window
}

/// Every stop of Tab, from the first.
fn stops<D: Driver<Sheet>>(window: &mut D) -> Vec<Id> {
    let mut stops: Vec<Id> = Vec::new();
    for _ in 0..4 {
        let now = window.app().focus().copied();
        let now = now.unwrap_or_else(|| panic!("no focus"));
        if stops.contains(&now) {
            break;
        }
        stops.push(now);
        window.tab(false);
        window.frame();
        window.rest();
    }
    stops
}

fn a_region_that_scrolls_is_a_stop_only_while_no_other_stop_reaches_its_end<D: Driver<Sheet>>() {
    for (lines, button, expected, why) in [
        (30, None, &[Id::Top, Id::Body][..], "nothing in it"),
        (3, None, &[Id::Top], "all of it shows"),
        (30, Some(29), &[Id::Top, Id::Inside], "a button at its end"),
        (
            30,
            Some(2),
            &[Id::Top, Id::Body, Id::Inside],
            "lines after its button",
        ),
    ] {
        let mut window = open::<D>(lines, button);
        assert_eq!(stops(&mut window), expected, "{why}");
    }
    // Once the window shows all of it, it is no stop, and the focus isn't left on it.
    let mut window = open::<D>(12, None);
    window.tab(false);
    window.frame();
    assert_eq!(window.app().focus(), Some(&Id::Body));
    window.app_mut().app.lines = 3;
    window.app_mut().app.list = List::new("body", false);
    window.frame();
    assert!(!window.is_resting(), "it shows by itself what comes of it");
    for _ in 0..2 {
        window.frame();
    }
    assert_eq!(window.app().focus(), Some(&Id::Top));
}

fn each_key_that_scrolls_a_page_scrolls_the_region_around_the_focus<D: Driver<Sheet>>() {
    let shift = Modifiers {
        shift: true,
        ..Modifiers::NONE
    };
    // From its own stop, and from a link's or button's in it, whose Space is its own.
    for (tabs, is_own) in [(1, true), (2, false)] {
        let mut window = open::<D>(30, Some(2));
        for _ in 0..tabs {
            window.tab(false);
            window.frame();
        }
        let on = window.app().focus().copied();
        assert_eq!(on, Some(if is_own { Id::Body } else { Id::Inside }));
        let press = |window: &mut D, key, held| {
            window.press(key, held);
            window.rest();
            window.app().app.offset()
        };
        let none = Modifiers::NONE;
        let end = press(&mut window, Key::End, none);
        let view = window.app().app.view().height();
        assert!((end - f64::from(30.0 * LINE - view)).abs() < 1.0, "{end}");
        assert!(press(&mut window, Key::Home, none).abs() < 0.5);
        let line = press(&mut window, Key::Down, none);
        assert!(line > 0.0 && line < f64::from(view) / 2.0, "{line}");
        assert!(press(&mut window, Key::Up, none).abs() < 0.5);
        let page = press(&mut window, Key::PageDown, none);
        assert!(page > line && page < f64::from(view), "{page}");
        assert!(press(&mut window, Key::PageUp, none).abs() < 0.5);
        let space = press(&mut window, Key::Space, none);
        let expected = if is_own { page } else { 0.0 };
        assert!((space - expected).abs() < 0.5, "{space}");
        assert!(press(&mut window, Key::Space, shift).abs() < 0.5);
        // Held with another key it isn't one of these.
        let control = Modifiers {
            control: true,
            ..none
        };
        assert!(press(&mut window, Key::End, control).abs() < 0.5);
        assert_eq!(window.app().focus().copied(), on);
    }
    // From one of a list's controls in the region too, as from a link in a text.
    let mut window = open::<D>(30, Some(2));
    window.app_mut().app.is_listed = true;
    window.frame();
    for _ in 0..2 {
        window.tab(false);
        window.frame();
    }
    assert_eq!(window.app().focus(), Some(&Id::Listed));
    window.press(Key::PageDown, Modifiers::NONE);
    window.rest();
    assert!(window.app().app.offset() > f64::from(LINE));
    // Outside of the region they are nothing.
    let mut window = open::<D>(30, None);
    window.press(Key::End, Modifiers::NONE);
    window.rest();
    assert!(window.app().app.offset().abs() < 0.5);
}

fn a_region_that_is_a_stop_keeps_the_contract<D: Driver<Sheet>>() {
    keep::<D, _>(|look| Sheet {
        theme: usual(look.dark),
        // More than the contract's window shows.
        ..Sheet::new(60, None)
    });
}

/// The contract says nothing of a scroll bar's strip. A region around the one that scrolls has none, and neither has one
/// that shows all it holds: something that reacts there without saying so is a fault.
fn only_a_scroll_bar_that_is_there_may_react_at_the_edge_of_a_region<D: Driver<Sheet>>() {
    // Its right edge is where the contract points.
    let frame = Rect::new(0.0, 55.0, WIDTH * 0.9 + 6.0, HEIGHT);
    for (lines, hot, is_kept) in [
        (60, None, true),
        (60, Some(Id::Body), true),
        (60, Some(Id::Frame), false),
        (3, Some(Id::Body), false),
    ] {
        let kept = std::panic::catch_unwind(|| {
            keep_page::<D, _>(WIDTH, |look| Sheet {
                theme: usual(look.dark),
                frame: Some(frame),
                hot,
                ..Sheet::new(lines, None)
            })
        });
        let told = kept.err().map(|it| it.downcast_ref::<String>().cloned());
        match told {
            None => assert!(is_kept, "{lines} lines, {hot:?}"),
            Some(told) => {
                let told = told.unwrap_or_default();
                let is_it = told.contains("changes what shows");
                assert!(!is_kept && is_it, "{lines} lines, {hot:?}: {told}");
            }
        }
    }
}
