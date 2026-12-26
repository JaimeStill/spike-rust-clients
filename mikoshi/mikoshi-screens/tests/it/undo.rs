//! The line that says of a rename or a move what was done, with the button and the key that take it back.

#![allow(clippy::unwrap_used, reason = "a test fails where one does")]

use crate::organize::{Shown, TAPES, TOUR, another, at, begin, numbered, opened};
use crate::support::{focus_on, go_to, heard, is_away, press, rest, shows, state, whole, words};
use mikoshi_domain::contexts::Name;
use mikoshi_screens::screen::{Id, Region};
use mikoshi_state::command::{Change, Command, Task};
use mikoshi_state::focus::{Bound, InDialog, InHeader, InView};
use mikoshi_state::settings::{Command as Setting, TextSize};
use native_contract::Driver;
use native_interface::{Key, Modifiers};
use native_surface::{Rect, Wheel};

const LINE: Id = Id::Region(Region::Altered);
const UNDO: Id = Id::View(InView::Undo);
const TAB: Id = Id::View(InView::Chat);

/// Renames the context that shows, as a person does.
fn rename(window: &mut Shown, to: &str) {
    begin(window, Task::RenameContext);
    window.select_all();
    rest(window);
    window.text(to);
    press(window, Key::Enter);
    rest(window);
    assert!(state(window).dialog().is_none());
}

const CONTROL: Modifiers = Modifiers {
    control: true,
    ..Modifiers::NONE
};

/// Control with Z, as a person presses it: with Command on a Mac.
fn undo(window: &mut Shown) {
    let command = Modifiers {
        meta: true,
        ..Modifiers::NONE
    };
    let is_mac = cfg!(target_os = "macos");
    window.press(Key::Char('z'), if is_mac { command } else { CONTROL });
    rest(window);
}

fn name(window: &mut Shown, number: usize) -> String {
    let held = &window.app_mut().app.feed_mut().answer.held;
    held.find(&numbered(number)).unwrap().name
}

/// What the line says, where it stands, and where the first control under it does.
fn line(window: &Shown) -> (String, Rect, Rect) {
    let said = words(window, Region::Altered).unwrap();
    (said, whole(window, &LINE), whole(window, &TAB))
}

#[test]
fn a_rename_is_taken_back_by_the_button_or_the_key_and_nothing_under_the_line_moves() {
    for by_key in [false, true] {
        for size in [(1280.0, 720.0), (390.0, 844.0)] {
            let path = format!("/contexts/{}", numbered(TOUR));
            let mut window = opened(&path, (1280.0, 720.0), TextSize::default());
            rename(&mut window, "new");
            window.resize(size);
            rest(&mut window);
            let (said, place, under) = line(&window);
            assert_eq!(said, "Renamed tour to new.");
            let told = heard(&window, &UNDO).unwrap();
            assert_eq!(told.label.as_deref(), Some("Undo"));
            let key = Bound::Undo.binding().unwrap().key();
            let about = format!("Renamed tour to new. {key}");
            assert_eq!(told.description.as_deref(), Some(&*about));
            if by_key {
                focus_on(&mut window, &TAB);
                undo(&mut window);
            } else {
                let at = whole(&window, &UNDO).center();
                window.click(at);
                rest(&mut window);
            }
            assert_eq!(name(&mut window, TOUR), "tour");
            let after = line(&window);
            assert_eq!(after, ("Renamed back to tour.".to_owned(), place, under));
            // It is grey in its place, and the focus stays on it.
            assert!(heard(&window, &UNDO).unwrap().disabled);
            let has = if by_key { &TAB } else { &UNDO };
            assert_eq!(window.app().focus(), Some(has));
            undo(&mut window);
            assert_eq!(name(&mut window, TOUR), "tour", "it isn't done again");
        }
    }
}

