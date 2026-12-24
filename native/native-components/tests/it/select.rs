//! A select, its list open over a part that scrolls and over a dialog: what the keys, the pointer and a tool do there, and
//! what of it doesn't reach the page beneath.

use crate::reading::usual;
use native_components::{
    Kind as Look, Label, Theme, button, field, field_height, select, select_height,
};
use native_toolkit::contract::{Driver, Mark, Watched};
use native_toolkit::controls::aria::{Action, Role};
use native_toolkit::controls::{Key, Kind, Modifiers, SelectOption, Shortcut};
use native_toolkit::{App, Backend, Control, List, Page, Point, ROOT, Rect, Ui, Wheel, node_id};

on_each_backend!(
    it_opens_whole_from_a_part_that_scrolls_and_keeps_that_still,
    keys_in_one_frame_choose_only_from_a_select_that_shows,
    a_click_on_an_option_chooses_it_and_nothing_under_it,
    a_press_elsewhere_closes_it_and_does_what_it_does,
    a_click_on_the_select_opens_it_and_another_closes_it,
    each_key_does_there_what_it_does_in_a_browser,
    letters_find_an_option_and_are_no_shortcut,
    held_down_a_key_opens_it_once_and_chooses_nothing,
    tab_chooses_and_goes_on,
    escape_closes_it_and_not_the_dialog_around_it,
    it_lies_in_the_window_over_or_under_its_select,
    options_that_change_leave_the_active_one_and_choose_no_other,
    it_closes_where_its_select_goes_or_the_window_does,
    one_that_is_off_says_so_and_stays_closed,
    a_tool_hears_the_select_its_value_and_the_active_option,
    a_tool_opens_it_and_chooses,
    a_long_name_ends_early_and_how_it_stands_shows_whole,
    the_pointer_makes_active_what_it_passes_and_the_wheel_nothing,
);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Id {
    Part,
    Kind,
    /// Buttons under the select, one below the other.
    Under(usize),
    Ground,
    Dialog,
    Within,
    Name,
}

#[derive(Clone, Debug, PartialEq)]
enum Act {
    Choose(String),
    Under(usize),
    Shortcut,
    Close,
    Write(String),
}

/// How high the part is that scrolls, and what is in it.
const PART: f32 = 160.0;
const WHOLE: f32 = 900.0;
/// How many buttons there are.
const UNDER: usize = 12;

struct Shelf {
    theme: Theme,
    options: Vec<SelectOption<()>>,
    chosen: Option<String>,
    refused: Option<String>,
    /// Whether the select is there at all.
    has_select: bool,
    /// Whether there is no place for it where it is.
    is_hidden: bool,
    is_open: bool,
    /// How far down its part, or the dialog, the select stands.
    down: f32,
    part: List<u8, ()>,
    did: Vec<Act>,
}

impl Shelf {
    fn new() -> Self {
        let mut part = List::new("part", false);
        part.replace(0..0, vec![(0, WHOLE, (0.0, 0.0))], 0);
        let names = [
            "Apple",
            "Apricot",
            "Banana",
            "Cherry",
            "Fig",
            "Grape",
            "Lemon",
            "Two words",
        ];
        Self {
            theme: usual(false),
            options: names.map(|name| SelectOption::new(name, ())).to_vec(),
            chosen: Some("Banana".to_owned()),
            refused: None,
            has_select: true,
            is_hidden: false,
            is_open: false,
            down: 60.0,
            part,
            did: Vec::new(),
        }
    }

    fn select(&self) -> Control<Act> {
        let options = self.options.iter().cloned();
        let options = options.map(|it| {
            let sends = Act::Choose(it.name.clone());
            it.map(|()| sends)
        });
        let at = |name: &String| self.options.iter().position(|it| it.name == *name);
        let kind = Kind::Select {
            chosen: self.chosen.as_ref().and_then(at),
            options: options.collect(),
        };
        let mut control = Control::new("Fruit", kind);
        control.refused.clone_from(&self.refused);
        control
    }
}

impl App for Shelf {
    type Id = Id;
    type Command = Act;

