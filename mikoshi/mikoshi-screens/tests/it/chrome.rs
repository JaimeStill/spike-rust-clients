//! The header, its keys, and the help that lists them.

use crate::places::ITEM;
use crate::support::{self, Answers, Shown, focus_on, open, open_at, press, rest, silent};
use mikoshi_domain::time::Zone;
use mikoshi_fixture::answers::SHARE;
use mikoshi_screens::screen::{Id, Region};
use mikoshi_state::command::{Command, Task};
use mikoshi_state::focus::{BINDINGS, InDialog, InHeader, InView};
use mikoshi_state::location::Location;
use mikoshi_state::settings::{Command as Settle, Setting, TextSize};
use mikoshi_state::state::Start;
use native_contract::{Driver, Mark};
use native_frame::App as _;
use native_interface::aria::Role;
use native_interface::{Key, Kind, Modifiers};
use native_surface::{Point, Wheel};

/// What a person finds after using a control: where they are, what is open, and what has the keyboard.
#[derive(Debug, Clone, PartialEq)]
struct Found {
    location: Location,
    dialog: Option<&'static str>,
    has_notices: bool,
    has_contexts: bool,
    is_searching: bool,
}

fn found(window: &Shown) -> Found {
    let state = window.app().app.state();
    let title = state.dialog().map(|it| it.title().to_owned());
    Found {
        location: state.location(),
        dialog: title.map(|it| match it.as_str() {
            "Settings" => "Settings",
            "Upload" => "Upload",
            "Keyboard shortcuts" => "Keyboard shortcuts",
            other => panic!("{other}"),
        }),
        has_notices: state.shows_notices(),
        has_contexts: state.shows_contexts(),
        is_searching: window.app().focus() == Some(&Id::Header(InHeader::Search)),
    }
}

#[test]
fn each_key_does_what_its_control_in_the_header_does_from_anywhere_but_a_field_or_under_a_dialog() {
    for width in [1280.0, 390.0] {
        // With a place to go back to, and one forward.
        let start = || {
            let mut window = open(Start::in_zone(Zone::UTC), silent, width);
            let share = format!("/contexts/{SHARE}");
            let sessions = Location::read(&format!("{share}/chat"));
            let item = Location::read(&format!("{share}/items/{ITEM}"));
            for command in [
                Command::Open(item),
                Command::Open(Location::read(&share)),
                Command::Open(sessions),
                Command::Back,
            ] {
                window.app_mut().app.ask(command);
                rest(&mut window);
            }
            window
        };
        let before = found(&start());
        let mut did = Vec::new();
        for binding in BINDINGS {
            let (Some(character), Some(control)) = (binding.character, binding.does.in_header())
            else {
                // The system's own keys: see `back_and_forward_are_seen_and_used` and `undo`.
                continue;
            };
            let press = |window: &mut Shown| {
                let shift = character.is_uppercase();
                let held = Modifiers {
                    shift,
                    ..Modifiers::NONE
                };
                window.press(Key::Char(character), held);
                window.frame();
                window.rest();
            };
            let mut clicked = start();
            support::press_in_header(&mut clicked, control);
            clicked.rest();
            let expected = found(&clicked);
            assert_ne!(expected, before, "{binding:?} at {width}");
            assert!(!did.contains(&expected), "{binding:?} as another");
            did.push(expected.clone());
            for from in [InHeader::Contexts, InHeader::Notices] {
                let mut pressed = start();
                focus_on(&mut pressed, &Id::Header(from));
                press(&mut pressed);
                assert_eq!(found(&pressed), expected, "{binding:?} at {width}");
            }
            // In a field it is a letter.
            let mut writing = start();
            support::press_in_header(&mut writing, InHeader::Search);
            let there = found(&writing);
            press(&mut writing);
            assert_eq!(found(&writing), there, "{binding:?} at {width}");
            let query = writing.app().app.state().query().to_owned();
            assert_eq!(query, character.to_string());
            // Under a dialog it isn't heard.
            let mut covered = start();
            support::press(&mut covered, Key::Char('?'));
            let there = found(&covered);
            press(&mut covered);
            assert_eq!(found(&covered), there, "{binding:?} at {width}");
            support::press(&mut covered, Key::Escape);
            assert_eq!(found(&covered), before, "Escape closes it, at {width}");
        }
    }
}