/// The key is heard only while the line shows, and never where it is a field's or a dialog's own.
#[test]
fn the_key_takes_back_only_what_the_line_says() {
    let renamed = || {
        let mut window = at(TOUR);
        rename(&mut window, "new");
        window
    };
    let mut writing = renamed();
    focus_on(&mut writing, &Id::Header(InHeader::Search));
    undo(&mut writing);
    assert_eq!(name(&mut writing, TOUR), "new", "in a field");
    let mut covered = renamed();
    go_to(&mut covered, &Id::Header(InHeader::Help));
    press(&mut covered, Key::Enter);
    undo(&mut covered);
    assert_eq!(name(&mut covered, TOUR), "new", "under a dialog");
    let mut elsewhere = renamed();
    go_to(&mut elsewhere, &TAB);
    press(&mut elsewhere, Key::Enter);
    rest(&mut elsewhere);
    assert_eq!(words(&elsewhere, Region::Altered), None);
    undo(&mut elsewhere);
    assert_eq!(name(&mut elsewhere, TOUR), "new", "elsewhere");
}

/// It is a combination, which the setting says stays on.
#[test]
fn the_key_stays_on_while_the_shortcuts_of_one_character_are_off() {
    let mut window = at(TOUR);
    rename(&mut window, "new");
    let screen = &mut window.app_mut().app;
    let off = Setting::Set(mikoshi_state::settings::Setting::Shortcuts(false));
    screen.ask(mikoshi_state::command::Command::Settings(off));
    rest(&mut window);
    assert!(!state(&window).settings().has_shortcuts);
    undo(&mut window);
    assert_eq!(name(&mut window, TOUR), "tour");
}

#[test]
fn a_move_says_where_to_and_is_taken_back() {
    let mut window = at(TAPES);
    begin(&mut window, Task::MoveContext);
    for key in [Key::Down, Key::Down, Key::Enter] {
        press(&mut window, key);
    }
    go_to(&mut window, &Id::Dialog(InDialog::Confirm));
    press(&mut window, Key::Enter);
    rest(&mut window);
    assert_eq!(line(&window).0, "Moved tapes to tour.");
    undo(&mut window);
    assert_eq!(line(&window).0, "Moved tapes back to share/psyops.");
}

/// What another client does to the context ends the offer in its place, and nothing under the line moves.
#[test]
fn an_undo_that_another_client_overtook_says_so_where_it_stood() {
    for size in [(1280.0, 720.0), (390.0, 844.0)] {
        let mut window = at(TOUR);
        rename(&mut window, "new");
        window.resize(size);
        rest(&mut window);
        let (_, place, under) = line(&window);
        another(&mut window, |held| {
            held.rename(&numbered(TOUR), "theirs").unwrap();
        });
        let said = "Someone else has changed new since.";
        assert_eq!(line(&window), (said.to_owned(), place, under), "{size:?}");
        undo(&mut window);
        assert_eq!(name(&mut window, TOUR), "theirs");
    }
}

/// Over a low window, with a long name in the largest text, the button can be come to, and is whole.
#[test]
fn the_button_can_be_reached_in_a_low_window_with_a_long_name_and_large_text() {
    for signals in [false, true] {
        in_a_low_window(signals);
    }
}

fn in_a_low_window(signals: bool) {
    let path = format!("/contexts/{}", numbered(TOUR));
    let mut window = opened(&path, (1280.0, 720.0), TextSize::Largest);
    if signals {
        go_to(&mut window, &Id::Header(InHeader::Signals));
        press(&mut window, Key::Enter);
    }
    let long = "The agreements with every warehouse between the harbor and the border";
    rename(&mut window, long);
    window.resize((390.0, 400.0));
    rest(&mut window);
    go_to(&mut window, &UNDO);
    rest(&mut window);
    let place = whole(&window, &UNDO);
    let line = shows(&window, &LINE);
    assert!(place.right < line.right, "{place:?} in {line:?}");
    press(&mut window, Key::Enter);
    rest(&mut window);
    assert_eq!(name(&mut window, TOUR), "tour");
}

