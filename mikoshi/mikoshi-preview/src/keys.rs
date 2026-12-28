//! Every key that is shown does what it says, as a person presses it: through a backend, and on egui through its bridge, and
//! not by what the key comes to.

#![allow(clippy::unwrap_used, reason = "a test fails where one does")]

use crate::client::{Client, Id, Options, Since, shipped};
use mikoshi_state::command::{Command, Task};
use mikoshi_state::focus::{BINDINGS, Binding, Bound, InHeader, InView};
use mikoshi_state::location::Location;
use mikoshi_state::settings::{Setting, Settings};
use native_contract::{Driver, Mark, Watched, go_to};
use native_interface::{Key, Modifiers, Press};

on_each_backend!(
    each_key_that_is_shown_does_what_it_says,
    a_key_with_nowhere_to_go_says_nothing,
    in_a_field_a_character_is_text_and_the_system_s_own_key_goes,
    the_hints_of_the_ways_name_the_keys_that_work,
    the_app_s_name_leads_home_by_a_click_and_by_enter,
);

/// The conversation, with a way back and one forward, and a rename to take back.
fn open<D: Driver<Client>>(has_shortcuts: bool) -> D {
    let options = Options {
        settings: Settings::default().with(Setting::Shortcuts(has_shortcuts)),
        ..Options::default()
    };
    let client = Client::new(options, shipped(), "none");
    let mut window = D::open((1280.0, 800.0), Watched::new(client));
    window.rest();
    for command in [
        Command::Open(Location::Signals),
        Command::Open(items()),
        Command::Open(Location::Signals),
        Command::Back,
    ] {
        window.app_mut().app.ask(command);
        window.rest();
    }
    let client = &mut window.app_mut().app;
    client.ask(Command::Begin(Task::RenameContext));
    client.rename(Since::Nothing);
    window.rest();
    assert!(window.app().app.state().altered().is_some());
    window
}

/// The items of the conversation's context.
fn items() -> Location {
    let talk = Options::default().location;
    Location::Context(talk.context().unwrap())
}

/// What the keys change.
fn found<D: Driver<Client>>(window: &D) -> String {
    let state = window.app().app.state();
    let dialog = state.dialog().map(|it| it.title().to_owned());
    let is_searching = window.app().focus() == Some(&Id::Header(InHeader::Search));
    let shows = (state.shows_notices(), state.shows_contexts());
    let is_open = (dialog, shows, is_searching);
    format!("{:?} {is_open:?} {:?}", state.location(), state.altered())
}

/// Presses a key as this system's person does: with Command on a Mac, where the page says Control.
fn press<D: Driver<Client>>(window: &mut D, press: &Press) {
    let Modifiers { control, .. } = press.modifiers;
    let held = Modifiers {
        control: control && !D::MAC,
        meta: control && D::MAC,
        ..press.modifiers
    };
    window.press(press.key, held);
    window.frame();
    window.rest();
}

/// Each of a binding's keys, as it is shown and as it is pressed.
fn keys(binding: Binding) -> Vec<(String, Press)> {
    let character = binding.character.map(|it| Press {
        modifiers: Modifiers {
            shift: it.is_uppercase() || matches!(it, '~' | '?'),
            ..Modifiers::NONE
        },
        ..Key::Char(it).into()
    });
    let pressed: Vec<_> = character.into_iter().chain(binding.own).collect();
    let shown: Vec<_> = binding.keys().map(|it| it.name).collect();
    assert_eq!(shown.len(), pressed.len());
    shown.into_iter().zip(pressed).collect()
}

/// Whether a backend takes this system's own keys. Its own names are this system's, and a window of a test may be another's.
fn is_this_system<D: Driver<Client>>() -> bool {
    D::MAC == cfg!(target_os = "macos")
}