    fn page(&self) -> Page<'_, Id, Act> {
        let mut page = Page::default();
        if self.is_open {
            page.cover(Some("A dialog is open".to_owned()));
        }
        let part = Control::inert("Part", Role::Region);
        page.open(Id::Part, part, Vec::new());
        page.scrolls("part");
        if self.has_select {
            page.add(Id::Kind, self.select());
        }
        for at in 0..UNDER {
            let name = format!("Button {at}");
            page.add(Id::Under(at), Control::button(name, Act::Under(at)));
        }
        page.close();
        page.cover(None);
        if self.is_open {
            page.add(Id::Ground, Control::inert("", Role::Generic));
            let leave = vec![(Key::Escape.into(), Act::Close)];
            page.open(Id::Dialog, Control::inert("New", Role::Dialog), leave);
            page.add(Id::Within, self.select());
            let submit = Act::Close;
            page.add(Id::Name, Control::new("Name", Kind::Field { submit }));
            page.close();
            page.layer(Id::Dialog, 0, Some(Id::Within));
        }
        page.shortcuts.push(Shortcut {
            character: 'c',
            command: Act::Shortcut,
        });
        page.write = Some(|_, text| Some(Act::Write(text)));
        page
    }

    fn run(&mut self, act: Act, _backend: &mut dyn Backend) {
        match &act {
            Act::Choose(name) => self.chosen = Some(name.clone()),
            Act::Close => self.is_open = false,
            _ => {}
        }
        self.did.push(act);
    }

    fn show(&mut self, ui: &mut Ui<'_, Id>) {
        let theme = self.theme.clone();
        let window = ui.window();
        ui.backend.fill(window, 0.0, theme.bg.base);
        let view = Rect::new(0.0, 0.0, window.right, PART.min(window.height()));
        ui.place(&Id::Part, view);
        let look = theme.look(view.width());
        let mut lay = |_: &mut dyn Backend, _: &u8, (): &mut ()| WHOLE;
        self.part.settle(ui.budget(), view, &look, &mut lay);
        self.part.scroll(ui, view);
        let high = select_height(ui, &theme, &Id::Kind, (200.0, Label::Above));
        if ui.has_gone() && ui.focus() == Some(&Id::Kind) {
            let part = (self.down, self.down + high);
            self.part.reveal(ui.budget(), 0, &mut lay, |()| Some(part));
        }
        self.part.settle(ui.budget(), view, &look, &mut lay);
        let top = self.part.top(0);
        let own = Rect::sized(Point::new(20.0, top + self.down), 200.0, high);
        ui.within(view, |ui| {
            for at in 0..UNDER {
                let below = own.bottom + 6.0 + 34.0 * at as f32;
                button(ui, &theme, Look::Plain, &Id::Under(at), |_, _| {
                    Point::new(24.0, below)
                });
            }
            if !self.is_hidden {
                select(ui, &theme, &Id::Kind, (own, Label::Above, "Nothing"));
            }
        });
        if self.is_open {
            ui.place(&Id::Ground, window);
            ui.backend.fill(window, 0.0, theme.bg.scrim);
            let panel = Rect::new(10.0, 10.0, window.right - 10.0, 200.0);
            ui.place(&Id::Dialog, panel);
            ui.backend.fill(panel, 0.0, theme.bg.base);
            let own = Rect::sized(Point::new(20.0, 20.0), 200.0, high);
            select(ui, &theme, &Id::Within, (own, Label::Above, "Nothing"));
            let high = field_height(&theme, 1, true);
            let name = Rect::sized(Point::new(20.0, own.bottom + 8.0), 200.0, high);
            field(ui, &theme, &Id::Name, name, ("", None));
        }
    }
}

/// The window's size, and one that is as wide and low.
const SIZE: (f32, f32) = (400.0, 480.0);

fn open_with<D: Driver<Shelf>>(change: impl FnOnce(&mut Shelf)) -> D {
    let mut shelf = Shelf::new();
    change(&mut shelf);
    let mut window = D::open(SIZE, Watched::new(shelf));
    window.frame();
    window.rest();
    window
}

fn open<D: Driver<Shelf>>() -> D {
    open_with(|_| {})
}