/// Nobody takes back what they weren't told: where the line is scrolled out of view, the key leads to it, and the next takes back.
#[test]
fn the_key_leads_to_a_line_out_of_view_before_it_takes_back() {
    let long = "The agreements with every warehouse between the harbor and the border";
    for signals in [false, true] {
        let path = format!("/contexts/{}", numbered(TOUR));
        let mut window = opened(&path, (1280.0, 720.0), TextSize::Largest);
        if signals {
            go_to(&mut window, &Id::Header(InHeader::Signals));
            press(&mut window, Key::Enter);
        }
        rename(&mut window, long);
        window.resize((390.0, 400.0));
        rest(&mut window);
        let view = whole(&window, &Id::Region(Region::View));
        window.point(view.center());
        for _ in 0..40 {
            window.wheel(Wheel {
                points: -60.0,
                lines: 0.0,
            });
            window.frame();
        }
        rest(&mut window);
        assert!(is_away(&window, &LINE), "{signals}: it is still in view");
        undo(&mut window);
        assert_eq!(name(&mut window, TOUR), long, "{signals}");
        assert!(!is_away(&window, &LINE), "{signals}: it didn't come");
        undo(&mut window);
        assert_eq!(name(&mut window, TOUR), "tour", "{signals}");
    }
}

/// The signal flow paints no part that is out of view, so where the line leaves it at once the next frame has none.
#[test]
fn the_key_takes_nothing_back_of_a_line_that_the_last_frame_did_not_show() {
    let path = format!("/contexts/{}", numbered(TOUR));
    let mut window = opened(&path, (1280.0, 720.0), TextSize::Largest);
    go_to(&mut window, &Id::Header(InHeader::Signals));
    press(&mut window, Key::Enter);
    rename(&mut window, "new");
    window.resize((390.0, 400.0));
    rest(&mut window);
    go_to(&mut window, &UNDO);
    assert!(!is_away(&window, &LINE));
    let view = whole(&window, &Id::Region(Region::View));
    window.point(view.center());
    window.wheel(Wheel {
        points: -4000.0,
        lines: 0.0,
    });
    rest(&mut window);
    assert!(is_away(&window, &LINE), "it is still in view");
    undo(&mut window);
    assert_eq!(name(&mut window, TOUR), "new");
    assert!(!is_away(&window, &LINE), "the key leads to it");
}

/// A line that came since the last frame wasn't seen, whatever stood there before, and also where it says the same as one that
/// they saw earlier.
#[test]
fn the_key_takes_nothing_back_of_a_line_that_came_since_the_last_frame() {
    let come = |window: &mut Shown, to: &str| {
        let to = Name::new(to).unwrap();
        let rename = Change::RenameContext(numbered(TOUR).parse().unwrap(), to);
        window.app_mut().app.ask(Command::Change(rename));
    };
    let mut window = at(TOUR);
    rename(&mut window, "new");
    come(&mut window, "newer");
    undo(&mut window);
    assert_eq!(name(&mut window, TOUR), "newer", "another line");
    undo(&mut window);
    assert_eq!(name(&mut window, TOUR), "new");

    // Two that say the same, with no frame between them.
    let mut window = at(TOUR);
    rename(&mut window, "new");
    come(&mut window, "tour");
    come(&mut window, "new");
    assert_eq!(state(&window).altered(), Some("Renamed tour to new."));
    undo(&mut window);
    assert_eq!(name(&mut window, TOUR), "new", "the same words at once");

    let mut window = at(TOUR);
    rename(&mut window, "new");
    go_to(&mut window, &TAB);
    press(&mut window, Key::Enter);
    rest(&mut window);
    another(&mut window, |held| {
        held.rename(&numbered(TOUR), "tour").unwrap();
    });
    assert_eq!(words(&window, Region::Altered), None);
    come(&mut window, "new");
    assert_eq!(state(&window).altered(), Some("Renamed tour to new."));
    undo(&mut window);
    assert_eq!(name(&mut window, TOUR), "new", "the same words");
}

/// The drawer of contexts lies over the line in a narrow window.
#[test]
fn the_key_takes_nothing_back_under_the_drawer() {
    let mut window = at(TOUR);
    rename(&mut window, "new");
    window.resize((390.0, 844.0));
    rest(&mut window);
    go_to(&mut window, &Id::Header(InHeader::Contexts));
    press(&mut window, Key::Enter);
    rest(&mut window);
    assert!(state(&window).has_drawer());
    undo(&mut window);
    assert_eq!(name(&mut window, TOUR), "new");
    press(&mut window, Key::Escape);
    rest(&mut window);
    undo(&mut window);
    assert_eq!(name(&mut window, TOUR), "tour");
}
