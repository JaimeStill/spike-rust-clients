//! Every key that is shown does what it says, as a person presses it: through egui's bridge, and not by what the key comes to.

#![allow(clippy::unwrap_used, reason = "a test fails where one does")]

use crate::client::{Client, Id, Open, Options, Since, shipped};
use crate::item::Held;
use mikoshi_state::command::{Command, Task};
use mikoshi_state::focus::{BINDINGS, Binding, Bound, InHeader, InPane, InView};
use mikoshi_state::location::Location;
use mikoshi_state::settings::{Setting, Settings};
use native_contract::{Driver, Mark, PAST, Watched, go_to};
use native_interface::{Key, Modifiers, Press, STEERS, steers};
use std::collections::HashSet;

/// Of this system's own keys, as its names for them are.
type Shown = native_egui::testing::Contract<Client, MAC>;

const MAC: bool = cfg!(target_os = "macos");

/// The conversation, with a way back and one forward, and a rename to take back.
fn open(has_shortcuts: bool) -> Shown {
    let options = Options {
        settings: Settings::default().with(Setting::Shortcuts(has_shortcuts)),
        ..Options::default()
    };
    let client = Client::new(options, shipped(), "none");
    let mut window = Shown::open((1280.0, 800.0), Watched::new(client));
    window.rest();
    for command in [
        Command::Open(items()),
        Command::Open(sessions()),
        Command::Back,
    ] {
        window.app_mut().app.ask(command);
        window.rest();
    }
    let client = &mut window.app_mut().app;
    client.ask(Command::Begin(Task::RenameContext));
    client.rename(Since::Nothing);
    window.rest();
    // What has only just come takes nothing yet.
    for _ in 0..PAST {
        window.frame();
    }
    assert!(window.app().app.state().altered().is_some());
    window
}

/// The sessions of the conversation's context, where nothing else leads.
fn sessions() -> Location {
    let context = Options::default().location.context().unwrap();
    Location::Sessions(context)
}

/// The items of the conversation's context.
fn items() -> Location {
    let talk = Options::default().location;
    Location::Context(talk.context().unwrap())
}

/// What the keys change.
fn found(window: &Shown) -> String {
    let state = window.app().app.state();
    let dialog = state.dialog().map(|it| it.title().to_owned());
    let is_searching = window.app().focus() == Some(&Id::Header(InHeader::Search));
    let shows = (
        state.shows_notices(),
        state.shows_contexts(),
        state.shows_details(),
    );
    let is_open = (dialog, shows, is_searching);
    format!("{:?} {is_open:?} {:?}", state.location(), state.altered())
}

