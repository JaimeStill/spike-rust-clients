//! A select, its list open over a part that scrolls and over a dialog: what the keys, the pointer and a tool do there, and
//! what of it doesn't reach the page beneath.

#![allow(clippy::unwrap_used, reason = "a test fails where one does")]

use crate::reading::{arrive, usual};
use native_components::{
    Kind as Look, Label, Theme, button, field, field_height, select, select_height,
};
use native_contract::{Driver, Mark, PAST, Watched};
use native_frame::{App, Effect};
use native_interface::aria::{Action, NodeId, ROOT, Role};
use native_interface::{Control, Key, Kind, Modifiers, SelectOption, Short, Shortcut, node_id};
use native_surface::{Backend, Point, Rect, Wheel};
use native_view::{List, Page, Ui};

on_each_backend!(
    it_opens_whole_from_a_part_that_scrolls_and_keeps_that_still,
    one_that_an_edge_cuts_comes_into_view_as_it_opens,
    keys_in_one_frame_choose_only_from_a_select_that_shows,
    a_list_is_open_only_on_the_select_that_has_the_focus,
    a_finger_scrolls_a_long_list_and_chooses_nothing,
    the_active_option_fills_its_row_up_to_the_bar_where_there_is_one,
    a_click_on_an_option_chooses_it_and_nothing_under_it,
    the_second_press_of_a_double_click_on_an_option_does_nothing,
    a_click_after_a_choice_acts_unless_it_is_the_second_of_a_double_click,
    a_double_click_on_an_option_over_a_field_leaves_that_alone,
    a_finger_that_goes_on_after_a_choice_scrolls_what_is_beneath,
    a_press_elsewhere_closes_it_and_does_what_it_does,
    a_click_on_the_select_opens_it_and_another_closes_it,
    each_key_does_there_what_it_does_in_a_browser,
    letters_find_an_option_and_are_no_shortcut,
    held_down_a_key_opens_it_once_and_chooses_nothing,
    tab_chooses_and_goes_on,
    escape_closes_it_and_not_the_dialog_around_it,
    a_select_of_the_same_name_in_a_new_generation_is_closed,
    it_lies_in_the_window_over_or_under_its_select,
    a_list_stands_as_it_was_when_it_opened,
    an_option_that_is_gone_says_so_and_can_t_be_chosen,
    the_word_that_one_is_gone_covers_no_part_of_a_letter,
    one_that_is_called_otherwise_meanwhile_is_no_other,
    what_is_cut_of_a_closed_select_is_its_hint,
    what_yields_goes_before_too_little_of_the_name_is_left,
    a_press_means_the_option_that_was_shown,
    it_closes_where_its_select_goes_or_the_window_does,
    one_that_is_off_says_so_and_stays_closed,
    a_tool_hears_the_select_its_value_and_the_active_option,
    a_tool_opens_it_and_chooses,
    a_long_name_gives_up_its_middle_and_how_it_stands_none_of_it,
    the_pointer_makes_active_what_it_passes_and_the_wheel_nothing,
    a_key_shows_the_option_it_comes_to_though_the_wheel_turns_in_that_frame,
);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Id {
    Part,
    Kind,
    /// Another select beside it, after it by Tab, where there is one.
    Next,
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
/// The options of the other select.
const NEXT: [&str; 4] = ["Red", "Green", "Blue", "White"];
/// How many buttons there are.
const UNDER: usize = 12;

struct Shelf {
    theme: Theme,
    options: Vec<SelectOption<()>>,
    chosen: Option<String>,
    refused: Option<String>,
    /// Whether another select is there too.
    has_next: bool,
    /// Whether the select is there at all.
    has_select: bool,
    /// Whether there is no place for it where it is.
    is_hidden: bool,
    is_open: bool,
    /// Which dialog it is, and which generation the part is of.
    dialog: u64,
    generation: u64,
    /// How far down its part, or the dialog, the select stands.
    down: f32,
    part: List<(), ()>,
    did: Vec<Act>,
    /// What it asks for at the next chance.
    asks: Vec<Effect<Id>>,
}

impl Shelf {
    fn new() -> Self {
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
            has_next: false,
            has_select: true,
            is_hidden: false,
            is_open: false,
            dialog: 0,
            generation: 0,
            down: 60.0,
            part: List::new("part", false),
            did: Vec::new(),
            asks: Vec::new(),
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
        page.generation(Id::Part, self.generation);
        if self.has_select {
            page.add(Id::Kind, self.select());
        }
        if self.has_next {
            let options = NEXT.map(|name| SelectOption::new(name, choose(name)));
            let kind = Kind::Select {
                chosen: Some(0),
                options: options.to_vec(),
            };
            page.add(Id::Next, Control::new("Color", kind));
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
            page.layer(Id::Dialog, self.dialog, Some(Id::Within));
        }
        page.shortcuts.push(Shortcut {
            character: 'c',
            command: Act::Shortcut,
        });
        page.write = Some(|_, text| Some(Act::Write(text)));
        page
    }

    fn events(&mut self) -> Vec<Effect<Id>> {
        std::mem::take(&mut self.asks)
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
        let look = native_components::look(&theme, view.width());
        let high = select_height(ui, &theme, &Id::Kind, (200.0, Label::Above));
        let is_there = ui.focus() == Some(&Id::Kind);
        let focus = is_there.then_some((self.down, self.down + high));
        self.part.show_one(
            ui,
            view,
            &look,
            (WHOLE, focus),
            (None, |_, _| None),
            |ui, top| {
                let own = Rect::sized(Point::new(20.0, top + self.down), 200.0, high);
                for at in 0..UNDER {
                    let below = own.bottom + 6.0 + 34.0 * at as f32;
                    button(ui, &theme, Look::Plain, &Id::Under(at), |_, _| {
                        Point::new(24.0, below)
                    });
                }
                if !self.is_hidden {
                    select(ui, &theme, &Id::Kind, (own, Label::Above, "Nothing"));
                }
                let beside = Rect::sized(Point::new(240.0, own.top), 140.0, high);
                select(ui, &theme, &Id::Next, (beside, Label::Above, "Nothing"));
            },
        );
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

const ALT: Modifiers = Modifiers {
    alt: true,
    ..Modifiers::NONE
};

/// The window's size, and one that is as wide and low.
const SIZE: (f32, f32) = (400.0, 480.0);

fn open_with<D: Driver<Shelf>>(change: impl FnOnce(&mut Shelf)) -> D {
    let mut shelf = Shelf::new();
    change(&mut shelf);
    let mut window = D::open(SIZE, Watched::new(shelf));
    window.frame();
    window.rest();
    // A dialog that is open has it already.
    if !window.app().app.is_open {
        arrive(&mut window);
    }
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

/// Presses a key and lets go of it, both in the frame that comes next, with what else happens before that.
fn tap<D: Driver<Shelf>>(window: &mut D, key: Key) {
    window.key(key, Modifiers::NONE, true);
    window.key(key, Modifiers::NONE, false);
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
    focused.unwrap_or_default().into()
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

fn one_that_an_edge_cuts_comes_into_view_as_it_opens<D: Driver<Shelf>>() {
    let mut window = open::<D>();
    window.point(places(&window, Id::Kind)[0].center());
    window.frame();
    let lines = 0.0;
    let points = -95.0;
    window.wheel(Wheel { lines, points });
    window.frame();
    window.rest();
    let shown = places(&window, Id::Kind);
    assert!(window.app().whole(&Id::Kind).is_none(), "{shown:?}");
    assert!(shown[0].height() >= 1.0, "part of it shows: {shown:?}");
    press(&mut window, Key::Enter);
    assert!(is_open(&window, Id::Kind));
    assert!(window.app().whole(&Id::Kind).is_some(), "all of it shows");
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
        for key in [Key::Enter, Key::Down, Key::Down, Key::Enter] {
            tap(&mut window, key);
        }
        window.frame();
        window.rest();
        let due = if is_away {
            Vec::new()
        } else {
            vec![choose("Fig")]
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

/// Whatever moves the focus meanwhile, in whatever order that and a press come in a frame, no key chooses in one select by
/// the active option of another.
fn a_list_is_open_only_on_the_select_that_has_the_focus<D: Driver<Shelf>>() {
    let two = || open_with::<D>(|shelf| shelf.has_next = true);
    // The button goes down on the first, Tab goes on to the other, and the button goes up over the first.
    let mut window = two();
    let first = places(&window, Id::Kind)[0].center();
    window.point(first);
    window.button(first, false, true);
    window.tab(false);
    window.button(first, false, false);
    window.frame();
    window.rest();
    assert_eq!(window.app().focus(), Some(&Id::Next));
    assert!(!is_open(&window, Id::Kind), "it opened without the focus");
    let mut window = two();
    window.point(first);
    window.button(first, false, true);
    window.tab(false);
    window.button(first, false, false);
    tap(&mut window, Key::Enter);
    window.frame();
    window.rest();
    assert_eq!(did(&mut window), [], "Banana's place chose in the other");
    assert_eq!(window.app().focus(), Some(&Id::Next));
    assert!(!is_open(&window, Id::Kind));
    assert!(is_open(&window, Id::Next), "Enter opened its own");
    // A tool opens one while the other's is open, and a key comes at once.
    let mut window = two();
    press(&mut window, Key::Enter);
    window.ask(Action::Expand, node_id(&Id::Next));
    tap(&mut window, Key::Down);
    tap(&mut window, Key::Enter);
    window.frame();
    window.rest();
    assert_eq!(did(&mut window), [choose("Green")]);
    assert!(!is_open(&window, Id::Kind) && !is_open(&window, Id::Next));
    // The program sends the focus on, and the list goes with it. The first Enter was for that.
    let mut window = two();
    press(&mut window, Key::Enter);
    window.app_mut().app.asks = vec![Effect::Focus(Id::Next)];
    press(&mut window, Key::Enter);
    assert_eq!(did(&mut window), []);
    assert!(!is_open(&window, Id::Kind) && !is_open(&window, Id::Next));
    press(&mut window, Key::Enter);
    assert_eq!(did(&mut window), []);
    assert!(!is_open(&window, Id::Kind) && is_open(&window, Id::Next));
    assert_eq!(heard(&window), "Red", "it opened anew, at what is chosen");
}

/// Sixty options, of which the first is chosen.
fn open_long<D: Driver<Shelf>>() -> D {
    let mut window = open_with::<D>(|shelf| {
        let names = (0..60).map(|at| format!("{at}"));
        shelf.options = names.map(|name| SelectOption::new(name, ())).collect();
        shelf.chosen = Some("0".to_owned());
    });
    press(&mut window, Key::Enter);
    window
}

fn a_finger_scrolls_a_long_list_and_chooses_nothing<D: Driver<Shelf>>() {
    let mut window = open_long::<D>();
    let options = places(&window, Id::Kind);
    let (from, list) = (options[2 + 5].center(), options[1]);
    let before = place_of(&window, "10").top;
    window.finger(from, true);
    window.frame();
    for step in 1..=10 {
        window.point(Point::new(from.x, from.y - 10.0 * step as f32));
        window.frame();
    }
    let to = Point::new(from.x, from.y - 100.0);
    window.finger(to, false);
    window.frame();
    window.rest();
    let after = places(&window, Id::Kind);
    assert_eq!(after[1], list, "the list stays where it is");
    assert!(is_open(&window, Id::Kind));
    assert_eq!(did(&mut window), []);
    assert_eq!(scrolled(&window), 0.0, "the part beneath stays");
    let moved = place_of(&window, "10").top - before;
    assert!((-100.0..=-80.0).contains(&moved), "it scrolled by {moved}");
}

fn the_active_option_fills_its_row_up_to_the_bar_where_there_is_one<D: Driver<Shelf>>() {
    let mut window = open::<D>();
    press(&mut window, Key::Enter);
    let short = places(&window, Id::Kind);
    let long = places(&open_long::<D>(), Id::Kind);
    let thin = usual(false).width.thin;
    for (options, bar) in [(short, 0.0), (long, 12.0)] {
        let (list, option) = (options[1], options[2]);
        assert_eq!(option.left, list.left + thin);
        assert_eq!(option.right, list.right - thin - bar);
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

/// Opens the list, and finds an option that wasn't chosen and lies over a button: its place among them, the button's, and a
/// point on both.
fn over_a_button<D: Driver<Shelf>>(window: &mut D) -> (usize, usize, Point) {
    press(window, Key::Enter);
    let options = places(window, Id::Kind);
    let shown = window.app().app.chosen.clone();
    let names = &window.app().app.options;
    let mut found = None;
    for (at, option) in options[2..].iter().enumerate() {
        for under in 0..UNDER {
            let both = places(window, Id::Under(under))[0].cut(option);
            if both.width() > 4.0 && both.height() > 4.0 && shown.as_ref() != Some(&names[at].name)
            {
                found = Some((at, under, both.center()));
            }
        }
    }
    found.unwrap_or_else(|| panic!("no option lies over a button"))
}

/// Goes down and up, or a finger does, in the frame that comes next.
fn strike<D: Driver<Shelf>>(window: &mut D, at: Point, is_finger: bool) {
    if !is_finger {
        window.point(at);
    }
    for is_down in [true, false] {
        if is_finger {
            window.finger(at, is_down);
        } else {
            window.button(at, false, is_down);
        }
    }
}

/// What stands beneath may send or delete, and the person meant the option (Jaime, 2026-12-25). Whoever presses on has seen
/// what is there.
fn the_second_press_of_a_double_click_on_an_option_does_nothing<D: Driver<Shelf>>() {
    for is_finger in [false, true] {
        for has_frames in [false, true] {
            // One that was chosen before sends nothing, and closes the list all the same.
            for is_chosen in [false, true] {
                let case = format!("finger: {is_finger}, {has_frames}, chosen: {is_chosen}");
                let mut window = open::<D>();
                let (option, under, at) = over_a_button(&mut window);
                let name = window.app().app.options[option].name.clone();
                let mut due = vec![choose(&name)];
                if is_chosen {
                    window.app_mut().app.chosen = Some(name);
                    window.frame();
                    due.clear();
                }
                for _ in 0..2 {
                    strike(&mut window, at, is_finger);
                    if has_frames {
                        window.frame();
                    }
                }
                window.frame();
                assert!(!is_open(&window, Id::Kind), "{case}");
                assert_eq!(did(&mut window), due, "{case}");
                assert_eq!(window.app().focus(), Some(&Id::Kind), "{case}");
                strike(&mut window, at, is_finger);
                window.frame();
                assert_eq!(did(&mut window), [Act::Under(under)], "{case}: a third");
                assert_eq!(window.app().focus(), Some(&Id::Under(under)), "{case}");
            }
        }
    }
}

fn a_click_after_a_choice_acts_unless_it_is_the_second_of_a_double_click<D: Driver<Shelf>>() {
    // Slower than a double click.
    let mut window = open::<D>();
    let (_, under, at) = over_a_button(&mut window);
    strike(&mut window, at, false);
    for _ in 0..PAST {
        window.frame();
    }
    did(&mut window);
    strike(&mut window, at, false);
    window.frame();
    assert_eq!(did(&mut window), [Act::Under(under)], "a slower one");

    // At once, and on another button.
    let mut window = open::<D>();
    let (_, under, at) = over_a_button(&mut window);
    let other = if under == 0 { 1 } else { under - 1 };
    let beside = places(&window, Id::Under(other))[0].center();
    strike(&mut window, at, false);
    strike(&mut window, beside, false);
    window.frame();
    let last = did(&mut window).pop();
    assert_eq!(last, Some(Act::Under(other)), "one elsewhere");

    // Chosen by a key, with a click at the same place just before all that.
    let mut window = open::<D>();
    let (option, under, at) = over_a_button(&mut window);
    press(&mut window, Key::Escape);
    strike(&mut window, at, false);
    window.frame();
    assert_eq!(did(&mut window), [Act::Under(under)]);
    window.app_mut().app.asks.push(Effect::Focus(Id::Kind));
    window.frame();
    tap(&mut window, Key::Enter);
    window.frame();
    tap(&mut window, Key::Home);
    for _ in 0..option {
        tap(&mut window, Key::Down);
    }
    tap(&mut window, Key::Enter);
    strike(&mut window, at, false);
    window.frame();
    let name = window.app().app.options[option].name.clone();
    let due = [choose(&name), Act::Under(under)];
    assert_eq!(did(&mut window), due, "a key's choice");
}

/// The second press of a double tap presses nothing, and a finger that moves on from there scrolls as any does.
fn a_finger_that_goes_on_after_a_choice_scrolls_what_is_beneath<D: Driver<Shelf>>() {
    let mut window = open::<D>();
    let (.., at) = over_a_button(&mut window);
    strike(&mut window, at, true);
    window.frame();
    assert_eq!(did(&mut window).len(), 1);
    assert_eq!(scrolled(&window), 0.0);
    window.finger(at, true);
    window.frame();
    for step in 1..=5 {
        window.point(Point::new(at.x, at.y - 10.0 * step as f32));
        window.frame();
    }
    window.finger(Point::new(at.x, at.y - 50.0), false);
    window.frame();
    let by = scrolled(&window);
    assert!(by.abs() > 30.0, "it scrolled by {by}");
    assert_eq!(did(&mut window), []);
}

/// It neither has the focus after it, nor a word selected, which the next letter would write over.
fn a_double_click_on_an_option_over_a_field_leaves_that_alone<D: Driver<Shelf>>() {
    let mut window = open_with::<D>(|shelf| shelf.is_open = true);
    press(&mut window, Key::Enter);
    let name = places(&window, Id::Name)[0];
    let mut options = places(&window, Id::Within).into_iter().skip(2);
    let at = options.find_map(|option| {
        let both = option.cut(&name);
        (both.height() > 4.0).then(|| both.center())
    });
    let at = at.unwrap_or_else(|| panic!("no option lies over the field"));
    strike(&mut window, at, false);
    window.frame();
    strike(&mut window, at, false);
    window.frame();
    window.rest();
    assert_eq!(window.app().focus(), Some(&Id::Within));
    did(&mut window);
    window.text("x");
    window.frame();
    window.rest();
    let written = did(&mut window);
    let is_written = written.iter().any(|it| matches!(it, Act::Write(_)));
    assert!(!is_written, "{written:?}");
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
    for (key, modifiers) in [
        (Key::Enter, Modifiers::NONE),
        (Key::Space, Modifiers::NONE),
        (Key::Up, Modifiers::NONE),
        (Key::Down, Modifiers::NONE),
        (Key::Up, ALT),
        (Key::Down, ALT),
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
        (Key::Up, ALT),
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

/// The focus lands on the select that took the place of the one it was on, whose list went with it, also where the program
/// itself asks for that.
fn a_select_of_the_same_name_in_a_new_generation_is_closed<D: Driver<Shelf>>() {
    let cases = [
        (Id::Kind, false, vec![]),
        (Id::Kind, false, vec![Effect::Focus(Id::Kind)]),
        (Id::Kind, false, vec![Effect::Restore(Id::Kind)]),
        (Id::Within, true, vec![]),
    ];
    for (id, is_open_dialog, asks) in cases {
        let mut window = open_with::<D>(|shelf| shelf.is_open = is_open_dialog);
        press(&mut window, Key::Enter);
        assert!(is_open(&window, id));
        let shelf = &mut window.app_mut().app;
        if is_open_dialog {
            shelf.dialog += 1;
        } else {
            shelf.generation += 1;
        }
        shelf.asks = asks;
        window.frame();
        window.rest();
        assert_eq!(window.app().focus(), Some(&id));
        assert!(!is_open(&window, id), "{id:?}");
        press(&mut window, Key::Enter);
        assert!(is_open(&window, id), "{id:?} opens anew");
        assert_eq!(did(&mut window), []);
    }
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

/// Has others come before, after and between, one go, and one stand otherwise.
fn change(shelf: &mut Shelf) {
    let options = &mut shelf.options;
    options.retain(|it| it.name != "Fig");
    options[3].state = Some("ripe".to_owned());
    for (at, name) in [(0, "Acorn"), (4, "Berry"), (9, "Zucchini")] {
        options.insert(at, SelectOption::new(name, ()));
    }
}

/// How a person chooses what they see at a place, which is so many from the first.
type Way<D> = fn(&mut D, Point, usize);

fn ways<D: Driver<Shelf>>() -> [(&'static str, Way<D>); 3] {
    [
        ("the pointer", |window, at, _| {
            window.point(at);
            window.frame();
            strike(window, at, false);
        }),
        ("a finger", |window, at, _| strike(window, at, true)),
        ("the keyboard", |window, _, index| {
            tap(window, Key::Home);
            for _ in 0..index {
                tap(window, Key::Down);
            }
            tap(window, Key::Enter);
        }),
    ]
}

/// Whatever comes, before, after or between, and whatever goes: nothing moves in it, and each option is chosen where a person
/// sees it. The next opening has them all.
fn a_list_stands_as_it_was_when_it_opened<D: Driver<Shelf>>() {
    for (what, way) in ways::<D>() {
        for index in [0, 3, 7] {
            let mut window = open::<D>();
            press(&mut window, Key::Enter);
            let (stood, said) = (places(&window, Id::Kind), options(&window));
            window.app_mut().app.chosen = Some("Apple".to_owned());
            change(&mut window.app_mut().app);
            window.frame();
            window.rest();
            assert_eq!(places(&window, Id::Kind), stood, "{what}");
            assert_eq!(options(&window), said, "{what}");
            assert_eq!(heard(&window), "Banana", "{what}: it stays active");
            way(&mut window, stood[2 + index].center(), index);
            window.frame();
            window.rest();
            let due = match index {
                // It was chosen meanwhile.
                0 => vec![],
                3 => vec![choose("Cherry")],
                _ => vec![choose("Two words")],
            };
            assert_eq!(did(&mut window), due, "{what}");
            assert!(!is_open(&window, Id::Kind), "{what}");
        }
    }
    let mut window = open::<D>();
    press(&mut window, Key::Enter);
    change(&mut window.app_mut().app);
    press(&mut window, Key::Escape);
    press(&mut window, Key::Enter);
    let shown =
        window.told(|heard| heard.nodes[&heard.nodes[&node_id(&Id::Kind)].children[0]].size);
    assert_eq!(shown, Some(10));
    press(&mut window, Key::End);
    assert_eq!(heard(&window), "Zucchini");
    // Then all of them go.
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

/// It is chosen by nothing, and the list stays for another to be. Tab goes on all the same.
fn an_option_that_is_gone_says_so_and_can_t_be_chosen<D: Driver<Shelf>>() {
    let shows = |window: &D| {
        let mut marks = window.app().marks().iter();
        marks.any(|mark| matches!(mark, Mark::Text(own) if own.text == "Gone"))
    };
    for (what, way) in ways::<D>() {
        let mut window = open::<D>();
        press(&mut window, Key::Enter);
        let stood = places(&window, Id::Kind);
        assert!(!shows(&window));
        change(&mut window.app_mut().app);
        window.frame();
        assert!(shows(&window), "{what}");
        way(&mut window, stood[2 + 4].center(), 4);
        window.frame();
        window.rest();
        assert_eq!(did(&mut window), [], "{what}");
        assert!(is_open(&window, Id::Kind), "{what}");
        window.told(|heard| {
            let list = heard.nodes[&node_id(&Id::Kind)].children[0];
            let node = &heard.nodes[&heard.nodes[&list].children[4]];
            assert_eq!(node.label.as_deref(), Some("Fig"), "{what}");
            assert!(node.disabled && node.actions.is_empty(), "{what}");
            assert_eq!(node.description.as_deref(), Some("Gone"), "{what}");
        });
        window.tab(false);
        window.frame();
        window.rest();
        assert_eq!(did(&mut window), [], "{what}");
        assert_eq!(window.app().focus(), Some(&Id::Under(0)), "{what}");
    }
}

/// However long its name is, on one line or on more.
fn the_word_that_one_is_gone_covers_no_part_of_a_letter<D: Driver<Shelf>>() {
    let named = |count: usize| SelectOption::new("m".repeat(count), ());
    let mut window = open_with::<D>(|shelf| shelf.options = (12..20).map(named).collect());
    press(&mut window, Key::Enter);
    window.app_mut().app.options = vec![SelectOption::new("Another", ())];
    window.frame();
    let marks = window.app().marks();
    let (mut gone, mut covered) = (0, 0);
    for (at, mark) in marks.iter().enumerate() {
        let Mark::Text(name) = mark else { continue };
        if !name.text.starts_with("mmm") {
            continue;
        }
        let word = marks[at..].iter().find_map(|mark| match mark {
            Mark::Text(it) if it.text == "Gone" => Some(it.rect),
            _ => None,
        });
        let word = word.unwrap();
        gone += 1;
        for line in &name.lines {
            let (top, bottom) = (name.rect.top + line.top, name.rect.top + line.bottom);
            let across = |x: f32| name.rect.left + x;
            let ends = line.stops.last().map_or(0.0, |(_, x)| across(*x));
            if !(top..bottom).contains(&word.center().y) || ends <= word.left {
                continue;
            }
            // What was painted over its letters begins between two of them.
            let fills = marks[at..].iter().find_map(|mark| match mark {
                Mark::Fill(it, _) if it.contains(word.center()) => Some(it.left),
                _ => None,
            });
            let left = fills.unwrap();
            covered += 1;
            let mut stops = line.stops.iter().map(|(_, x)| (across(*x) - left).abs());
            assert!(stops.any(|it| it <= 0.5), "{} is cut at {left}", name.text);
        }
    }
    assert!(
        gone > 2 && covered > 0,
        "{gone} are gone, {covered} covered"
    );
}

/// Such as a file whose name was looked for.
fn one_that_is_called_otherwise_meanwhile_is_no_other<D: Driver<Shelf>>() {
    let mut window = open_with::<D>(|shelf| shelf.options[4].id = Some(NodeId(4)));
    press(&mut window, Key::Enter);
    let at = places(&window, Id::Kind)[2 + 4].center();
    let options = &mut window.app_mut().app.options;
    options[4].name = "A fig".to_owned();
    options.insert(0, SelectOption::new("Fig", ()));
    window.frame();
    click(&mut window, at);
    assert_eq!(did(&mut window), [choose("A fig")]);
}

/// The options change after the last frame that a person saw, and a press comes in the next: it means the option that was
/// shown there, by whatever way it comes, and nothing where that has gone.
fn a_press_means_the_option_that_was_shown<D: Driver<Shelf>>() {
    type Press<D> = fn(&mut D, Point, NodeId);
    let presses: [(&str, Press<D>); 4] = [
        ("the button that goes up", |window, at, _| {
            window.button(at, false, false);
        }),
        ("the pointer, and Enter", |window, at, _| {
            window.point(Point::new(at.x + 3.0, at.y));
            tap(window, Key::Enter);
        }),
        ("a tool's click", |window, _, node| {
            window.ask(Action::Click, node);
        }),
        ("a tool's focus, and Enter", |window, _, node| {
            window.ask(Action::Focus, node);
            tap(window, Key::Enter);
        }),
    ];
    for (what, act) in presses {
        for is_gone in [false, true] {
            let mut window = open::<D>();
            press(&mut window, Key::Enter);
            let at = places(&window, Id::Kind)[2 + 4].center();
            let node = window.told(|heard| {
                let list = &heard.nodes[&heard.nodes[&node_id(&Id::Kind)].children[0]];
                list.children[4]
            });
            assert_eq!(
                window.told(|it| it.nodes[&node].label.clone()).as_deref(),
                Some("Fig")
            );
            if what.starts_with("the button") {
                window.point(at);
                window.button(at, false, true);
                window.frame();
            }
            let options = &mut window.app_mut().app.options;
            if is_gone {
                options.remove(4);
            } else {
                options.insert(0, SelectOption::new("Acorn", ()));
            }
            act(&mut window, at, node);
            window.frame();
            window.rest();
            let did = did(&mut window);
            if is_gone {
                let others = did.iter().any(|it| *it != choose("Banana"));
                assert!(!others, "{what}, where it is gone: {did:?}");
            } else {
                assert_eq!(did, [choose("Fig")], "{what}, where it has moved");
            }
        }
    }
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
                it.label.clone().unwrap_or_default().into(),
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
    // One that stands otherwise meanwhile is told so at the next opening.
    let before = window.told(|heard| (heard.sent, heard.announced().len()));
    window.app_mut().app.options[0].state = Some("ripe".to_owned());
    window.frame();
    window.rest();
    let after = window.told(|heard| (heard.sent, heard.announced().len()));
    assert_eq!(after.1, before.1);
    assert_eq!(after.0, before.0, "nodes that were told anew");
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

fn a_long_name_gives_up_its_middle_and_how_it_stands_none_of_it<D: Driver<Shelf>>() {
    let long = "Banana, of the kind that is yellow and has a name with no end to it";
    let mut window = open_with::<D>(|shelf| {
        shelf.options[2] = SelectOption {
            state: Some("not ripe".to_owned()),
            about: Some("in the kitchen".to_owned()),
            ..SelectOption::new(long, ())
        };
        shelf.chosen = Some(long.to_owned());
    });
    // Beneath it, since the name takes all the room there is.
    let closed = painted(&window, Id::Kind);
    assert!(
        closed.starts_with("Banana") && closed.ends_with("to it"),
        "{closed}"
    );
    assert!(closed.contains('\u{2026}'), "{closed}");
    let field = places(&window, Id::Kind)[0];
    assert!((field.width() - 200.0).abs() < 1.0, "{field:?}");
    let under = place_of(&window, "not ripe");
    assert!(
        under.top >= field.bottom && under.left == field.left,
        "{under:?}"
    );
    press(&mut window, Key::Enter);
    let all = format!("{long}\nnot ripe \u{b7} in the kitchen");
    assert!(texts(&window).contains(&all), "{:?}", texts(&window));
    // Another that differs at its end alone, and one with room beside it.
    let other = long.replace("end to it", "end at all");
    let shelf = &mut window.app_mut().app;
    shelf.options[3].name.clone_from(&other);
    shelf.options[4].state = Some("ripe".to_owned());
    shelf.chosen = Some(other);
    press(&mut window, Key::Escape);
    assert!(painted(&window, Id::Kind).ends_with("at all"));
    window.app_mut().app.chosen = Some("Fig".to_owned());
    window.frame();
    window.rest();
    let field = places(&window, Id::Kind)[0];
    let beside = place_of(&window, "ripe");
    assert!(
        beside.left >= field.right && beside.right <= 220.0,
        "{beside:?}"
    );
    assert!(
        field.top < beside.top && beside.bottom < field.bottom,
        "{beside:?}"
    );
    // What it shows for its name is the name to a tool all the same.
    window.app_mut().app.options[4].short = Some(Short {
        before: "<".to_owned(),
        name: "F".to_owned(),
        after: "> (2)".to_owned(),
        yields: false,
    });
    window.frame();
    window.rest();
    assert_eq!(painted(&window, Id::Kind), "<F> (2)");
    let value = window.told(|heard| heard.nodes[&node_id(&Id::Kind)].value.clone());
    assert_eq!(value.as_deref(), Some("Fig \u{b7} ripe"));
    // What stands around it is whole however long it is, and however its letters run.
    let long = "Fig, of the kind that is dried and has a name with no end";
    let hebrew = "\u{5ea}\u{5d0}\u{5e0}\u{5d4} ".repeat(20);
    for name in [long, hebrew.trim(), &"\u{FDFD}".repeat(20)] {
        let short = &mut window.app_mut().app.options[4].short;
        short.as_mut().unwrap_or_else(|| panic!("is there")).name = name.to_owned();
        window.frame();
        window.rest();
        let shown = painted(&window, Id::Kind);
        let own = shown
            .strip_prefix('<')
            .and_then(|it| it.strip_suffix("> (2)"));
        let (head, tail) = own
            .and_then(|it| it.split_once('\u{2026}'))
            .unwrap_or_else(|| panic!("{shown}"));
        assert!(name.starts_with(head) && name.ends_with(tail), "{shown}");
        let field = places(&window, Id::Kind)[0];
        assert!(
            place_of(&window, &shown).right <= field.right - 16.0,
            "{shown}"
        );
    }
}

fn what_is_cut_of_a_closed_select_is_its_hint<D: Driver<Shelf>>() {
    let long = "Banana, of the kind that is yellow and has a name with no end to it";
    let state = "not ripe, nor will it be before the week is out";
    let shown = |name: &str, state: Option<&str>| {
        let mut window = open_with::<D>(|shelf| {
            shelf.options[2] = SelectOption {
                state: state.map(str::to_owned),
                ..SelectOption::new(name, ())
            };
            shelf.chosen = Some(name.to_owned());
        });
        let field = places(&window, Id::Kind)[0];
        window.point(field.center());
        for _ in 0..60 {
            window.frame();
        }
        window
    };
    for (name, state, hint) in [
        ("Fig", Some("ripe"), None),
        (long, Some("ripe"), Some(long.to_owned())),
        ("Fig", Some(state), Some(state.to_owned())),
        (long, Some(state), Some(format!("{long}, {state}"))),
    ] {
        let mut window = shown(name, state);
        let is_told = |window: &D, hint: &str| texts(window).iter().any(|it| it == hint);
        match hint {
            Some(hint) => {
                assert!(is_told(&window, &hint), "{hint}: {:?}", texts(&window));
                let at = places(&window, Id::Kind)[0].center();
                click(&mut window, at);
                assert!(is_open(&window, Id::Kind));
                for _ in 0..60 {
                    window.frame();
                }
                let all = texts(&window);
                let told = all.iter().filter(|it| **it == hint).count();
                assert_eq!(told, 0, "its open list has it: {all:?}");
            }
            None => assert_eq!(texts(&window).iter().filter(|it| *it == name).count(), 1),
        }
    }
}

fn what_yields_goes_before_too_little_of_the_name_is_left<D: Driver<Shelf>>() {
    let long = "a-very-long-name-that-goes-on-and-on";
    for (after, yields, has_after) in [
        (" at 4:03", true, true),
        (" and what stands here", true, false),
        (" and what stands here", false, true),
    ] {
        let window = open_with::<D>(|shelf| {
            shelf.options[2].short = Some(Short {
                before: String::new(),
                name: long.to_owned(),
                after: after.to_owned(),
                yields,
            });
        });
        let shown = painted(&window, Id::Kind);
        assert_eq!(shown.ends_with(after), has_after, "{shown}");
        assert!(shown.contains('\u{2026}'), "{shown}");
        assert!(!yields || shown.starts_with("a-ve"), "{shown}");
    }
}

/// Where a text is painted.
fn place_of<D: Driver<Shelf>>(window: &D, text: &str) -> Rect {
    let mut marks = window.app().marks().iter();
    let found = marks.find_map(|mark| match mark {
        Mark::Text(own) if own.text == text => Some(own.rect),
        _ => None,
    });
    found.unwrap_or_else(|| panic!("{text:?} isn't painted"))
}

/// The one text that is painted in a closed select.
fn painted<D: Driver<Shelf>>(window: &D, id: Id) -> String {
    let field = places(window, id)[0];
    let marks = window.app().marks().iter();
    let texts = marks.filter_map(|mark| match mark {
        Mark::Text(own) if field.contains(own.rect.center()) => Some(own.text.clone()),
        _ => None,
    });
    let texts: Vec<String> = texts.collect();
    assert_eq!(texts.len(), 1, "{texts:?}");
    texts.concat()
}

/// The option that a key has just come to shows, whichever way the wheel turns in that frame.
fn a_key_shows_the_option_it_comes_to_though_the_wheel_turns_in_that_frame<D: Driver<Shelf>>() {
    for points in [-600.0, 600.0] {
        let mut window = open_long::<D>();
        let options = places(&window, Id::Kind);
        window.point(options[4].center());
        window.frame();
        window.key(Key::Down, Modifiers::NONE, true);
        window.wheel(Wheel { points, lines: 0.0 });
        window.frame();
        let active = heard(&window);
        let (list, row) = (options[1], place_of(&window, &active));
        assert!(
            list.top <= row.top && row.bottom <= list.bottom,
            "a turn by {points}: {active} is at {row:?}"
        );
    }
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