/// The places of a select: itself, then its list, then each option that shows, in order.
fn places<D: Driver<Shelf>>(window: &D, id: Id) -> Vec<Rect> {
    let places = window.app().places();
    places
        .filter(|(own, ..)| **own == id)
        .map(|it| it.1)
        .collect()
}

fn is_open<D: Driver<Shelf>>(window: &D, id: Id) -> bool {
    places(window, id).len() > 1
}

fn press<D: Driver<Shelf>>(window: &mut D, key: Key) {
    window.press(key, Modifiers::NONE);
    window.rest();
}

fn click<D: Driver<Shelf>>(window: &mut D, at: Point) {
    window.click(at);
    window.rest();
}

fn did<D: Driver<Shelf>>(window: &mut D) -> Vec<Act> {
    std::mem::take(&mut window.app_mut().app.did)
}

fn choose(name: &str) -> Act {
    Act::Choose(name.to_owned())
}

/// The name of what a tool is told has the focus.
fn heard<D: Driver<Shelf>>(window: &D) -> String {
    let focused = window.told(|heard| {
        let node = heard.focus.and_then(|focus| heard.nodes.get(&focus));
        node.and_then(|node| node.label.clone())
    });
    focused.unwrap_or_default()
}

/// How far the part is scrolled.
fn scrolled<D: Driver<Shelf>>(window: &D) -> f32 {
    window.app().app.part.top(0)
}

fn it_opens_whole_from_a_part_that_scrolls_and_keeps_that_still<D: Driver<Shelf>>() {
    let mut window = open::<D>();
    press(&mut window, Key::Enter);
    let shown = places(&window, Id::Kind);
    assert_eq!(shown.len(), 2 + 8, "each option shows");
    let (field, list) = (shown[0], shown[1]);
    assert!(list.top >= field.bottom && list.bottom > PART, "{list:?}");
    assert!(list.bottom <= SIZE.1 && list.right <= SIZE.0, "{list:?}");
    for wheel in [(-3.0, 0.0), (0.0, -50.0)] {
        for at in [list.center(), field.center(), Point::new(300.0, 30.0)] {
            window.point(at);
            window.frame();
            window.wheel(Wheel {
                lines: wheel.0,
                points: wheel.1,
            });
            window.frame();
            window.rest();
            assert_eq!(scrolled(&window), 0.0, "{wheel:?} at {at:?}");
        }
    }
    assert!(is_open(&window, Id::Kind), "the wheel closes nothing");
    assert_eq!(did(&mut window), []);
    press(&mut window, Key::Escape);
    window.wheel(Wheel {
        lines: 0.0,
        points: -50.0,
    });
    window.frame();
    window.rest();
    assert_eq!(scrolled(&window), -50.0, "closed, the part scrolls again");
}

/// A slow frame may bring several presses. On a select in view they do what they do one by one; on one that is scrolled
/// away the first brings it back, and none chooses what nobody saw.
fn keys_in_one_frame_choose_only_from_a_select_that_shows<D: Driver<Shelf>>() {
    for is_away in [false, true] {
        let mut window = open::<D>();
        if is_away {
            window.point(places(&window, Id::Kind)[0].center());
            window.frame();
            window.wheel(Wheel {
                lines: 0.0,
                points: -400.0,
            });
            window.frame();
            window.rest();
            let shown = window.app().extent(&Id::Kind);
            assert!(window.app().whole(&Id::Kind).is_none(), "{shown:?}");
        }
        for key in [Key::Enter, Key::Down, Key::Enter] {
            window.press(key, Modifiers::NONE);
        }
        window.frame();
        window.rest();
        let due = if is_away {
            Vec::new()
        } else {
            vec![choose("Cherry")]
        };
        assert_eq!(did(&mut window), due, "away: {is_away}");
        assert!(!is_open(&window, Id::Kind), "away: {is_away}");
        assert!(
            window.app().whole(&Id::Kind).is_some(),
            "it is back in view"
        );
        press(&mut window, Key::Enter);
        assert!(is_open(&window, Id::Kind), "the next press opens it");
    }
}