/// The help's rows as a tool is told them, each by its cells.
fn table(window: &Shown) -> Vec<Vec<String>> {
    window.told(|heard| {
        let mut nodes = heard.nodes.values();
        let table = nodes.find(|it| it.role == Role::Table);
        let table = table.unwrap_or_else(|| panic!("no table"));
        let rows = table.children.iter().map(|id| {
            let row = &heard.nodes[id];
            assert_eq!(row.role, Role::Row);
            let cells = row.children.iter().map(|id| {
                let label = heard.nodes[id].label.as_deref();
                label.unwrap_or_default().to_owned()
            });
            cells.collect()
        });
        rows.collect()
    })
}

#[test]
fn the_help_lists_the_keys_the_page_hears_and_says_which_the_settings_turn_off() {
    let web = [
        ["Keys", "Action"],
        ["C", "Contexts"],
        ["T", "Chats"],
        [&format!("Shift+H or {BACK}"), "Back"],
        [&format!("Shift+L or {FORWARD}"), "Forward"],
        [&format!("~ or {HOME}"), "Home"],
        ["/", "Search"],
        ["U", "Upload"],
        ["N", "Notices"],
        ["F", "Signals"],
        ["?", "Help"],
        ["S", "Settings"],
        ["I", "Details of a file"],
        [UNDO, "Undo a rename or a move"],
        ["H or J or K or L", "Left, down, up, right"],
    ];
    // As high as all of it needs.
    let mut window = open_at(
        Start::in_zone(Zone::UTC),
        silent as Answers,
        (1280.0, 800.0),
    );
    let heard = window.app().app.state().shortcuts();
    press(&mut window, Key::Char('?'));
    assert_eq!(window.app().focus(), Some(&Id::Dialog(InDialog::Top)));
    let listed = table(&window);
    assert_eq!(listed, web);
    let keys = heard.iter().map(|it| match it.character {
        it if it.is_uppercase() => format!("Shift+{it}"),
        it => it.to_uppercase().to_string(),
    });
    let [own @ .., _] = &listed[1..] else {
        unreachable!("it was compared");
    };
    let letters = own.iter().flat_map(|it| it[0].split(" or "));
    // What a file alone has is heard where one is open.
    let letters = letters.filter(|it| !["I", BACK, FORWARD, HOME, UNDO].contains(it));
    assert!(keys.eq(letters));
    // Turned off, they are listed still, each with the word that says so, drawn too.
    press(&mut window, Key::Escape);
    let off = Command::Settings(Settle::Set(Setting::Shortcuts(false)));
    window.app_mut().app.ask(off);
    window.app_mut().app.ask(Command::ShowHelp);
    rest(&mut window);
    let listed = table(&window);
    let keys: Vec<_> = listed[1..].iter().map(|it| it[0].as_str()).collect();
    assert_eq!(
        keys,
        [
            "C, off",
            "T, off",
            &format!("Shift+H, off or {BACK}"),
            &format!("Shift+L, off or {FORWARD}"),
            &format!("~, off or {HOME}"),
            "/, off",
            "U, off",
            "N, off",
            "F, off",
            "?, off",
            "S, off",
            "I, off",
            UNDO,
            "H, off or J, off or K, off or L, off",
        ]
    );
    assert_eq!(drawn(&window, "off"), 16);
    support::whole(&window, &Id::Region(Region::Note));
}

/// What the key that takes a rename or a move back is called here.
const UNDO: &str = if cfg!(target_os = "macos") {
    "\u{2318}+Z"
} else {
    "Ctrl+Z"
};

/// What the system's own keys for back and forward are called here.
const BACK: &str = if cfg!(target_os = "macos") {
    "\u{2318}+["
} else {
    "Alt+\u{2190}"
};
const FORWARD: &str = if cfg!(target_os = "macos") {
    "\u{2318}+]"
} else {
    "Alt+\u{2192}"
};
/// And the one home.
const HOME: &str = if cfg!(target_os = "macos") {
    "\u{2325}+Home"
} else {
    "Alt+Home"
};

