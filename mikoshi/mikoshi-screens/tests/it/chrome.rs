//! The header, its keys, and the help that lists them.

use crate::support::{Bare, open, silent};
use mikoshi_domain::time::Zone;
use mikoshi_screens::Screen;
use mikoshi_screens::screen::{Id, Region};
use mikoshi_state::command::Command;
use mikoshi_state::focus::{BINDINGS, InDialog, InHeader};
use mikoshi_state::location::Location;
use mikoshi_state::settings::{Command as Settle, Setting};
use mikoshi_state::state::Start;
use native_own::Window;
use native_toolkit::contract::{Driver, Mark};
use native_toolkit::controls::aria::Role;
use native_toolkit::controls::{Key, Modifiers};
use native_toolkit::{Rect, Wheel};

fn press(window: &mut Window<Screen<Bare>>, key: Key) {
    window.press(key, Modifiers::NONE);
    window.frame();
    window.rest();
}

fn place(window: &Window<Screen<Bare>>, id: &Id) -> Option<Rect> {
    let mut places = window.app().places();
    places.find(|(it, ..)| *it == id).map(|(_, rect, _)| rect)
}

/// What a person finds after using a control: where they are, what is open, and what has the keyboard.
#[derive(Debug, PartialEq)]
struct Found {
    location: Location,
    dialog: Option<&'static str>,
    has_notices: bool,
    has_contexts: bool,
    is_searching: bool,
}

fn found(window: &Window<Screen<Bare>>) -> Found {
    let state = window.app().app.state();
    let title = state.dialog().map(|it| it.title().to_owned());
    Found {
        location: state.location(),
        dialog: title.map(|it| match it.as_str() {
            "Settings" => "Settings",
            "Keyboard shortcuts" => "Keyboard shortcuts",
            other => panic!("{other}"),
        }),
        has_notices: state.shows_notices(),
        has_contexts: state.shows_contexts(),
        is_searching: window.app().focus() == Some(&Id::Header(InHeader::Search)),
    }
}

/// Gives the focus to a control as a tool does.
fn focus(window: &mut Window<Screen<Bare>>, id: &Id) {
    window.ask(
        native_toolkit::controls::aria::Action::Focus,
        native_toolkit::node_id(id),
    );
    window.frame();
    window.rest();
    assert_eq!(window.app().focus(), Some(id));
}

#[test]
fn each_key_does_what_its_control_in_the_header_does_from_anywhere_but_a_field_or_under_a_dialog() {
    for width in [1280.0, 390.0] {
        let start = || open(Start::in_zone(Zone::UTC), silent, width);
        let before = found(&start());
        for binding in BINDINGS {
            let Some(character) = binding.character else {
                // The system's own keys: see `back_and_forward_are_seen_and_used`.
                continue;
            };
            let key = Key::Char(character);
            let id = Id::Header(binding.control);
            let mut clicked = start();
            let at = place(&clicked, &id).unwrap_or_else(|| panic!("{id:?} isn't drawn"));
            clicked.click(at.center());
            clicked.rest();
            let expected = found(&clicked);
            // Upload's dialog isn't drawn yet: its key and its button both change nothing.
            let is_missing = binding.control == InHeader::Upload;
            assert_eq!(expected == before, is_missing, "{binding:?} at {width}");
            for from in [InHeader::Contexts, InHeader::Settings] {
                let mut pressed = start();
                focus(&mut pressed, &Id::Header(from));
                press(&mut pressed, key);
                assert_eq!(found(&pressed), expected, "{binding:?} at {width}");
            }
            // In a field it is a letter.
            let mut writing = start();
            focus(&mut writing, &Id::Header(InHeader::Search));
            let there = found(&writing);
            press(&mut writing, key);
            assert_eq!(found(&writing), there, "{binding:?} at {width}");
            let query = writing.app().app.state().query().to_owned();
            assert_eq!(query, character.to_string());
            // Under a dialog it isn't heard.
            let mut covered = start();
            press(&mut covered, Key::Char('?'));
            let there = found(&covered);
            press(&mut covered, key);
            assert_eq!(found(&covered), there, "{binding:?} at {width}");
            press(&mut covered, Key::Escape);
            assert_eq!(found(&covered), before, "Escape closes it, at {width}");
        }
    }
}