fn a_click_on_an_option_chooses_it_and_nothing_under_it<D: Driver<Shelf>>() {
    for is_finger in [false, true] {
        for at in 0..8 {
            let mut window = open::<D>();
            press(&mut window, Key::Enter);
            let option = places(&window, Id::Kind)[2 + at];
            if is_finger {
                window.finger(option.center(), true);
                window.frame();
                window.finger(option.center(), false);
                window.frame();
                window.rest();
            } else {
                click(&mut window, option.center());
            }
            let name = window.app().app.options[at].name.clone();
            let due = if name == "Banana" {
                Vec::new()
            } else {
                vec![choose(&name)]
            };
            assert_eq!(did(&mut window), due, "finger: {is_finger}");
            assert!(!is_open(&window, Id::Kind));
            assert_eq!(window.app().focus(), Some(&Id::Kind));
        }
    }
    // Between its edge and the first option is the list's own, and a press there does nothing at all.
    let mut window = open::<D>();
    press(&mut window, Key::Enter);
    let list = places(&window, Id::Kind)[1];
    click(&mut window, Point::new(list.center().x, list.top + 0.4));
    assert!(is_open(&window, Id::Kind));
    // One that began on another option chooses none.
    let options = places(&window, Id::Kind);
    window.point(options[2].center());
    window.button(options[2].center(), false, true);
    window.frame();
    window.button(options[5].center(), false, false);
    window.frame();
    assert_eq!(did(&mut window), []);
}

fn a_press_elsewhere_closes_it_and_does_what_it_does<D: Driver<Shelf>>() {
    let mut window = open_with::<D>(|shelf| shelf.is_open = true);
    press(&mut window, Key::Enter);
    let list = places(&window, Id::Within)[1];
    let name = places(&window, Id::Name)[0];
    // Beside the list, which is as wide as the select, there is nothing but the dialog's ground.
    click(&mut window, Point::new(list.right + 40.0, 100.0));
    assert!(!is_open(&window, Id::Within));
    assert_eq!(did(&mut window), []);
    assert_eq!(window.app().focus(), Some(&Id::Within));
    click(&mut window, name.center());
    assert_eq!(window.app().focus(), Some(&Id::Name));

    // The buttons begin under the list's end where that lies over the select.
    let mut window = open_with::<D>(|shelf| {
        shelf.options.truncate(1);
        shelf.down = 10.0;
    });
    press(&mut window, Key::Enter);
    let third = places(&window, Id::Under(1))[0];
    let list = places(&window, Id::Kind)[1];
    assert!(third.center().y > list.bottom, "{third:?} {list:?}");
    click(&mut window, third.center());
    assert!(!is_open(&window, Id::Kind));
    assert_eq!(did(&mut window), [Act::Under(1)], "in the same press");
}

fn a_click_on_the_select_opens_it_and_another_closes_it<D: Driver<Shelf>>() {
    let mut window = open::<D>();
    let at = places(&window, Id::Kind)[0].center();
    for is_open_now in [true, false, true, false] {
        click(&mut window, at);
        assert_eq!(is_open(&window, Id::Kind), is_open_now);
        assert_eq!(window.app().focus(), Some(&Id::Kind));
    }
    assert_eq!(did(&mut window), []);
}