#[test]
fn back_and_forward_are_seen_and_used() {
    for width in [1280.0, 390.0] {
        let mut window = open(Start::in_zone(Zone::UTC), silent, width);
        let [contexts, back, forward] =
            [InHeader::Contexts, InHeader::Back, InHeader::Forward].map(Id::Header);
        let at = |window: &Shown, id: &Id| support::whole(window, id);
        let refused = |window: &Shown, id: &Id| {
            window.told(|heard| heard.nodes[&native_interface::node_id(id)].disabled)
        };
        // In the header's one row, in order.
        let row = [&contexts, &back, &Id::Header(InHeader::Home)].map(|id| at(&window, id));
        assert!(row.is_sorted_by(|a, b| a.right < b.left && a.center().y == b.center().y));
        let start = window.app().app.state().location();
        // The way forward is in the menu where it has no room.
        let shows_both = width > 1000.0;
        assert!(refused(&window, &back) && (!shows_both || refused(&window, &forward)));
        press(&mut window, Key::Char('f'));
        assert!(!refused(&window, &back) && (!shows_both || refused(&window, &forward)));
        // The hint says the key.
        window.point(at(&window, &back).center());
        wait(&mut window, 0.7);
        assert_eq!(
            drawn(&window, &format!("Back (Shift+H or {BACK})")),
            1,
            "at {width}"
        );
        for (way, expected) in [
            (InHeader::Back, start),
            (InHeader::Forward, Location::Signals),
        ] {
            support::press_in_header(&mut window, way);
            assert_eq!(window.app().app.state().location(), expected, "at {width}");
        }
        assert!(!refused(&window, &back) && (!shows_both || refused(&window, &forward)));
    }
}

/// How often a text is painted.
fn drawn(window: &Shown, text: &str) -> usize {
    let marks = window.app().marks().iter();
    let texts = marks.filter(|mark| matches!(mark, Mark::Text(it) if it.text == text));
    texts.count()
}

/// Frames for this long; a window's frame here is a sixtieth of a second.
fn wait(window: &mut Shown, seconds: f32) {
    for _ in 0..(seconds * 60.0) as usize {
        window.frame();
    }
}

#[test]
fn a_glyph_s_name_shows_after_half_a_second_of_the_pointer_or_the_keyboard_and_goes_with_it() {
    // Where there is no room for the key beside the glyph, the hint has it.
    for (width, notices, upload) in [
        (1280.0, "Notices", "Upload"),
        (390.0, "Notices (N)", "Upload (U)"),
    ] {
        let mut window = open(Start::in_zone(Zone::UTC), silent, width);
        let at = support::whole(&window, &Id::Header(InHeader::Notices));
        window.point(at.center());
        wait(&mut window, 0.3);
        assert_eq!(drawn(&window, notices), 0, "at once, at {width}");
        assert!(window.wakes().is_some(), "nothing wakes it to show");
        wait(&mut window, 0.4);
        assert_eq!(drawn(&window, notices), 1, "at {width}");
        window.point(at.center().moved(0.0, 300.0));
        window.frame();
        assert_eq!(drawn(&window, notices), 0, "it stays, at {width}");
        // By the keyboard, and gone once the focus is.
        while window.app().focus() != Some(&Id::Header(InHeader::Upload)) {
            window.tab(false);
            window.frame();
        }
        wait(&mut window, 0.7);
        assert_eq!(drawn(&window, upload), 1, "at {width}");
        window.tab(false);
        window.frame();
        assert_eq!(drawn(&window, upload), 0, "at {width}");
    }
}

/// Every stop Tab makes in the open dialog, from the first after its title.
fn stops(window: &mut Shown) -> Vec<Id> {
    let mut stops = Vec::new();
    loop {
        window.tab(false);
        rest(window);
        let now = window.app().focus().cloned();
        let now = now.unwrap_or_else(|| panic!("no focus"));
        if stops.contains(&now) {
            return stops;
        }
        stops.push(now);
        assert!(stops.len() < 20, "{stops:?}");
    }
}