/// The help's rows as a tool is told them, each by its cells.
fn table(window: &Window<Screen<Bare>>) -> Vec<Vec<String>> {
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
        ["T", "Contexts"],
        [BACK, "Back"],
        [FORWARD, "Forward"],
        ["/", "Search"],
        ["U", "Upload"],
        ["N", "Notices"],
        ["F", "Signals"],
        ["?", "Help"],
        ["S", "Settings"],
    ];
    let mut window = open(Start::in_zone(Zone::UTC), silent, 1280.0);
    let heard = window.app().app.state().shortcuts();
    press(&mut window, Key::Char('?'));
    assert_eq!(window.app().focus(), Some(&Id::Dialog(InDialog::Top)));
    let listed = table(&window);
    assert_eq!(listed, web);
    let keys = heard
        .iter()
        .map(|it| it.character.to_uppercase().to_string());
    let letters = listed[1..].iter().map(|it| it[0].clone());
    let letters = letters.filter(|it| it != BACK && it != FORWARD);
    assert!(keys.eq(letters));
    // Turned off, they are listed still, each with the word that says so, drawn too.
    press(&mut window, Key::Escape);
    let off = Command::Settings(Settle::Set(Setting::Shortcuts(false)));
    window.app_mut().app.ask(off);
    window.app_mut().app.ask(Command::ShowHelp);
    window.frame();
    window.rest();
    let listed = table(&window);
    let keys: Vec<_> = listed[1..].iter().map(|it| it[0].as_str()).collect();
    assert_eq!(
        keys,
        [
            "T, off", BACK, FORWARD, "/, off", "U, off", "N, off", "F, off", "?, off", "S, off"
        ]
    );
    assert_eq!(drawn(&window, "off"), 7);
    assert!(place(&window, &Id::Region(Region::Note)).is_some());
}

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