fn each_key_does_there_what_it_does_in_a_browser<D: Driver<Shelf>>() {
    let alt = Modifiers {
        alt: true,
        ..Modifiers::NONE
    };
    for (key, modifiers) in [
        (Key::Enter, Modifiers::NONE),
        (Key::Space, Modifiers::NONE),
        (Key::Up, Modifiers::NONE),
        (Key::Down, Modifiers::NONE),
        (Key::Up, alt),
        (Key::Down, alt),
    ] {
        let mut window = open::<D>();
        window.press(key, modifiers);
        window.rest();
        assert!(is_open(&window, Id::Kind), "{key:?}, {modifiers:?}");
        assert_eq!(heard(&window), "Banana", "what is chosen is active");
        assert_eq!(did(&mut window), []);
    }
    for key in [Key::Left, Key::Right, Key::Home, Key::End, Key::Escape] {
        let mut window = open::<D>();
        press(&mut window, key);
        assert!(!is_open(&window, Id::Kind), "{key:?}");
        assert_eq!(did(&mut window), [], "{key:?}");
    }
    let mut window = open::<D>();
    press(&mut window, Key::Enter);
    for (key, name) in [
        (Key::Down, "Cherry"),
        (Key::Up, "Banana"),
        (Key::Home, "Apple"),
        (Key::Up, "Apple"),
        (Key::End, "Two words"),
        (Key::Down, "Two words"),
        (Key::PageUp, "Apple"),
        (Key::PageDown, "Two words"),
        (Key::Left, "Two words"),
        (Key::Right, "Two words"),
    ] {
        press(&mut window, key);
        assert_eq!(heard(&window), name, "{key:?}");
        assert_eq!(did(&mut window), [], "{key:?} chooses nothing");
    }
    for (key, modifiers) in [
        (Key::Enter, Modifiers::NONE),
        (Key::Space, Modifiers::NONE),
        (Key::Up, alt),
    ] {
        let mut window = open::<D>();
        press(&mut window, Key::Enter);
        press(&mut window, Key::Down);
        window.press(key, modifiers);
        window.rest();
        assert_eq!(did(&mut window), [choose("Cherry")], "{key:?}");
        assert!(!is_open(&window, Id::Kind));
    }
}

fn letters_find_an_option_and_are_no_shortcut<D: Driver<Shelf>>() {
    let mut window = open::<D>();
    window.press(Key::Char('c'), Modifiers::NONE);
    window.rest();
    assert!(is_open(&window, Id::Kind));
    assert_eq!(heard(&window), "Cherry");
    let mut window = open::<D>();
    press(&mut window, Key::Enter);
    for name in ["Apple", "Apricot", "Apple"] {
        window.press(Key::Char('a'), Modifiers::NONE);
        assert_eq!(heard(&window), name, "the same letter goes on");
    }
    let mut window = open::<D>();
    press(&mut window, Key::Enter);
    for letter in ['t', 'w', 'o'] {
        window.press(Key::Char(letter), Modifiers::NONE);
    }
    window.press(Key::Space, Modifiers::NONE);
    window.press(Key::Char('W'), Modifiers::NONE);
    assert_eq!(
        heard(&window),
        "Two words",
        "a space in a name chooses nothing"
    );
    assert!(is_open(&window, Id::Kind));
    window.press(Key::Char('q'), Modifiers::NONE);
    assert_eq!(heard(&window), "Two words", "nothing begins so");
    assert_eq!(did(&mut window), []);
}

fn held_down_a_key_opens_it_once_and_chooses_nothing<D: Driver<Shelf>>() {
    for key in [Key::Enter, Key::Space] {
        let mut window = open::<D>();
        for _ in 0..4 {
            window.key(key, Modifiers::NONE, true);
            window.frame();
        }
        assert!(is_open(&window, Id::Kind), "{key:?}");
        window.key(key, Modifiers::NONE, false);
        press(&mut window, Key::Down);
        for _ in 0..4 {
            window.key(key, Modifiers::NONE, true);
            window.frame();
        }
        window.key(key, Modifiers::NONE, false);
        window.rest();
        assert!(!is_open(&window, Id::Kind), "held on, it opens nothing");
        assert_eq!(did(&mut window), [choose("Cherry")]);
    }
}

fn tab_chooses_and_goes_on<D: Driver<Shelf>>() {
    let mut window = open::<D>();
    press(&mut window, Key::Enter);
    press(&mut window, Key::Down);
    window.tab(false);
    window.frame();
    window.rest();
    assert_eq!(did(&mut window), [choose("Cherry")]);
    assert_eq!(window.app().focus(), Some(&Id::Under(0)));
    assert!(!is_open(&window, Id::Kind));
}

