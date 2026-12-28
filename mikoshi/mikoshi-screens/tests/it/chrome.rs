//! The header, its keys, and the help that lists them.

use crate::places::ITEM;
use crate::support::{self, Answers, Shown, focus_on, open, open_at, press, rest, silent};
use mikoshi_domain::time::Zone;
use mikoshi_fixture::answers::SHARE;
use mikoshi_screens::screen::{Id, Region};
use mikoshi_state::command::Command;
use mikoshi_state::focus::{BINDINGS, InDialog, InHeader};
use mikoshi_state::location::Location;
use mikoshi_state::settings::{Command as Settle, Setting};
use mikoshi_state::state::Start;
use native_contract::{Driver, Mark};
use native_interface::aria::Role;
use native_interface::{Key, Modifiers};
use native_surface::Wheel;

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
            let id = Id::Header(control);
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
            let at = support::whole(&clicked, &id);
            clicked.click(at.center());
            clicked.rest();
            let expected = found(&clicked);
            assert_ne!(expected, before, "{binding:?} at {width}");
            assert!(!did.contains(&expected), "{binding:?} as another");
            did.push(expected.clone());
            for from in [InHeader::Contexts, InHeader::Settings] {
                let mut pressed = start();
                focus_on(&mut pressed, &Id::Header(from));
                press(&mut pressed);
                assert_eq!(found(&pressed), expected, "{binding:?} at {width}");
            }
            // In a field it is a letter.
            let mut writing = start();
            focus_on(&mut writing, &Id::Header(InHeader::Search));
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
        // In the header's first row, in order.
        let row = [&contexts, &back, &forward].map(|id| at(&window, id));
        assert!(row.is_sorted_by(|a, b| a.right < b.left && a.center().y == b.center().y));
        let start = window.app().app.state().location();
        assert!(refused(&window, &back) && refused(&window, &forward));
        press(&mut window, Key::Char('f'));
        assert!(!refused(&window, &back) && refused(&window, &forward));
        // The hint says the key.
        window.point(at(&window, &back).center());
        wait(&mut window, 0.7);
        assert_eq!(
            drawn(&window, &format!("Back (Shift+H or {BACK})")),
            1,
            "at {width}"
        );
        for (id, expected) in [(&back, start), (&forward, Location::Signals)] {
            window.click(at(&window, id).center());
            window.rest();
            assert_eq!(window.app().app.state().location(), expected, "at {width}");
        }
        assert!(!refused(&window, &back) && refused(&window, &forward));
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
    for width in [1280.0, 390.0] {
        let mut window = open(Start::in_zone(Zone::UTC), silent, width);
        let settings = Id::Header(InHeader::Settings);
        let at = support::whole(&window, &settings);
        window.point(at.center());
        wait(&mut window, 0.3);
        assert_eq!(drawn(&window, "Settings"), 0, "at once, at {width}");
        assert!(window.wakes().is_some(), "nothing wakes it to show");
        wait(&mut window, 0.4);
        assert_eq!(drawn(&window, "Settings"), 1, "at {width}");
        window.point(at.center().moved(0.0, 300.0));
        window.frame();
        assert_eq!(drawn(&window, "Settings"), 0, "it stays, at {width}");
        // By the keyboard, and gone once the focus is.
        while window.app().focus() != Some(&Id::Header(InHeader::Help)) {
            window.tab(false);
            window.frame();
        }
        wait(&mut window, 0.7);
        assert_eq!(drawn(&window, "Help"), 1, "at {width}");
        window.tab(false);
        window.frame();
        assert_eq!(drawn(&window, "Help"), 0, "at {width}");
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