fn each_key_that_is_shown_does_what_it_says<D: Driver<Client>>() {
    let mut pressed = 0;
    for binding in BINDINGS {
        // What it says is what its control does.
        let mut expected = open::<D>(true);
        let before = found(&expected);
        if let Some(control) = binding.does.in_header() {
            let at = expected.app().whole(&Id::Header(control)).unwrap();
            expected.click(at.center());
            expected.rest();
        } else {
            assert_eq!(binding.does, Bound::Undo);
            expected.app_mut().app.ask(Command::Undo);
            expected.rest();
        }
        let expected = found(&expected);
        assert_ne!(expected, before, "{binding:?}");
        for (name, key) in keys(binding) {
            if !is_this_system::<D>() && !matches!(key.key, Key::Char(_) | Key::Home) {
                continue;
            }
            for from in [Id::View(InView::Chat), Id::Header(InHeader::Contexts)] {
                let mut window = open::<D>(true);
                go_to(&mut window, &from);
                assert_eq!(found(&window), before);
                press(&mut window, &key);
                assert_eq!(found(&window), expected, "{name} from {from:?}");
                pressed += 1;
            }
        }
    }
    assert!(pressed > 2 * BINDINGS.len(), "{pressed}");
}

/// As in a browser: there is nothing behind the first place, and nothing after the last.
fn a_key_with_nowhere_to_go_says_nothing<D: Driver<Client>>() {
    for way in [InHeader::Back, InHeader::Forward] {
        for (name, key) in keys(Bound::Header(way).binding().unwrap()) {
            let client = Client::new(Options::default(), shipped(), "none");
            let mut window = D::open((1280.0, 800.0), Watched::new(client));
            window.rest();
            go_to(&mut window, &Id::View(InView::Chat));
            let before = found(&window);
            press(&mut window, &key);
            assert_eq!(found(&window), before, "{name}");
            let is_told = window
                .app()
                .places()
                .any(|it| matches!(it.0, Id::Refused(_)));
            assert!(!is_told, "{name} says why it does nothing");
        }
    }
}

fn in_a_field_a_character_is_text_and_the_system_s_own_key_goes<D: Driver<Client>>() {
    for way in [InHeader::Back, InHeader::Forward, InHeader::Home] {
        let binding = Bound::Header(way).binding().unwrap();
        for (name, key) in keys(binding) {
            let mut window = open::<D>(true);
            go_to(&mut window, &Id::Header(InHeader::Search));
            let before = window.app().app.state().location();
            press(&mut window, &key);
            let state = window.app().app.state();
            let is_own = Some(key) == binding.own;
            if is_own && is_this_system::<D>() {
                assert_ne!(state.location(), before, "{name}");
                assert_eq!(state.query(), "", "{name}");
            } else if !is_own {
                assert_eq!(state.location(), before, "{name}");
                let typed = binding.character.unwrap().to_string();
                assert_eq!(state.query(), typed, "{name}");
            }
        }
    }
}

/// With the characters off, the hint names the other key alone, and the characters do nothing.
fn the_hints_of_the_ways_name_the_keys_that_work<D: Driver<Client>>() {
    for has_shortcuts in [true, false] {
        for (way, name) in [
            (InHeader::Back, "Back"),
            (InHeader::Forward, "Forward"),
            (InHeader::Home, "Mikoshi, home"),
        ] {
            let binding = Bound::Header(way).binding().unwrap();
            let all = keys(binding);
            let works = if has_shortcuts { &all[..] } else { &all[1..] };
            let works: Vec<_> = works.iter().map(|(name, _)| &**name).collect();
            let hint = format!("{name} ({})", works.join(" or "));
            let mut window = open::<D>(has_shortcuts);
            let at = window.app().whole(&Id::Header(way)).unwrap();
            window.point(at.center());
            for _ in 0..60 {
                window.frame();
            }
            let said = |mark: &Mark| matches!(mark, Mark::Text(it) if it.text == hint);
            assert!(window.app().marks().iter().any(said), "{hint}");
            if !has_shortcuts {
                let before = found(&window);
                press(&mut window, &all[0].1);
                assert_eq!(found(&window), before, "{:?} is off", all[0].0);
            }
        }
    }
}

fn the_app_s_name_leads_home_by_a_click_and_by_enter<D: Driver<Client>>() {
    let home = Id::Header(InHeader::Home);
    for from in [Options::default().location, items(), Location::Signals] {
        for by_key in [false, true] {
            let mut window = open::<D>(true);
            window.app_mut().app.ask(Command::Open(from.clone()));
            window.rest();
            if by_key {
                go_to(&mut window, &home);
                press(&mut window, &Key::Enter.into());
            } else {
                let at = window.app().whole(&home).unwrap();
                window.click(at.center());
                window.rest();
            }
            let state = window.app().app.state();
            assert_eq!(state.location(), Location::HOME, "{from:?}, {by_key}");
        }
    }
}