fn escape_closes_it_and_not_the_dialog_around_it<D: Driver<Shelf>>() {
    let mut window = open_with::<D>(|shelf| shelf.is_open = true);
    press(&mut window, Key::Enter);
    let shown = places(&window, Id::Within);
    assert!(shown[1].bottom > 200.0, "it lies over the dialog's end");
    press(&mut window, Key::Down);
    press(&mut window, Key::Escape);
    assert!(!is_open(&window, Id::Within));
    assert!(window.app().app.is_open, "the dialog stays");
    assert_eq!(did(&mut window), []);
    assert_eq!(window.app().focus(), Some(&Id::Within));
    press(&mut window, Key::Escape);
    assert_eq!(did(&mut window), [Act::Close], "the next is the dialog's");
}

fn it_lies_in_the_window_over_or_under_its_select<D: Driver<Shelf>>() {
    let long =
        "A name that is much longer than any window that a phone has is wide, again and again";
    for (width, height) in [
        (1280.0, 720.0),
        (390.0, 500.0),
        (320.0, 240.0),
        (390.0, 160.0),
    ] {
        for down in [0.0, 60.0, 110.0] {
            for chosen in [0, 39] {
                let mut window = open_with::<D>(|shelf| {
                    let names = (0..40).map(|at| match at % 7 {
                        3 => format!("{at} {long}"),
                        _ => format!("{at}"),
                    });
                    shelf.options = names.map(|name| SelectOption::new(name, ())).collect();
                    shelf.chosen = Some(shelf.options[chosen].name.clone());
                    shelf.down = down;
                });
                window.resize((width, height));
                window.frame();
                window.rest();
                press(&mut window, Key::Enter);
                let shown = places(&window, Id::Kind);
                let what = format!("{width} by {height}, {down} down, {chosen}: {shown:?}");
                let (field, list) = (shown[0], shown[1]);
                assert!(list.left >= 0.0 && list.right <= width, "{what}");
                assert!(list.top >= 0.0 && list.bottom <= height, "{what}");
                let over = list.cut(&field);
                assert!(over.height() <= 0.5, "it covers its select: {what}");
                let index = window.told(|heard| {
                    let node = heard.focus.and_then(|focus| heard.nodes.get(&focus));
                    node.and_then(|node| Some((node.position?, node.bounds?)))
                });
                let (position, place) =
                    index.unwrap_or_else(|| panic!("the active option isn't told: {what}"));
                assert_eq!(position, chosen + 1, "{what}");
                let (top, bottom) = (place.top as f32, place.bottom as f32);
                assert!(top >= list.top && bottom <= list.bottom, "{what}");
            }
        }
    }
}

fn options_that_change_leave_the_active_one_and_choose_no_other<D: Driver<Shelf>>() {
    let mut window = open::<D>();
    press(&mut window, Key::Enter);
    press(&mut window, Key::Down);
    let shelf = &mut window.app_mut().app;
    shelf.options.insert(0, SelectOption::new("Acorn", ()));
    shelf.options[4].state = Some("ripe".to_owned());
    window.frame();
    window.rest();
    assert_eq!(heard(&window), "Cherry \u{b7} ripe");
    press(&mut window, Key::Enter);
    assert_eq!(did(&mut window), [choose("Cherry")]);
    // One that comes between a press and its release, in which case another stands under the pointer.
    press(&mut window, Key::Enter);
    let at = places(&window, Id::Kind)[2 + 5].center();
    window.point(at);
    window.button(at, false, true);
    window.frame();
    let shelf = &mut window.app_mut().app;
    shelf.options.insert(0, SelectOption::new("Abacus", ()));
    window.frame();
    window.button(at, false, false);
    window.frame();
    assert_eq!(did(&mut window), []);
    // The active one goes, and then all of them.
    press(&mut window, Key::End);
    window.app_mut().app.options.pop();
    window.frame();
    window.rest();
    assert_eq!(heard(&window), "Lemon", "the last that is there");
    window.app_mut().app.options.clear();
    window.frame();
    window.rest();
    assert!(!is_open(&window, Id::Kind));
    press(&mut window, Key::Enter);
    assert!(
        !is_open(&window, Id::Kind),
        "with no options there is no list"
    );
}