#[test]
fn the_keyboard_reaches_the_end_of_the_help_where_it_doesn_t_fit_its_window() {
    let body = Id::Region(Region::Body);
    let mut window = open(Start::in_zone(Zone::UTC), silent, 390.0);
    // A high phone's.
    window.resize((390.0, 900.0));
    press(&mut window, Key::Char('?'));
    let close = Id::Dialog(InDialog::Close);
    assert_eq!(
        stops(&mut window),
        std::slice::from_ref(&close),
        "all of it shows"
    );
    window.resize((390.0, 420.0));
    rest(&mut window);
    let around = stops(&mut window);
    assert!(
        around.contains(&body) && around.contains(&close),
        "{around:?}"
    );
    while window.app().focus() != Some(&body) {
        window.tab(false);
        window.frame();
    }
    // The note under the keys, and the dialog's part that scrolls.
    let note = |window: &Shown| {
        let marks = window.app().marks().iter();
        let mut notes = marks.filter_map(|mark| match mark {
            Mark::Text(it) if it.text.starts_with("Screen readers") => Some(it.rect.bottom),
            _ => None,
        });
        notes.next().unwrap_or_else(|| panic!("no note"))
    };
    let view = support::whole(&window, &body);
    assert!(note(&window) > view.bottom, "the end shows already");
    press(&mut window, Key::End);
    assert!(note(&window) <= view.bottom, "{} {view:?}", note(&window));
}

#[test]
fn a_dialog_s_body_scrolls_by_the_wheel_over_it_and_by_nothing_over_or_on_its_title() {
    let mut window = open(Start::in_zone(Zone::UTC), silent, 390.0);
    window.resize((390.0, 420.0));
    press(&mut window, Key::Char('?'));
    window.rest();
    let first = |window: &Shown| {
        let first = |mark: &Mark| match mark {
            Mark::Text(it) if it.text == "Keys" => Some(it.rect.top),
            _ => None,
        };
        let top = window.app().marks().iter().find_map(first);
        top.unwrap_or_else(|| panic!("no table"))
    };
    let before = first(&window);
    // The focus is on the title or on Close, which are no part of what scrolls.
    press(&mut window, Key::End);
    window.rest();
    assert!((first(&window) - before).abs() < 0.5, "a key scrolled it");
    let title = support::whole(&window, &Id::Dialog(InDialog::Top));
    let body = support::whole(&window, &Id::Region(Region::Body));
    // As on the web, where the title stands outside of what overflows.
    for (over, expected) in [(title, 0.0), (body, -60.0)] {
        window.point(over.center());
        window.wheel(Wheel {
            points: -60.0,
            ..Wheel::default()
        });
        rest(&mut window);
        let moved = first(&window) - before;
        assert!((moved - expected).abs() < 0.5, "{moved}, not {expected}");
    }
}

#[test]
fn each_dialog_opens_at_its_top_wherever_it_or_another_was_left() {
    // How far the first of the open dialog's parts is above the top of what shows them.
    let above = |window: &Shown, first: &str| {
        let body = support::whole(window, &Id::Region(Region::Body));
        let mut marks = window.app().marks().iter();
        let top = marks.find_map(|mark| match mark {
            Mark::Text(it) if it.text == first => Some(it.rect.top),
            _ => None,
        });
        body.top - top.unwrap_or_else(|| panic!("no {first}"))
    };
    // Each dialog, by its key and its first words, opened as the other was left at its end.
    for ((one, first), (other, words)) in [
        (('s', "Theme"), ('?', "Keys")),
        (('?', "Keys"), ('s', "Theme")),
        (('?', "Keys"), ('?', "Keys")),
        (('s', "Theme"), ('s', "Theme")),
    ] {
        let mut window = open(Start::in_zone(Zone::UTC), silent, 390.0);
        window.resize((390.0, 420.0));
        press(&mut window, Key::Char(one));
        // Back past what is over the body to the last stop, which it scrolls to, or by End, where that is the body itself.
        let mut left = 0.0;
        for _ in 0..4 {
            window.tab(true);
            press(&mut window, Key::End);
            left = above(&window, first);
            if left > 20.0 {
                break;
            }
        }
        assert!(left > 20.0, "{one} scrolls by {left}");
        press(&mut window, Key::Escape);
        press(&mut window, Key::Char(other));
        let above = above(&window, words);
        assert!(above < 0.0, "{other} opens {above} down after {one}");
    }
}