/// Presses a key as this system's person does: with Command on a Mac, where the page says Control.
fn press(window: &mut Shown, press: &Press) {
    let Modifiers { control, .. } = press.modifiers;
    let held = Modifiers {
        control: control && !MAC,
        meta: control && MAC,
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

/// The same where this binding has something to do: the details are those of an item.
fn open_for(binding: Binding) -> Shown {
    if binding.does != Bound::Details {
        return open(true);
    }
    let options = Options {
        open: Open::Item(Held::Markdown),
        ..Options::default()
    };
    let client = Client::new(options, shipped(), "none");
    let mut window = Shown::open((1280.0, 800.0), Watched::new(client));
    window.rest();
    window
}

#[test]
fn each_key_that_is_shown_does_what_it_says() {
    let mut pressed = 0;
    let mut did = HashSet::new();
    for binding in BINDINGS {
        // What it says is what its control does.
        let mut expected = open_for(binding);
        let before = found(&expected);
        if let Some(control) = binding.does.in_header() {
            let at = expected.app().whole(&Id::Header(control)).unwrap();
            expected.click(at.center());
            expected.rest();
        } else {
            expected.app_mut().app.ask(match binding.does {
                Bound::Undo => Command::Undo,
                Bound::Chats => Command::Open(Location::Chats),
                Bound::Details => Command::ToggleDetails,
                Bound::Header(_) => unreachable!("it is in the header"),
            });
            expected.rest();
        }
        let expected = found(&expected);
        assert_ne!(expected, before, "{binding:?}");
        assert!(
            did.insert(expected.clone()),
            "{binding:?} does what another does"
        );
        for (name, key) in keys(binding) {
            let in_view = match binding.does {
                Bound::Details => InView::Save,
                _ => InView::Chat,
            };
            for from in [Id::View(in_view), Id::Header(InHeader::Contexts)] {
                let mut window = open_for(binding);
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
#[test]
fn a_key_with_nowhere_to_go_says_nothing() {
    for way in [InHeader::Back, InHeader::Forward] {
        for (name, key) in keys(Bound::Header(way).binding().unwrap()) {
            let client = Client::new(Options::default(), shipped(), "none");
            let mut window = Shown::open((1280.0, 800.0), Watched::new(client));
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

#[test]
fn in_a_field_a_character_is_text_and_the_system_s_own_key_goes() {
    for way in [InHeader::Back, InHeader::Forward, InHeader::Home] {
        let binding = Bound::Header(way).binding().unwrap();
        for (name, key) in keys(binding) {
            let mut window = open(true);
            go_to(&mut window, &Id::Header(InHeader::Search));
            let before = window.app().app.state().location();
            press(&mut window, &key);
            let state = window.app().app.state();
            let is_own = Some(key) == binding.own;
            if is_own {
                assert_ne!(state.location(), before, "{name}");
                assert_eq!(state.query(), "", "{name}");
            } else {
                assert_eq!(state.location(), before, "{name}");
                let typed = binding.character.unwrap().to_string();
                assert_eq!(state.query(), typed, "{name}");
            }
        }
    }
}

/// With the characters off, the hint names the other key alone, and the characters do nothing.
#[test]
fn the_hints_of_the_ways_name_the_keys_that_work() {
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
            let mut window = open(has_shortcuts);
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

#[test]
fn the_app_s_name_leads_home_by_a_click_and_by_enter() {
    let home = Id::Header(InHeader::Home);
    let item = crate::item::Held::location().unwrap();
    for from in [
        Options::default().location,
        items(),
        item,
        Location::Signals,
    ] {
        for by_key in [false, true] {
            let mut window = open(true);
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

#[test]
fn no_letter_that_stands_for_an_arrow_is_a_command() {
    for binding in BINDINGS {
        let plain = binding.character.filter(|it| !it.is_uppercase());
        assert_eq!(
            plain.and_then(|it| steers(Key::Char(it))),
            None,
            "{binding:?}"
        );
    }
}

/// Where the conversation's text stands, by one of its words.
fn stands(window: &Shown) -> Vec<(String, f32)> {
    let texts = window.app().marks().iter().filter_map(|mark| match mark {
        Mark::Text(it) => Some((it.text.clone(), it.rect.top)),
        _ => None,
    });
    texts.collect()
}

/// J and K scroll the conversation from a link in it, and take the focus nowhere. In what is written they are letters,
/// and with the characters off they are nothing at all.
#[test]
fn j_and_k_scroll_a_conversation_and_are_text_where_a_message_is_written() {
    for has_shortcuts in [true, false] {
        let options = Options {
            settings: Settings::default().with(Setting::Shortcuts(has_shortcuts)),
            ..Options::default()
        };
        let client = Client::new(options, shipped(), "none");
        let mut window = Shown::open((1280.0, 800.0), Watched::new(client));
        window.rest();
        let stops = window.used().ids();
        let is_in_it = |id: &Id| matches!(id, Id::Link(_));
        let on = stops.into_iter().map(|it| it.1).find(is_in_it).unwrap();
        go_to(&mut window, &on);
        let from = stands(&window);
        press(&mut window, &Key::Char('k').into());
        let up = stands(&window);
        assert_eq!(up != from, has_shortcuts, "K scrolls: {has_shortcuts}");
        assert_eq!(window.app().focus(), Some(&on));
        press(&mut window, &Key::Char('j').into());
        assert_eq!(stands(&window), from, "J goes back");
        let message = Id::View(InView::Message);
        go_to(&mut window, &message);
        for letter in ['j', 'k'] {
            press(&mut window, &Key::Char(letter).into());
        }
        assert_eq!(window.app().focus(), Some(&message));
        assert_eq!(window.app().app.state().draft(), "jk");
    }
}

/// The setting that turns the characters off turns these off too, wherever Tab stops.
#[test]
fn with_the_characters_off_no_letter_does_what_an_arrow_does() {
    let letters = ['h', 'j', 'k', 'l'].map(Key::Char);
    for (asks, what) in [
        (None, "the items"),
        (Some(Command::ShowSettings), "the settings"),
    ] {
        let mut window = open(false);
        if let Some(command) = asks {
            window.app_mut().app.ask(command);
            window.frame();
            window.rest();
        }
        let page = window.used();
        let stops: Vec<Id> = (0..page.stops()).filter_map(|it| page.stop(it)).collect();
        drop(page);
        let is_typed = |window: &Shown, id: &Id| {
            let page = window.used();
            page.find(id).is_some_and(|it| it.kind.takes_text())
        };
        let mut tried = 0;
        for stop in stops {
            if is_typed(&window, &stop) {
                continue;
            }
            go_to(&mut window, &stop);
            // Any key hides the hint, and one that means nothing does no more.
            press(&mut window, &Key::Char('x').into());
            let before = (found(&window), stands(&window));
            let settings = window.app().app.state().settings().clone();
            for letter in letters {
                press(&mut window, &letter.into());
                assert_eq!(window.app().focus(), Some(&stop), "{what}: {letter:?}");
                let now = (found(&window), stands(&window));
                assert_eq!(now, before, "{what}: {letter:?} on {stop:?}");
                assert_eq!(window.app().app.state().settings(), &settings);
            }
            tried += 1;
        }
        assert!(tried > 5, "{what}: {tried}");
    }
}

/// The help lists them, so each is pressed as the page's own keys are: on a closed row of the tree with one above it and one below, where each
/// arrow does something else.
#[test]
fn each_letter_that_the_help_lists_does_what_its_arrow_does() {
    let mut did = HashSet::new();
    for (letter, arrow) in STEERS {
        let [by_letter, by_arrow] = [Key::Char(letter), arrow].map(|key| {
            let mut window = open(true);
            let is_row = |id: &Id| matches!(id, Id::Pane(InPane::Row(_)));
            let page = window.used();
            let stops: Vec<Id> = (0..page.stops()).filter_map(|it| page.stop(it)).collect();
            drop(page);
            go_to(&mut window, stops.iter().find(|it| is_row(it)).unwrap());
            press(&mut window, &Key::Down.into());
            let before = (window.app().focus().cloned(), stands(&window));
            press(&mut window, &key.into());
            let now = (window.app().focus().cloned(), stands(&window));
            assert_ne!(now, before, "{key:?} does nothing");
            now
        });
        assert_eq!(by_letter, by_arrow, "{letter}");
        assert!(
            did.insert(format!("{by_letter:?}")),
            "{letter} does what another does"
        );
    }
}