fn it_closes_where_its_select_goes_or_the_window_does<D: Driver<Shelf>>() {
    type Change = fn(&mut Shelf);
    let changes: [(&str, Change); 4] = [
        ("not shown", |shelf| shelf.is_hidden = true),
        ("gone", |shelf| shelf.has_select = false),
        ("off", |shelf| shelf.refused = Some("Not now".to_owned())),
        ("covered", |shelf| shelf.is_open = true),
    ];
    for (what, change) in changes {
        let mut window = open::<D>();
        press(&mut window, Key::Enter);
        change(&mut window.app_mut().app);
        window.frame();
        window.rest();
        assert!(!is_open(&window, Id::Kind), "{what}");
        let shelf = &mut window.app_mut().app;
        (shelf.has_select, shelf.is_hidden) = (true, false);
        (shelf.refused, shelf.is_open) = (None, false);
        window.frame();
        window.rest();
        assert!(
            !is_open(&window, Id::Kind),
            "back from {what}, it is closed"
        );
    }
    let mut window = open::<D>();
    press(&mut window, Key::Enter);
    window.lose();
    window.frame();
    window.rest();
    assert!(!is_open(&window, Id::Kind), "the window lost the keyboard");
    assert_eq!(did(&mut window), []);
}

fn one_that_is_off_says_so_and_stays_closed<D: Driver<Shelf>>() {
    let why = "Not now";
    let mut window = open_with::<D>(|shelf| shelf.refused = Some(why.to_owned()));
    let at = places(&window, Id::Kind)[0].center();
    for key in [Key::Enter, Key::Space, Key::Down, Key::Char('c')] {
        press(&mut window, key);
        assert!(!is_open(&window, Id::Kind), "{key:?}");
    }
    click(&mut window, at);
    window.ask(Action::Click, node_id(&Id::Kind));
    window.ask(Action::Expand, node_id(&Id::Kind));
    window.frame();
    window.rest();
    assert!(!is_open(&window, Id::Kind));
    assert_eq!(did(&mut window), []);
    window.told(|heard| {
        let node = &heard.nodes[&node_id(&Id::Kind)];
        assert!(node.disabled);
        assert_eq!(node.description.as_deref(), Some(why));
        assert_eq!(node.value.as_deref(), Some("Banana"));
    });
}

/// Of each option that a tool is told: its name, its position, and whether it is chosen.
fn options<D: Driver<Shelf>>(window: &D) -> Vec<(String, Option<usize>, Option<bool>)> {
    window.told(|heard| {
        let select = &heard.nodes[&node_id(&Id::Kind)];
        let list = &heard.nodes[&select.children[0]];
        assert_eq!(list.role, Role::Listbox);
        assert_eq!(list.size, Some(8));
        let options = list.children.iter().map(|id| &heard.nodes[id]);
        let options = options.map(|it| {
            assert_eq!(it.role, Role::Option);
            (
                it.label.clone().unwrap_or_default(),
                it.position,
                it.selected,
            )
        });
        options.collect()
    })
}

fn a_tool_hears_the_select_its_value_and_the_active_option<D: Driver<Shelf>>() {
    let mut window = open_with::<D>(|shelf| shelf.options[0].state = Some("raw".to_owned()));
    let node = |window: &D| window.told(|heard| heard.nodes[&node_id(&Id::Kind)].clone());
    let own = node(&window);
    assert_eq!(own.role, Role::Combobox);
    assert_eq!(own.label.as_deref(), Some("Fruit"));
    assert_eq!(own.value.as_deref(), Some("Banana"));
    assert_eq!(own.expanded, Some(false));
    assert_eq!(heard(&window), "Fruit", "the select has the focus");
    let banana = ("Banana".to_owned(), Some(3), Some(true));
    assert_eq!(options(&window), std::slice::from_ref(&banana));
    press(&mut window, Key::Enter);
    assert_eq!(node(&window).expanded, Some(true));
    assert_eq!(heard(&window), "Banana");
    let all = options(&window);
    assert_eq!(all.len(), 8);
    assert_eq!(all[2], banana);
    assert_eq!(all[3], ("Cherry".to_owned(), Some(4), Some(false)));
    press(&mut window, Key::Down);
    assert_eq!(heard(&window), "Cherry");
    // One that changes how it stands says so alone, once, and nothing is announced.
    let before = window.told(|heard| (heard.sent, heard.announced().len()));
    window.app_mut().app.options[0].state = Some("ripe".to_owned());
    window.frame();
    window.rest();
    let after = window.told(|heard| (heard.sent, heard.announced().len()));
    assert_eq!(after.1, before.1);
    let told = after.0 - before.0;
    assert_eq!(told, 1, "nodes that were told anew");
    press(&mut window, Key::Escape);
    assert_eq!(heard(&window), "Fruit");
    assert_eq!(options(&window), [banana]);
    window.told(|heard| assert!(heard.nodes.contains_key(&ROOT)));
}