#[test]
fn the_settings_whose_last_control_is_at_their_end_have_no_stop_of_their_own() {
    let mut window = open(Start::in_zone(Zone::UTC), silent, 390.0);
    window.resize((390.0, 420.0));
    press(&mut window, Key::Char('s'));
    window.rest();
    let around = stops(&mut window);
    assert!(around.len() > 6, "{around:?}");
    assert!(!around.contains(&Id::Region(Region::Body)), "{around:?}");
}

/// What there is no room for goes into a menu of two at least, and the search, the contexts and what waits for a person never do. More
/// room shows no fewer, and all of it stands on one row, but on a phone with the largest letters.
#[test]
fn the_header_gives_way_by_the_room_it_has() {
    let all: Vec<InHeader> = BINDINGS
        .iter()
        .filter_map(|it| it.does.in_header())
        .collect();
    for text in [TextSize::default(), TextSize::Largest] {
        let mut most = 0;
        for width in (300_u16..=1300).step_by(20).map(f32::from) {
            let case = format!("{width}, {text:?}");
            let window = open_at(
                support::start(Location::HOME, text),
                silent as Answers,
                (width, 800.0),
            );
            let page = window.app().page();
            let stands = |id: &Id| page.find(id).is_some();
            let menu = page.find(&Id::HeaderMenu).map(|it| it.kind);
            let menu: Vec<_> = match &menu {
                Some(Kind::Menu { options }) => {
                    options.iter().map(|it| it.name.to_string()).collect()
                }
                _ => Vec::new(),
            };
            assert_ne!(menu.len(), 1, "{case}: {menu:?}");
            let mut shown = 0;
            for control in &all {
                let own = Id::Header(*control);
                let shows = match control {
                    InHeader::Search => stands(&own) != stands(&Id::ShowSearch),
                    _ => stands(&own),
                };
                shown += usize::from(shows);
                let is_in_menu = menu.iter().any(|it| it == control.name());
                assert_ne!(shows, is_in_menu, "{case}: {control:?}, {menu:?}");
            }
            for id in [InHeader::Contexts, InHeader::Notices].map(Id::Header) {
                assert!(stands(&id), "{case}: {id:?}");
            }
            assert!(shown >= most, "{case}: {shown} after {most}");
            most = shown;
            let header = support::extent(&window, &Id::Region(Region::Header));
            let one = support::whole(&window, &Id::Header(InHeader::Contexts));
            let rows = if text == TextSize::Largest && width < 460.0 {
                3.0
            } else {
                2.0
            };
            assert!(
                header.height() < rows * one.height(),
                "{case}: {header:?}, {one:?}"
            );
            support::apart(&window, &case);
        }
        assert_eq!(most, all.len(), "{text:?}: all of it, in a wide one");
    }
}

/// The field has the whole row for as long as a person is in it, and nothing beneath it moves.
#[test]
fn where_the_search_is_a_button_its_field_takes_the_row_and_gives_it_back() {
    let field = Id::Header(InHeader::Search);
    let contexts = Id::Header(InHeader::Contexts);
    let view = Id::Region(Region::View);
    for text in [TextSize::default(), TextSize::Largest] {
        let mut window = open_at(
            support::start(Location::HOME, text),
            silent as Answers,
            (390.0, 844.0),
        );
        let before = support::extent(&window, &view);
        for (way, comes_to) in [
            ("the cross", Some(Id::ShowSearch)),
            ("Escape", None),
            ("Tab", None),
            ("the key", None),
        ] {
            let case = format!("{way}, {text:?}");
            if way == "the key" {
                press(&mut window, Key::Char('/'));
            } else {
                support::press_in_header(&mut window, InHeader::Search);
            }
            assert_eq!(window.app().focus(), Some(&field), "{case}");
            assert!(support::is_gone(&window, &contexts), "{case}");
            assert!(
                support::whole(&window, &field).width() > 200.0,
                "{case}: {:?}",
                support::whole(&window, &field)
            );
            assert_eq!(support::extent(&window, &view), before, "{case}");
            match way {
                "the cross" => window.click(support::whole(&window, &Id::EndSearch).center()),
                "Tab" => {
                    window.tab(false);
                    window.tab(false);
                }
                _ => press(&mut window, Key::Escape),
            }
            rest(&mut window);
            assert!(window.app().page().find(&field).is_none(), "{case}");
            support::whole(&window, &contexts);
            assert_eq!(support::extent(&window, &view), before, "{case}");
            if let Some(id) = comes_to {
                assert_eq!(window.app().focus(), Some(&id), "{case}");
            }
        }
    }
}