#[test]
fn back_and_forward_are_seen_and_used() {
    for width in [1280.0, 390.0] {
        let mut window = open(Start::in_zone(Zone::UTC), silent, width);
        let [contexts, back, forward] =
            [InHeader::Contexts, InHeader::Back, InHeader::Forward].map(Id::Header);
        let at = |window: &Window<Screen<Bare>>, id: &Id| {
            place(window, id).unwrap_or_else(|| panic!("{id:?} isn't drawn at {width}"))
        };
        let refused = |window: &Window<Screen<Bare>>, id: &Id| {
            window.told(|heard| heard.nodes[&native_toolkit::node_id(id)].disabled)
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
        assert_eq!(drawn(&window, &format!("Back ({BACK})")), 1, "at {width}");
        for (id, expected) in [(&back, start), (&forward, Location::Signals)] {
            window.click(at(&window, id).center());
            window.rest();
            assert_eq!(window.app().app.state().location(), expected, "at {width}");
        }
        assert!(!refused(&window, &back) && refused(&window, &forward));
    }
}

/// How often a text is painted.
fn drawn(window: &Window<Screen<Bare>>, text: &str) -> usize {
    let marks = window.app().marks().iter();
    let texts = marks.filter(|mark| matches!(mark, Mark::Text(it) if it.text == text));
    texts.count()
}

/// Frames for this long; a window's frame here is a sixtieth of a second.
fn wait(window: &mut Window<Screen<Bare>>, seconds: f32) {
    for _ in 0..(seconds * 60.0) as usize {
        window.frame();
    }
}

#[test]
fn a_glyph_s_name_shows_after_half_a_second_of_the_pointer_or_the_keyboard_and_goes_with_it() {
    for width in [1280.0, 390.0] {
        let mut window = open(Start::in_zone(Zone::UTC), silent, width);
        let settings = Id::Header(InHeader::Settings);
        let at = place(&window, &settings).unwrap_or_else(|| panic!("no Settings"));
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
fn stops(window: &mut Window<Screen<Bare>>) -> Vec<Id> {
    let mut stops = Vec::new();
    loop {
        window.tab(false);
        window.frame();
        window.rest();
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
    press(&mut window, Key::Char('?'));
    let close = Id::Dialog(InDialog::Close);
    assert_eq!(
        stops(&mut window),
        std::slice::from_ref(&close),
        "all of it shows"
    );
    window.resize((390.0, 420.0));
    window.frame();
    window.rest();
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
    let note = |window: &Window<Screen<Bare>>| {
        let marks = window.app().marks().iter();
        let mut notes = marks.filter_map(|mark| match mark {
            Mark::Text(it) if it.text.starts_with("Screen readers") => Some(it.rect.bottom),
            _ => None,
        });
        notes.next().unwrap_or_else(|| panic!("no note"))
    };
    let view = place(&window, &body).unwrap_or_else(|| panic!("no body"));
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
    let first = |window: &Window<Screen<Bare>>| {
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
    let title = place(&window, &Id::Dialog(InDialog::Top));
    let title = title.unwrap_or_else(|| panic!("no title"));
    let body = place(&window, &Id::Region(Region::Body));
    let body = body.unwrap_or_else(|| panic!("no body"));
    // As on the web, where the title stands outside of what overflows.
    for (over, expected) in [(title, 0.0), (body, -60.0)] {
        window.point(over.center());
        window.wheel(Wheel {
            points: -60.0,
            ..Wheel::default()
        });
        window.frame();
        window.rest();
        let moved = first(&window) - before;
        assert!((moved - expected).abs() < 0.5, "{moved}, not {expected}");
    }
}

#[test]
fn each_dialog_opens_at_its_top_or_where_it_was_left_whatever_another_was_scrolled_to() {
    let mut window = open(Start::in_zone(Zone::UTC), silent, 390.0);
    window.resize((390.0, 420.0));
    // How far the first of the open dialog's parts is above the top of what shows them.
    let above = |window: &Window<Screen<Bare>>, first: &str| {
        let body = place(window, &Id::Region(Region::Body));
        let body = body.unwrap_or_else(|| panic!("no body"));
        let mut marks = window.app().marks().iter();
        let top = marks.find_map(|mark| match mark {
            Mark::Text(it) if it.text == first => Some(it.rect.top),
            _ => None,
        });
        body.top - top.unwrap_or_else(|| panic!("no {first}"))
    };
    // Each dialog, by its key and its first words, opened as the other was left at its end.
    for ((one, _), (other, words)) in [
        (('s', "Theme"), ('?', "Keys")),
        (('?', "Keys"), ('s', "Theme")),
    ] {
        let mut window = open(Start::in_zone(Zone::UTC), silent, 390.0);
        window.resize((390.0, 420.0));
        press(&mut window, Key::Char(one));
        // The last stop, which the body scrolls to, or End, where that is the body itself.
        window.tab(true);
        press(&mut window, Key::End);
        press(&mut window, Key::Escape);
        press(&mut window, Key::Char(other));
        let above = above(&window, words);
        assert!(above < 0.0, "{other} opens {above} down after {one}");
    }
    // The same one opens where it was left.
    press(&mut window, Key::Char('?'));
    window.tab(true);
    press(&mut window, Key::End);
    let left = above(&window, "Keys");
    assert!(left > 20.0, "{left}");
    press(&mut window, Key::Escape);
    press(&mut window, Key::Char('?'));
    assert!((above(&window, "Keys") - left).abs() < 0.5);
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