fn a_tool_opens_it_and_chooses<D: Driver<Shelf>>() {
    let mut window = open::<D>();
    let own = node_id(&Id::Kind);
    let ask = |window: &mut D, action, node| {
        window.ask(action, node);
        window.frame();
        window.rest();
    };
    window.tab(false);
    window.frame();
    for (open, close) in [
        (Action::Expand, Action::Collapse),
        (Action::Click, Action::Click),
    ] {
        ask(&mut window, open, own);
        assert!(is_open(&window, Id::Kind), "{open:?}");
        assert_eq!(window.app().focus(), Some(&Id::Kind));
        ask(&mut window, close, own);
        assert!(!is_open(&window, Id::Kind), "{close:?}");
    }
    ask(&mut window, Action::Expand, own);
    let cherry = window.told(|heard| {
        let list = &heard.nodes[&heard.nodes[&own].children[0]];
        list.children[3]
    });
    ask(&mut window, Action::Focus, cherry);
    assert_eq!(heard(&window), "Cherry");
    assert_eq!(did(&mut window), []);
    ask(&mut window, Action::Click, cherry);
    assert_eq!(did(&mut window), [choose("Cherry")]);
    assert!(!is_open(&window, Id::Kind));
}

/// The texts that are painted, in order.
fn texts<D: Driver<Shelf>>(window: &D) -> Vec<String> {
    let marks = window.app().marks().iter();
    let texts = marks.filter_map(|mark| match mark {
        Mark::Text(text) => Some(text.text.clone()),
        _ => None,
    });
    texts.collect()
}

fn a_long_name_ends_early_and_how_it_stands_shows_whole<D: Driver<Shelf>>() {
    let long = "Banana, of the kind that is yellow and has a name with no end to it";
    let mut window = open_with::<D>(|shelf| {
        shelf.options[2] = SelectOption {
            state: Some("not ripe".to_owned()),
            about: Some("in the kitchen".to_owned()),
            ..SelectOption::new(long, ())
        };
        shelf.chosen = Some(long.to_owned());
    });
    let shown = texts(&window);
    let closed = shown.iter().find(|it| it.starts_with("Bana"));
    let closed = closed.unwrap_or_else(|| panic!("what is chosen isn't in {shown:?}"));
    assert!(closed.ends_with("\u{2026} \u{b7} not ripe"), "{closed}");
    press(&mut window, Key::Enter);
    let all = format!("{long}\nnot ripe \u{b7} in the kitchen");
    assert!(texts(&window).contains(&all), "{:?}", texts(&window));
}

fn the_pointer_makes_active_what_it_passes_and_the_wheel_nothing<D: Driver<Shelf>>() {
    let mut window = open_with::<D>(|shelf| {
        shelf.options = (0..60)
            .map(|at| SelectOption::new(format!("{at}"), ()))
            .collect();
        shelf.chosen = Some("0".to_owned());
    });
    press(&mut window, Key::Enter);
    let options = places(&window, Id::Kind);
    window.point(options[4].center());
    window.frame();
    window.rest();
    assert_eq!(heard(&window), "2");
    window.wheel(Wheel {
        lines: 0.0,
        points: -200.0,
    });
    window.frame();
    window.rest();
    assert_eq!(heard(&window), "2", "it is scrolled away, and stays active");
    window.press(Key::Down, Modifiers::NONE);
    window.rest();
    assert_eq!(heard(&window), "3", "the next key goes on from it");
    assert_eq!(did(&mut window), []);
}