/// A press on another control ends the search, and does what that is for. One on nothing leaves the focus in the field, as
/// everywhere, and so the field stays: whether it has the row is never known apart from where the keyboard is.
#[test]
fn a_press_elsewhere_ends_the_search_where_it_moves_the_focus() {
    let field = Id::Header(InHeader::Search);
    for on_nothing in [false, true] {
        let mut window = open(Start::in_zone(Zone::UTC), silent, 390.0);
        support::press_in_header(&mut window, InHeader::Search);
        assert_eq!(window.app().focus(), Some(&field));
        let new = support::whole(&window, &Id::View(InView::Begin(Task::CreateContext)));
        let view = support::extent(&window, &Id::Region(Region::View));
        let at = if on_nothing {
            Point::new(view.left + 2.0, view.bottom - 2.0)
        } else {
            new.center()
        };
        let on = window.app().places().filter(|it| it.1.contains(at));
        let on = on.filter(|it| !matches!(it.0, Id::Region(_))).count();
        assert_eq!(on == 0, on_nothing, "what is pressed");
        window.click(at);
        rest(&mut window);
        let is_in_it = window.app().focus() == Some(&field);
        assert_eq!(is_in_it, on_nothing);
        let has_row = window.app().page().find(&Id::EndSearch).is_some();
        assert_eq!(has_row, is_in_it, "on nothing: {on_nothing}");
    }
}

/// As the window gets narrower the keys beside the glyphs go first, then the search is a button, and then what matters least goes
/// into the menu, one after another.
#[test]
fn what_matters_least_in_the_header_goes_first() {
    let order = [
        InHeader::Signals,
        InHeader::Help,
        InHeader::Settings,
        InHeader::Forward,
        InHeader::Upload,
        InHeader::Back,
    ];
    let (keys, folded) = ("the keys are gone", "the search is a button");
    let mut went = Vec::new();
    let mut window = open_at(
        support::start(Location::HOME, TextSize::Largest),
        silent as Answers,
        (1500.0, 800.0),
    );
    for width in (300_u16..=1500).rev().step_by(4).map(f32::from) {
        window.resize((width, 800.0));
        rest(&mut window);
        let header = support::extent(&window, &Id::Region(Region::Header));
        let has_key =
            |it: &native_contract::Painted| it.text == "U" && header.contains(it.rect.center());
        if !support::texts(&window).any(has_key) && !went.contains(&keys) {
            went.push(keys);
        }
        let page = window.app().page();
        if page.find(&Id::ShowSearch).is_some() && !went.contains(&folded) {
            went.push(folded);
        }
        let Some(Kind::Menu { options }) = page.find(&Id::HeaderMenu).map(|it| it.kind) else {
            continue;
        };
        for control in order {
            let is_in = options.iter().any(|it| it.name == control.name());
            if is_in && !went.contains(&control.name()) {
                went.push(control.name());
            }
        }
    }
    let all = [keys, folded].into_iter().chain(order.map(InHeader::name));
    assert_eq!(went, all.collect::<Vec<_>>());
}

/// Whoever is on a button as the window gets narrow is on the menu that has it, and on it again as the window gets wide.
#[test]
fn the_focus_goes_with_a_button_into_the_headers_menu_and_out_again() {
    let mut window = open(Start::in_zone(Zone::UTC), silent, 1280.0);
    let help = Id::Header(InHeader::Help);
    focus_on(&mut window, &help);
    for (width, at) in [(390.0, &Id::HeaderMenu), (1280.0, &help)] {
        window.resize((width, 800.0));
        rest(&mut window);
        assert_eq!(window.app().focus(), Some(at), "{width}");
    }
}
